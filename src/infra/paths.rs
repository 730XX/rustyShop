use std::path::PathBuf;

/// Directorio raíz donde RustShop guarda sus datos persistentes (`rustshop.db`,
/// `config.json`, `tickets/`, `backups/`, `exports/`).
/// - En release/instalado: siempre junto al ejecutable `rustshop.exe` (sin depender del CWD).
/// - En desarrollo (`target\debug`): la raíz del proyecto para no mezclar con artefactos de build.
pub fn app_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let dir_str = dir.to_string_lossy().to_lowercase();
        let is_cargo_target = dir_str.contains("target\\debug")
            || dir_str.contains("target/debug")
            || dir_str.contains("target\\release\\deps")
            || dir_str.contains("target/release/deps");
        if !is_cargo_target {
            return dir.to_path_buf();
        }
    }
    PathBuf::from(".")
}

pub fn db_path() -> PathBuf {
    app_data_dir().join("rustshop.db")
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn tickets_dir() -> PathBuf {
    app_data_dir().join("tickets")
}

pub fn backups_dir() -> PathBuf {
    app_data_dir().join("backups")
}

pub fn exports_dir() -> PathBuf {
    app_data_dir().join("exports")
}
