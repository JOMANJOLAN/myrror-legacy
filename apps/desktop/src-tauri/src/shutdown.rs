//! 桌面端退出协调：停止接收命令，等待已接受的操作结束，再释放资源。

use crate::{error::CommandErrorCode, session::AppState};
use anyhow::{Result, bail};
use std::{
    future::Future,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{OnceCell, RwLock, RwLockReadGuard};

#[derive(Default)]
pub(crate) struct Shutdown {
    started: AtomicBool,
    operations: RwLock<()>,
    finished: OnceCell<()>,
}

/// 凭证覆盖整个命令生命周期；退出必须等所有凭证释放后才能关闭资源。
pub(crate) struct Operation<'a> {
    _guard: RwLockReadGuard<'a, ()>,
}

impl Shutdown {
    pub(crate) async fn operation(&self) -> Result<Operation<'_>> {
        if self.started.load(Ordering::Acquire) {
            bail!(CommandErrorCode::ShuttingDown);
        }

        let guard = self.operations.read().await;
        if self.started.load(Ordering::Acquire) {
            bail!(CommandErrorCode::ShuttingDown);
        }

        Ok(Operation { _guard: guard })
    }

    pub(crate) fn start(&self) -> bool {
        !self.started.swap(true, Ordering::AcqRel)
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.finished.get().is_some()
    }

    #[expect(
        clippy::await_holding_invalid_type,
        reason = "退出写锁专用于排空操作，必须持有到资源清理结束"
    )]
    pub(crate) async fn finish(&self, cleanup: impl Future<Output = ()>) {
        self.start();
        self.finished
            .get_or_init(|| async {
                let _drained = self.operations.write().await;
                cleanup.await;
            })
            .await;
    }
}

pub(crate) fn request_exit(app: &AppHandle, exit_code: i32) {
    if !app.state::<AppState>().shutdown.start() {
        return;
    }

    tracing::info!("graceful shutdown requested; waiting for active operations");
    if let Err(err) = app.emit("app-shutdown", ()) {
        tracing::debug!(%err, "failed to notify shutdown UI");
    }

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<AppState>().finish_shutdown().await;
        tracing::info!("graceful shutdown complete");
        app.exit(exit_code);
    });
}

pub(crate) fn listen_for_ctrl_c(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            match tokio::signal::ctrl_c().await {
                Ok(()) => request_exit(&app, 0),
                Err(err) => {
                    tracing::warn!(%err, "failed to listen for Ctrl+C");
                    break;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn shutdown_waits_for_accepted_operations_and_runs_cleanup_once() {
        let shutdown = Arc::new(Shutdown::default());
        let operation = shutdown.operation().await.unwrap();
        assert!(shutdown.start());
        assert!(!shutdown.start());
        assert!(shutdown.operation().await.is_err());

        let (cleaned, result) = oneshot::channel();
        let worker = Arc::clone(&shutdown);
        let task = tokio::spawn(async move {
            worker
                .finish(async {
                    cleaned.send(()).unwrap();
                })
                .await;
        });

        tokio::task::yield_now().await;
        assert!(!task.is_finished());
        assert!(!shutdown.is_finished());
        drop(operation);

        result.await.unwrap();
        task.await.unwrap();
        assert!(shutdown.is_finished());
        shutdown
            .finish(async {
                panic!("cleanup must run once");
            })
            .await;
        assert!(shutdown.operation().await.is_err());
    }

    #[tokio::test]
    async fn shutdown_without_operations_finishes_immediately() {
        let shutdown = Shutdown::default();
        shutdown.finish(async {}).await;
        assert!(shutdown.is_finished());
        assert!(!shutdown.start());
        assert!(shutdown.operation().await.is_err());
    }
}
