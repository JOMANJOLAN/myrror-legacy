use import::{DevQqExtractor, DevWeChatExtractor, QqExtractor, WeChatExtractor};
use myrror_store::Store;

#[tokio::test]
async fn imports_native_platform_json_without_a_format_version() {
    let path = std::env::temp_dir().join(format!(
        "myrror-platform-import-{}.json",
        std::process::id()
    ));

    std::fs::write(
        &path,
        serde_json::to_vec(&serde_json::json!({
            "owner_wxid":"self", "users":[{"wxid":"self"}],
            "contacts":[],"chats":[],"members":[],"messages":[]
        }))
        .unwrap(),
    )
    .unwrap();

    let store = Store::in_memory().await.unwrap();

    assert_eq!(
        store
            .import_wechat(&DevWeChatExtractor::new(&path).extract().unwrap())
            .await
            .unwrap()
            .users,
        1
    );
    assert_eq!(
        store
            .import_wechat(&DevWeChatExtractor::new(&path).extract().unwrap())
            .await
            .unwrap()
            .inserted_messages,
        0
    );

    assert!(DevQqExtractor::new(&path).extract().is_err());

    store.close().await;
    std::fs::remove_file(path).unwrap();
}

#[test]
fn adapters_return_platform_data_without_a_store() {
    struct AlternateQqTool;

    impl import::QqExtractor for AlternateQqTool {
        fn extract(&self) -> Result<myrror_common::chat::QqImport, import::ExtractError> {
            // 另一个工具用 account 而不是 owner_uid；映射留在该适配器内。
            let source = serde_json::json!({"account":"self"});
            Ok(myrror_common::chat::QqImport {
                owner_uid: source["account"].as_str().unwrap().to_owned(),
                users: vec![],
                contacts: vec![],
                chats: vec![],
                members: vec![],
                messages: vec![],
            })
        }
    }

    let source: &dyn import::QqExtractor = &AlternateQqTool;
    assert_eq!(source.extract().unwrap().owner_uid, "self");
}
