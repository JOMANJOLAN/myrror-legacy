//! 导入 QQ 资料，仅打印数量，不输出正文或身份信息。

use anyhow::{Context, Result, ensure};
use import::{DevQqExtractor, QqExtractor};
use myrror_store::Store;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    ensure!(args.len() == 2, "usage: import_qq <myrror-home> <qq-json>");

    // 工具适配和持久化由入口串联，import 与 store 互不承担对方职责。
    let input = DevQqExtractor::new(&args[1])
        .extract()
        .context("extract qq data")?;

    let store = Store::open(args[0].join("myrror.db"))
        .await
        .context("open store")?;

    let result = store.import_qq(&input).await.context("persist qq data");

    store.close().await;
    println!("{}", serde_json::to_string(&result?)?);

    Ok(())
}
