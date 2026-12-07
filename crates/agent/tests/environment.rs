use agent::{
    config::{ConfigPaths, load_environment},
    llm_router::ProviderRegistry,
};
use std::{fs, path::PathBuf, process::Command};

#[test]
fn environment_probe() {
    let Ok(mode) = std::env::var("MYRROR_ENV_TEST") else {
        return;
    };
    match mode.as_str() {
        "logging" => agent::config::init_logging(&agent::config::LoggingConfig {
            filter: "info".into(),
        })
        .unwrap(),
        "missing" => assert!(ConfigPaths::from_env().is_err()),
        "release" => {
            load_environment().unwrap();
            assert!(ConfigPaths::from_env().is_err());
        }
        "malformed" => {
            let error = load_environment().unwrap_err().to_string();
            assert!(!error.contains("private-fixture-key"));
        }
        _ => {
            load_environment().unwrap();

            let paths = ConfigPaths::from_env().unwrap();
            let home = PathBuf::from(std::env::var_os("MYRROR_EXPECT_HOME").unwrap());

            assert_eq!(paths.app_file, home.join("config/app.json"));
            assert_eq!(paths.providers_file, home.join("config/providers.json"));
            assert_eq!(paths.database_file, home.join("myrror.db"));
            assert_eq!(
                paths.instructions_file,
                Some(home.join("config/prompts/reflection.md"))
            );
        }
    }
}

#[cfg(test)]
fn run_probe(mode: &str, variables: &[(&str, String)]) {
    let root = std::env::temp_dir().join(format!("myrror-env-{}", uuid::Uuid::new_v4()));
    let nested = root.join("apps/desktop");

    fs::create_dir_all(&nested).unwrap();

    if matches!(mode, "dotenv" | "dotenv_default" | "release") {
        let template = include_str!("../../../.env.example");

        fs::write(
            root.join(".env"),
            template.replace(
                "/absolute/path/to/myrror",
                &root.to_string_lossy().replace('\\', "/"),
            ),
        )
        .unwrap();
    } else if mode == "malformed" {
        fs::write(root.join(".env"), "DEEPSEEK_API_KEY='private-fixture-key").unwrap();
    }

    let expected = if mode == "dotenv_default" {
        root.clone()
    } else {
        nested.join("home")
    };

    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .env_clear()
        .env("MYRROR_ENV_TEST", mode)
        .env("MYRROR_EXPECT_HOME", expected)
        .args(["--exact", "environment_probe"])
        .current_dir(&nested);

    if let Some(system_root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", system_root);
    }

    for (name, value) in variables {
        command.env(name, value);
    }

    let output = command.output().unwrap();
    fs::remove_dir_all(root).unwrap();

    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn missing_home_does_not_trigger_directory_discovery() {
    run_probe("missing", &[]);
}

#[test]
fn legacy_file_variables_do_not_replace_home() {
    run_probe(
        "missing",
        &[
            ("MYRROR_CONFIG", "app.json".into()),
            ("MYRROR_PROVIDERS", "providers.json".into()),
            ("MYRROR_DB", "legacy.db".into()),
        ],
    );
}

#[test]
fn empty_home_is_rejected() {
    run_probe("missing", &[("MYRROR_HOME", " ".into())]);
}

#[test]
#[cfg(debug_assertions)]
fn development_dotenv_environment_wins() {
    run_probe("dotenv", &[("MYRROR_HOME", "home".into())]);
}

#[test]
#[cfg(debug_assertions)]
fn development_dotenv_loads_home_from_parent() {
    run_probe("dotenv_default", &[]);
}

#[test]
fn relative_home_resolves_all_paths_without_dotenv() {
    run_probe("process", &[("MYRROR_HOME", "home".into())]);
}

#[test]
fn legacy_file_variables_cannot_override_home_layout() {
    run_probe(
        "process",
        &[
            ("MYRROR_HOME", "home".into()),
            ("MYRROR_CONFIG", "other.json".into()),
            ("MYRROR_PROVIDERS", "other-providers.json".into()),
            ("MYRROR_DB", "other.db".into()),
            ("MYRROR_INSTRUCTIONS", String::new()),
        ],
    );
}

#[test]
#[cfg(debug_assertions)]
fn dotenv_errors_do_not_echo_secret_values() {
    run_probe("malformed", &[]);
}

#[test]
fn provider_example_covers_operation_specific_extra_body() {
    let registry =
        ProviderRegistry::from_json(include_str!("../../../config/providers.json.example"))
            .unwrap();
    registry.validate().unwrap();

    let body = registry.providers["deepseek"].models[0]
        .extra_body
        .as_ref()
        .unwrap();

    for operation in [
        "ChatCompletionClient::complete",
        "ChatCompletionClient::stream",
    ] {
        assert_eq!(body[operation]["thinking"]["type"], "disabled");
    }
}

#[test]
#[cfg(not(debug_assertions))]
fn release_does_not_load_development_dotenv() {
    run_probe("release", &[]);
}

#[test]
fn logging_ignores_process_filter_overrides() {
    run_probe("logging", &[("RUST_LOG", "[invalid".into())]);
}

#[test]
fn provider_configuration_rejects_environment_key_sources() {
    let input = serde_json::json!({"providers":{"p":{
        "id":"p", "name":"Test", "providerType":"custom",
        "baseUrl":"https://example.test/v1", "apiKeyEnv":"IGNORED_TEST_KEY",
        "models":[{"id":"m", "model":"remote"}]
    }}});
    assert!(ProviderRegistry::from_json(&input.to_string()).is_err());
}
