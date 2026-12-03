use agent::config::{AppConfig, ConfigPaths};
use std::{fs, path::PathBuf};

#[cfg(test)]
fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!("myrror-config-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn defaults_relative_paths_and_validation() {
    let root = directory();
    let paths = ConfigPaths::at(root.join("app.json")).unwrap();
    let config = AppConfig::load(&paths).unwrap();

    assert_eq!(config.agent.max_steps, 10);
    assert_eq!(config.database.query_pool.max_connections, 4);
    assert_eq!(paths.providers_file(&config), root.join("providers.json"));

    fs::write(
        &paths.app_file,
        r#"{"agent":{"max_steps":23,"providers_file":"providers.json"},"query":{"max_rows":7}}"#,
    )
    .unwrap();
    let config = AppConfig::load(&paths).unwrap();

    assert_eq!(config.agent.max_steps, 23);
    assert_eq!(config.query.max_rows, 7);
    assert_eq!(paths.providers_file(&config), root.join("providers.json"));

    fs::write(&paths.app_file, r#"{"agent":{"max_steps":0}}"#).unwrap();

    assert!(AppConfig::load(&paths).is_err());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn instructions_are_loaded_from_the_config_directory() {
    let root = directory();
    let paths = ConfigPaths::at(root.join("app.json")).unwrap();
    fs::write(root.join("reflection.md"), "custom reflection").unwrap();
    let mut config = AppConfig::default();
    config.agent.instructions_file = Some("reflection.md".into());

    assert_eq!(
        config.instructions(&paths).unwrap().as_deref(),
        Some("custom reflection")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn provider_file_override_does_not_relocate_the_application_database() {
    let root = directory();
    let mut paths = ConfigPaths::at(root.join("settings/app.json")).unwrap();
    paths.providers_override = Some(root.join("elsewhere/providers.json"));
    let mut config = AppConfig::default();

    assert_eq!(
        paths.database_file(&config),
        root.join("settings/myrror.db")
    );

    config.database.path = Some("chosen.db".into());

    assert_eq!(
        paths.database_file(&config),
        root.join("settings/chosen.db")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn application_and_provider_files_must_be_distinct() {
    let root = directory();
    let mut paths = ConfigPaths::at(root.join("app.json")).unwrap();
    paths.providers_override = Some(root.join("app.json"));
    assert!(AppConfig::load(&paths).is_err());
    assert!(!root.join("app.json").exists());
    fs::remove_dir_all(root).unwrap();
}
