use serde_json::json;
use store::{
    Store,
    config::{QueryConfig, StoreConfig},
};

#[tokio::test]
async fn configured_query_limits_are_enforced() {
    let query = QueryConfig {
        max_rows: 2,
        max_columns: 2,
        max_parameters: 1,
        ..QueryConfig::default()
    };

    let store = Store::in_memory_with_config(&StoreConfig::default(), &query)
        .await
        .unwrap();

    let result = store
        .query_database(r"with n(x) as (values(1),(2),(3)) select x from n", &[])
        .await
        .unwrap();

    assert_eq!(result.rows.len(), 2);
    assert!(result.truncated);
    assert!(store.query_database(r"select 1, 2, 3", &[]).await.is_err());
    assert!(
        store
            .query_database(r"select ?, ?", &[json!(1), json!(2)])
            .await
            .is_err()
    );
    assert_eq!(store.query_config().max_rows, 2);
}

#[test]
fn defaults_and_invalid_limits() {
    let store = serde_json::from_str::<StoreConfig>("{}").unwrap();
    let query = serde_json::from_str::<QueryConfig>("{}").unwrap();

    assert_eq!(store.write_pool.max_connections, 5);
    assert_eq!(store.query_pool.max_connections, 4);
    assert_eq!(query.max_rows, 200);
    assert!(store.validate().is_ok());
    assert!(query.validate().is_ok());
    assert!(
        QueryConfig {
            max_rows: 0,
            ..query.clone()
        }
        .validate()
        .is_err()
    );
    assert!(
        QueryConfig {
            max_vm_steps: 0,
            ..query
        }
        .validate()
        .is_err()
    );
}
