use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use aura_core::{AuraError, Result};
use directories::ProjectDirs;
use tracing::warn;

use crate::AppSettings;

const MAX_CONFIG_BYTES: u64 = 1024 * 1024; // 1 MiB safety ceiling (EC-17/SEC-02)
const CONFIG_FILE_NAME: &str = "settings.json";
const LEGACY_CONFIG_FILE_NAME: &str = "settings.toml";

/// Atomic, local-first JSON persistence with TOML import compatibility.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
    legacy_path: Option<PathBuf>,
}

impl SettingsStore {
    /// Creates a store rooted at the standard OS config directory (`%APPDATA%\AuraDesktop\config\settings.json`).
    pub fn default_location() -> Result<Self> {
        let dirs = ProjectDirs::from("dev", "AuraDesktop", "AuraDesktop").ok_or_else(|| {
            AuraError::Config("unable to resolve platform configuration directory".into())
        })?;
        Ok(Self {
            path: dirs.config_dir().join(CONFIG_FILE_NAME),
            legacy_path: Some(dirs.config_dir().join(LEGACY_CONFIG_FILE_NAME)),
        })
    }

    pub fn from_path(path: PathBuf) -> Self {
        Self {
            path,
            legacy_path: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads settings from disk, falling back to defaults if the file does not exist.
    pub fn load_or_default(&self) -> Result<AppSettings> {
        let path = if self.path.exists() {
            &self.path
        } else if let Some(legacy_path) = self.legacy_path.as_ref().filter(|path| path.exists()) {
            legacy_path
        } else {
            return Ok(AppSettings::default());
        };
        let raw = read_bounded_file(path)?;
        let settings = parse_settings(path, &raw)?;
        settings.validate()?;
        Ok(settings)
    }

    /// Loads settings safely: if the file is corrupt, logs a warning and returns defaults
    /// without overwriting the user's file so manual recovery remains possible.
    pub fn load_resilient(&self) -> AppSettings {
        match self.load_or_default() {
            Ok(settings) => settings,
            Err(err) => {
                warn!(path = %self.path.display(), error = %err, "failed to load settings; using defaults");
                AppSettings::default()
            }
        }
    }

    /// Atomically writes settings to disk using a temporary sibling file and rename.
    pub fn save(&self, settings: &AppSettings) -> Result<()> {
        settings.validate()?;
        let encoded = if is_json_path(&self.path) {
            serde_json::to_string_pretty(settings)
                .map_err(|e| AuraError::Serialization(e.to_string()))?
        } else {
            toml::to_string_pretty(settings).map_err(|e| AuraError::Serialization(e.to_string()))?
        };
        atomic_write(&self.path, encoded.as_bytes())
    }

    /// Exports settings as formatted JSON or TOML based on file extension.
    pub fn export_to(&self, settings: &AppSettings, destination: &Path) -> Result<()> {
        settings.validate()?;
        validate_safe_file_path(destination)?;
        let payload = if is_json_path(destination) {
            serde_json::to_string_pretty(settings)
                .map_err(|e| AuraError::Serialization(e.to_string()))?
        } else {
            toml::to_string_pretty(settings).map_err(|e| AuraError::Serialization(e.to_string()))?
        };
        atomic_write(destination, payload.as_bytes())
    }

    /// Imports and validates settings from a JSON or TOML file.
    pub fn import_from(&self, source: &Path) -> Result<AppSettings> {
        validate_safe_file_path(source)?;
        let raw = read_bounded_file(source)?;
        let settings = parse_settings(source, &raw)?;
        settings.validate()?;
        Ok(settings)
    }
}

fn parse_settings(path: &Path, raw: &str) -> Result<AppSettings> {
    if is_json_path(path) {
        serde_json::from_str(raw).map_err(|e| AuraError::Serialization(e.to_string()))
    } else {
        toml::from_str(raw).map_err(|e| AuraError::Serialization(e.to_string()))
    }
}

fn is_json_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

fn validate_safe_file_path(path: &Path) -> Result<()> {
    let text = path.to_string_lossy();
    if text.is_empty() || text.contains('\0') {
        return Err(AuraError::InvalidPath(
            "empty or NUL-containing path".into(),
        ));
    }
    if path.is_dir() {
        return Err(AuraError::InvalidPath(
            "settings path cannot be a directory".into(),
        ));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    if !ext.eq_ignore_ascii_case("toml") && !ext.eq_ignore_ascii_case("json") {
        return Err(AuraError::InvalidPath(
            "settings files must use .toml or .json extension".into(),
        ));
    }
    Ok(())
}

fn read_bounded_file(path: &Path) -> Result<String> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_CONFIG_BYTES {
        return Err(AuraError::Config(format!(
            "settings file exceeds {MAX_CONFIG_BYTES} byte limit"
        )));
    }
    let mut file = File::open(path)?;
    let mut limited = (&mut file).take(MAX_CONFIG_BYTES + 1);
    let mut raw = String::new();
    limited.read_to_string(&mut raw)?;
    if raw.len() as u64 > MAX_CONFIG_BYTES {
        return Err(AuraError::Config(format!(
            "settings file exceeds {MAX_CONFIG_BYTES} byte limit"
        )));
    }
    Ok(raw)
}

fn atomic_write(target: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let tmp_name = format!(
        "{}.{}.tmp",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("settings"),
        std::process::id()
    );
    let tmp_path = target.with_file_name(tmp_name);

    {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    replace_file_atomic(&tmp_path, target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp_path);
    })?;
    Ok(())
}

#[cfg(windows)]
fn replace_file_atomic(source: &Path, target: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x00000001;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x00000008;

    let source: Vec<u16> = source
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: Both vectors are NUL-terminated and owned for the duration of the Win32 call.
    let ok = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(AuraError::Io(std::io::Error::last_os_error()));
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_file_atomic(source: &Path, target: &Path) -> Result<()> {
    fs::rename(source, target).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_core::ThemeId;

    fn temp_path(test_id: &str, name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("aura_settings_{}_{}", test_id, std::process::id()))
            .join(name)
    }

    #[test]
    fn roundtrip_save_load_and_export_import() {
        let base = temp_path("roundtrip", "settings.json");
        let export = temp_path("roundtrip", "backup.json");
        let store = SettingsStore::from_path(base.clone());

        let mut settings = AppSettings::default();
        settings.appearance.theme = ThemeId::Aurora;
        settings.appearance.glass_opacity = 0.85;
        settings.island.position = Some(crate::IslandPosition { x: -120, y: 80 });

        store.save(&settings).expect("save succeeds");
        let loaded = store.load_or_default().expect("load succeeds");
        assert_eq!(loaded, settings);

        store
            .export_to(&settings, &export)
            .expect("export succeeds");
        let imported = store.import_from(&export).expect("import succeeds");
        assert_eq!(imported, settings);

        let _ = fs::remove_dir_all(base.parent().unwrap());
    }

    #[test]
    fn loads_legacy_toml_without_overwriting_it() {
        let json_path = temp_path("legacy", "settings.json");
        let toml_path = json_path.with_file_name(LEGACY_CONFIG_FILE_NAME);
        fs::create_dir_all(json_path.parent().unwrap()).unwrap();

        let legacy = AppSettings::default();
        fs::write(&toml_path, toml::to_string(&legacy).unwrap()).unwrap();
        let store = SettingsStore {
            path: json_path.clone(),
            legacy_path: Some(toml_path.clone()),
        };

        assert_eq!(store.load_or_default().unwrap(), legacy);
        assert!(!json_path.exists());
        assert!(toml_path.exists());

        store.save(&legacy).unwrap();
        assert_eq!(store.load_or_default().unwrap(), legacy);
        let _ = fs::remove_dir_all(json_path.parent().unwrap());
    }

    #[test]
    fn rejects_invalid_bounds_and_extensions() {
        let mut bad = AppSettings::default();
        bad.appearance.glass_opacity = 5.0;
        assert!(bad.validate().is_err());

        let store = SettingsStore::from_path(temp_path("invalid", "bad.toml"));
        assert!(store.import_from(Path::new("evil.exe")).is_err());
    }

    #[test]
    fn resilient_load_falls_back_on_corrupt_toml() {
        let path = temp_path("corrupt", "corrupt.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "not valid = [toml").unwrap();

        let store = SettingsStore::from_path(path.clone());
        let recovered = store.load_resilient();
        assert_eq!(recovered, AppSettings::default());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn rejects_files_that_grow_past_the_size_limit() {
        let path = temp_path("oversized", "settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b' '; (MAX_CONFIG_BYTES + 1) as usize]).unwrap();

        let store = SettingsStore::from_path(path.clone());
        assert!(store.load_or_default().is_err());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
