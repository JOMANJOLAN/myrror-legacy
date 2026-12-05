//! 内置工具的公开行为与查询边界。

use agent::{
    agent::ExecutionContext,
    tools::{ToolBox, builtin_tools, into_toolbox},
};
use myrror_store::Store;
use serde_json::{Value, json};
use std::sync::Arc;

#[cfg(test)]
async fn setup() -> ToolBox {
    let store = Arc::new(Store::in_memory().await.unwrap());

    store
        .save_profile_fact("Alice", "likes hiking", &[], &[])
        .await
        .unwrap();

    store
        .save_observation("a useful observation", &[], &[])
        .await
        .unwrap();

    into_toolbox(builtin_tools(store)).unwrap()
}

#[cfg(test)]
async fn query(tools: &ToolBox, sql: &str, parameters: Value) -> Result<Value, String> {
    let tool = tools
        .get("query_database")
        .expect("unified query tool must be registered");

    let output = tool
        .execute(
            &json!({"sql": sql, "parameters": parameters}),
            &ExecutionContext::new(),
        )
        .await
        .map_err(|err| err.to_string())?;

    serde_json::from_str(&output).map_err(|err| err.to_string())
}

#[tokio::test]
async fn registers_only_unified_reads_environment_and_business_writes() {
    let tools = setup().await;
    let mut names = tools.keys().map(String::as_str).collect::<Vec<_>>();
    names.sort();

    assert_eq!(
        names,
        [
            "get_environment",
            "query_database",
            "save_observation",
            "save_profile_fact"
        ]
    );

    assert!(tools["save_observation"].requires_confirmation());
    assert!(tools["save_profile_fact"].requires_confirmation());
}

#[tokio::test]
async fn queries_live_data_with_parameters_ctes_and_aggregations() {
    let tools = setup().await;

    let result = query(
        &tools,
        concat!(
            r"with selected as (select * from profile_facts where person_key = ?) ",
            r"select person_key, count(*) as total from selected group by person_key",
        ),
        json!(["Alice"]),
    )
    .await
    .unwrap();

    assert_eq!(result["columns"], json!(["person_key", "total"]));
    assert_eq!(result["rows"], json!([["Alice", 1]]));
    assert_eq!(result["truncated"], false);

    let description = tools["query_database"].description();

    assert!(description.contains("qq_messages"));
    assert!(description.contains("wechat_messages"));
    assert!(description.contains("content_json"));
    assert!(description.contains("qq_evidence_json"));
    assert!(description.contains("wechat_evidence_json"));
}

#[tokio::test]
async fn read_only_pool_rejects_database_writes() {
    let tools = setup().await;

    for sql in [
        r"delete from profile_facts returning id",
        r"update observations set text = 'changed'",
        r"create table surprise (id integer)",
    ] {
        assert!(
            query(&tools, sql, json!([])).await.is_err(),
            "must reject: {sql}"
        );
    }

    let result = query(&tools, r"select count(*) from profile_facts", json!([]))
        .await
        .unwrap();

    assert_eq!(result["rows"], json!([[1]]));
}

#[tokio::test]
async fn sqlite_queries_are_not_restricted_by_an_application_policy() {
    let tools = setup().await;

    for sql in [
        r"select count(*) from executions",
        r"select count(*) from conversation_events",
        r"select name from sqlite_schema order by name",
        r"pragma table_info(profile_facts)",
        r"select name from pragma_table_info('profile_facts')",
    ] {
        query(&tools, sql, json!([])).await.unwrap();
    }

    let result = query(&tools, r"select value from json_each('[1,2]')", json!([]))
        .await
        .unwrap();

    assert_eq!(result["rows"], json!([[1], [2]]));
}

#[tokio::test]
async fn bounds_rows_and_rejects_excessive_work_and_values() {
    let tools = setup().await;

    let result = query(
        &tools,
        concat!(
            r"with recursive n(x) as (values(1) union all select x+1 from n where ",
            r"x<250) select x from n",
        ),
        json!([]),
    )
    .await
    .unwrap();

    assert_eq!(result["rows"].as_array().unwrap().len(), 200);
    assert_eq!(result["truncated"], true);

    assert!(
        query(&tools, r"select hex(zeroblob(10000000))", json!([]))
            .await
            .is_err()
    );
    assert!(
        query(
            &tools,
            concat!(
                r"with recursive n(x) as (values(1) union all select x+1 from n) select ",
                r"sum(x) from n",
            ),
            json!([])
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn reports_typed_values_empty_columns_and_truncation_without_losing_names() {
    let tools = setup().await;

    let result = query(
        &tools,
        r"select null as empty, 1 as duplicate, 2.5 as duplicate, 'text' as text",
        json!([]),
    )
    .await
    .unwrap();
    assert_eq!(
        result["columns"],
        json!(["empty", "duplicate", "duplicate", "text"])
    );
    assert_eq!(result["rows"], json!([[null, 1, 2.5, "text"]]));

    let empty = query(&tools, r"select fact from profile_facts where 0", json!([]))
        .await
        .unwrap();

    assert_eq!(empty["columns"], json!(["fact"]));
    assert_eq!(empty["rows"], json!([]));

    let large = query(
        &tools,
        concat!(
            r"with recursive n(x) as (values(1) union all select x+1 from n where ",
            r"x<200) select printf('%01000d', x) from n",
        ),
        json!([]),
    )
    .await
    .unwrap();

    assert_eq!(large["truncated"], true);
    assert!(serde_json::to_vec(&large).unwrap().len() <= 65536);
    assert!(
        query(&tools, r"select ?", json!([{"invalid": "parameter"}]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn environment_snapshot_contains_current_time_cached_system_and_execution() {
    let tools = setup().await;
    let tool = tools
        .get("get_environment")
        .expect("environment tool must be registered");
    let context = ExecutionContext::new();
    let output = tool.execute(&json!({}), &context).await.unwrap();
    let snapshot: Value = serde_json::from_str(&output).unwrap();

    assert!(
        (snapshot["time"]["unix_seconds"].as_i64().unwrap() - chrono::Utc::now().timestamp()).abs()
            < 5
    );
    assert_eq!(snapshot["system"]["arch"], std::env::consts::ARCH);
    assert_eq!(snapshot["execution"]["id"], context.execution_id);
    assert_eq!(snapshot["execution"]["step"], 0);
    assert!(
        snapshot["system"]["logical_cpu_count"].is_null()
            || snapshot["system"]["logical_cpu_count"].as_u64().unwrap() > 0
    );

    let second: Value =
        serde_json::from_str(&tool.execute(&json!({}), &context).await.unwrap()).unwrap();

    assert_eq!(snapshot["system"], second["system"]);
    assert!(!tool.requires_confirmation());
}

#[tokio::test]
async fn sqlite_preserves_literals_and_accepts_deep_expressions() {
    let tools = setup().await;
    let result = query(
        &tools,
        concat!(
            r"with executions as (select 'literal; DELETE FROM profile_facts' as text)",
            r" select text from executions",
        ),
        json!([]),
    )
    .await
    .unwrap();

    assert_eq!(
        result["rows"],
        json!([["literal; DELETE FROM profile_facts"]])
    );

    let sql = format!(r"select {}", vec!["1"; 200].join(" + "));
    let result = query(&tools, &sql, json!([])).await.unwrap();

    assert_eq!(result["rows"], json!([[200]]));
}
