use agent::config::{AppConfig, ConfigPaths};
use std::fs;

#[cfg(test)]
fn paths() -> ConfigPaths {
    let root = std::env::temp_dir().join(format!("myrror-config-{}", uuid::Uuid::new_v4()));

    fs::create_dir_all(&root).unwrap();

    ConfigPaths {
        app_file: root.join("app.json"),
        providers_file: root.join("providers.json"),
        database_file: root.join("data.db"),
        instructions_file: None,
    }
}

#[cfg(test)]
fn remove_fixture(paths: &ConfigPaths) {
    fs::remove_dir_all(paths.app_file.parent().unwrap()).unwrap();
}

#[test]
fn defaults_and_runtime_validation_do_not_select_file_locations() {
    let paths = paths();
    let config = AppConfig::load(&paths).unwrap();

    assert_eq!(config.agent.max_steps, 10);
    assert_eq!(config.database.query_pool.max_connections, 4);

    fs::write(
        &paths.app_file,
        r#"{"agent":{"max_steps":23},"query":{"max_rows":7}}"#,
    )
    .unwrap();

    let config = AppConfig::load(&paths).unwrap();
    assert_eq!(config.agent.max_steps, 23);
    assert_eq!(config.query.max_rows, 7);

    fs::write(&paths.app_file, r#"{"agent":{"max_steps":0}}"#).unwrap();
    assert!(AppConfig::load(&paths).is_err());

    remove_fixture(&paths);
}

#[test]
fn external_instructions_fall_back_only_when_missing() {
    let mut paths = paths();
    let config = AppConfig::default();

    let builtin = config.instructions(&paths).unwrap().unwrap();
    assert!(!builtin.is_empty());

    let prompt = paths.app_file.with_extension("md");

    fs::write(&prompt, "custom reflection").unwrap();

    paths.instructions_file = Some(prompt);
    assert_eq!(
        config.instructions(&paths).unwrap().as_deref(),
        Some("custom reflection")
    );

    paths.instructions_file = Some(paths.app_file.with_extension("missing.md"));
    assert_eq!(
        config.instructions(&paths).unwrap().as_deref(),
        Some(builtin.as_str())
    );

    paths.instructions_file = Some(paths.app_file.parent().unwrap().to_path_buf());
    assert!(config.instructions(&paths).is_err());

    remove_fixture(&paths);
}

#[test]
fn provider_location_does_not_change_the_database_location() {
    let mut paths = paths();
    let database = paths.database_file.clone();
    paths.providers_file = paths.app_file.with_extension("elsewhere.json");

    let config = AppConfig::load(&paths).unwrap();
    let json = serde_json::to_value(config).unwrap();

    assert_eq!(paths.database_file, database);

    assert!(json["agent"].get("providers_file").is_none());
    assert!(json["agent"].get("instructions_file").is_none());
    assert!(json["database"].get("path").is_none());

    remove_fixture(&paths);
}

#[test]
fn json_cannot_override_environment_paths() {
    let paths = paths();

    for text in [
        r#"{"agent":{"providers_file":"other.json"}}"#,
        r#"{"agent":{"instructions_file":"other.md"}}"#,
        r#"{"database":{"path":"other.db"}}"#,
    ] {
        fs::write(&paths.app_file, text).unwrap();
        assert!(AppConfig::load(&paths).is_err());
    }

    remove_fixture(&paths);
}

#[test]
fn save_targets_must_use_distinct_paths() {
    let mut paths = paths();
    paths.providers_file = paths.app_file.clone();

    assert!(AppConfig::load(&paths).is_err());

    paths.providers_file = paths.app_file.with_extension("providers.json");
    paths.database_file = paths.providers_file.clone();

    assert!(AppConfig::load(&paths).is_err());
    assert!(!paths.app_file.exists());

    remove_fixture(&paths);
}

#[test]
fn ui_locale_is_independent_and_rejects_unknown_values() {
    let paths = paths();
    fs::write(
        &paths.app_file,
        r#"{"ui":{"locale":"en"},"agent":{"max_steps":23}}"#,
    )
    .unwrap();

    let config = AppConfig::load(&paths).unwrap();
    let json = serde_json::to_value(config).unwrap();

    assert_eq!(json["ui"]["locale"], "en");
    assert_eq!(json["agent"]["max_steps"], 23);

    fs::write(&paths.app_file, r#"{"ui":{"locale":"unsupported"}}"#).unwrap();

    assert!(AppConfig::load(&paths).is_err());

    remove_fixture(&paths);
}
