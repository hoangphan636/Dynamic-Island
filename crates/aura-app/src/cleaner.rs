use std::fs;
use std::path::{Path, PathBuf};

const MAX_WALK_DEPTH: usize = 6;

/// Summary of a safe multi-target system cleanup pass.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CleanReport {
    pub files_removed: u64,
    pub dirs_removed: u64,
    pub bytes_freed: u64,
    pub skipped: u64,
    pub recycle_bin_emptied: bool,
}

impl CleanReport {
    pub fn merge(&mut self, other: CleanReport) {
        self.files_removed = self.files_removed.saturating_add(other.files_removed);
        self.dirs_removed = self.dirs_removed.saturating_add(other.dirs_removed);
        self.bytes_freed = self.bytes_freed.saturating_add(other.bytes_freed);
        self.skipped = self.skipped.saturating_add(other.skipped);
        self.recycle_bin_emptied |= other.recycle_bin_emptied;
    }

    pub fn summary(&self) -> String {
        if self.files_removed == 0 && self.dirs_removed == 0 && !self.recycle_bin_emptied {
            return "System is already clean (0 removable junk files)".into();
        }
        let bin_note = if self.recycle_bin_emptied {
            " + Recycle Bin emptied"
        } else {
            ""
        };
        format!(
            "Freed {} ({} files removed, {} in use){bin_note}",
            format_bytes(self.bytes_freed),
            self.files_removed,
            self.skipped
        )
    }
}

/// Returns the list of safe Windows cleanup directories (never touches user documents,
/// browser passwords/cookies/history, or `C:\Windows.old`).
pub fn safe_clean_targets() -> Vec<PathBuf> {
    let mut targets = vec![
        std::env::temp_dir(),
        PathBuf::from(r"C:\Windows\Temp"),
        PathBuf::from(r"C:\Windows\LiveKernelReports"),
    ];

    if let Ok(appdata) = std::env::var("APPDATA") {
        targets.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Recent"));
    }

    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let local_path = PathBuf::from(local);
        // Chrome & Edge caches ONLY (never touches Cookies, Login Data, History, or Bookmarks).
        for rel in [
            r"Google\Chrome\User Data\Default\Cache\Cache_Data",
            r"Google\Chrome\User Data\Default\Code Cache",
            r"Microsoft\Edge\User Data\Default\Cache\Cache_Data",
            r"Microsoft\Edge\User Data\Default\Code Cache",
        ] {
            targets.push(local_path.join(rel));
        }
    }

    targets
}

/// Cleans all safe temporary/cache targets and empties the Windows Recycle Bin.
/// Gracefully skips locked or admin-protected files without failing.
pub fn clean_system_temp() -> CleanReport {
    let mut total = CleanReport::default();
    let mut seen_roots = Vec::new();

    for target in safe_clean_targets() {
        let Ok(canonical) = fs::canonicalize(&target) else {
            continue;
        };
        if seen_roots.contains(&canonical) {
            continue;
        }
        seen_roots.push(canonical.clone());
        total.merge(clean_directory_safe(&canonical));
    }

    if empty_recycle_bin() {
        total.recycle_bin_emptied = true;
    }

    total
}

#[cfg(windows)]
fn empty_recycle_bin() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
    };

    // SAFETY: Null HWND + null root path empties all drives silently without UI prompts.
    let hr = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    hr == 0
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> bool {
    false
}

/// Safely removes regular files and empty subdirectories inside `root` without
/// following symlinks/junctions or deleting `root` itself.
pub fn clean_directory_safe(root: &Path) -> CleanReport {
    let mut report = CleanReport::default();
    let Ok(canonical_root) = fs::canonicalize(root) else {
        return report;
    };
    if !canonical_root.is_dir() {
        return report;
    }
    clean_dir_recursive(&canonical_root, &canonical_root, 0, &mut report);
    report
}

fn clean_dir_recursive(
    canonical_root: &Path,
    dir: &Path,
    depth: usize,
    report: &mut CleanReport,
) {
    if depth > MAX_WALK_DEPTH {
        report.skipped = report.skipped.saturating_add(1);
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        report.skipped = report.skipped.saturating_add(1);
        return;
    };

    for entry in entries.flatten() {
        let path: PathBuf = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            report.skipped = report.skipped.saturating_add(1);
            continue;
        };
        // SEC-03: Never follow symlinks or Windows directory junctions.
        if meta.file_type().is_symlink() {
            report.skipped = report.skipped.saturating_add(1);
            continue;
        }
        if meta.is_dir() {
            clean_dir_recursive(canonical_root, &path, depth + 1, report);
            if fs::remove_dir(&path).is_ok() {
                report.dirs_removed = report.dirs_removed.saturating_add(1);
            }
        } else if meta.is_file() {
            let size = meta.len();
            if fs::remove_file(&path).is_ok() {
                report.files_removed = report.files_removed.saturating_add(1);
                report.bytes_freed = report.bytes_freed.saturating_add(size);
            } else {
                // File is locked/in-use or requires elevation; skip safely.
                report.skipped = report.skipped.saturating_add(1);
            }
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_files_and_nested_dirs_while_preserving_root() {
        let root = std::env::temp_dir().join(format!("aura_clean_test_{}", std::process::id()));
        let nested = root.join("sub");
        fs::create_dir_all(&nested).unwrap();
        fs::write(root.join("a.tmp"), vec![1u8; 2048]).unwrap();
        fs::write(nested.join("b.tmp"), vec![2u8; 1024]).unwrap();

        let report = clean_directory_safe(&root);
        assert_eq!(report.files_removed, 2);
        assert_eq!(report.dirs_removed, 1);
        assert_eq!(report.bytes_freed, 3072);
        assert!(root.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn safe_clean_targets_never_include_windows_old_or_user_docs() {
        let targets = safe_clean_targets();
        assert!(!targets.is_empty());
        for p in &targets {
            let s = p.to_string_lossy().to_ascii_lowercase();
            assert!(!s.contains("windows.old"));
            assert!(!s.contains("documents"));
            assert!(!s.contains("desktop"));
        }
    }

    #[test]
    fn format_bytes_scales_cleanly() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}


#[cfg(test)]
mod full_coverage_tests {
    use super::*;

    #[test]
    fn ut17_cleaner_report_merge_and_summary_cover_empty_and_non_empty() {
        let mut a = CleanReport::default();
        assert!(a.summary().contains("already clean"));
        a.merge(CleanReport {
            files_removed: 3,
            dirs_removed: 1,
            bytes_freed: 4096,
            skipped: 1,
            recycle_bin_emptied: true,
        });
        assert!(a.summary().contains("4 KB"));
        assert!(a.summary().contains("Recycle Bin emptied"));
    }

    #[test]
    fn ut18_cleaner_handles_nonexistent_directory_gracefully() {
        let missing = Path::new(r"C:\__aura_definitely_missing_dir_9999__");
        assert_eq!(clean_directory_safe(missing), CleanReport::default());
    }
}
