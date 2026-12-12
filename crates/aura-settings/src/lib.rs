pub mod schema;
pub mod store;

pub use schema::{
    AppSettings, AppearanceSettings, GeneralSettings, IslandPosition, IslandSettings,
    SETTINGS_SCHEMA_VERSION, WeatherSettings,
};
pub use store::SettingsStore;


#[cfg(test)]
mod full_coverage_tests {
    use super::*;
    use std::fs;

    #[test]
    fn ut07_store_rejects_directory_path_for_import_and_export() {
        let dir = std::env::temp_dir().join(format!("aura_ut07_dir_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let store = SettingsStore::from_path(dir.join("settings.toml"));
        assert!(store.import_from(&dir).is_err());
        assert!(store.export_to(&AppSettings::default(), &dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ut08_store_load_or_default_returns_default_when_file_missing() {
        let missing = std::env::temp_dir()
            .join(format!("aura_ut08_missing_{}", std::process::id()))
            .join("does_not_exist.toml");
        let store = SettingsStore::from_path(missing);
        assert_eq!(store.load_or_default().unwrap(), AppSettings::default());
    }
}
