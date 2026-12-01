//! Request-scoped transactions, matching the Python `TransactionMiddleware`:
//! every API request runs in one transaction that is committed when the response status is
//! below 400 and rolled back otherwise (including handler errors and panics).
//!
//! Handlers take a [`Db`] argument and run each statement with
//! `&mut **db.conn().await`. The guard is a temporary, so it is released at the end of the
//! statement. Never hold two guards at once: the second `conn()` would wait forever.
//!
//! The WebSocket endpoint does not use this. A socket can stay open for hours, and it must not
//! hold a transaction for that long.

use std::sync::{Arc, Mutex as SyncMutex};

use std::future::{Ready, ready};

use actix_web::dev::Payload;
use actix_web::{FromRequest, HttpMessage, HttpRequest};
use sqlx::{Postgres, Transaction};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};

use crate::error::ApiError;

/// Work to run once the transaction has committed (live broadcasts and pushes).
type AfterCommit = Box<dyn FnOnce() + Send>;

#[derive(Clone)]
pub struct Db {
    tx: Arc<Mutex<Option<Transaction<'static, Postgres>>>>,
    after_commit: Arc<SyncMutex<Vec<AfterCommit>>>,
    after_rollback: Arc<SyncMutex<Vec<AfterCommit>>>,
}

impl Db {
    pub fn new(tx: Transaction<'static, Postgres>) -> Self {
        Db {
            tx: Arc::new(Mutex::new(Some(tx))),
            after_commit: Arc::new(SyncMutex::new(Vec::new())),
            after_rollback: Arc::new(SyncMutex::new(Vec::new())),
        }
    }

    /// Runs `f` only if the request commits. Use it for live broadcasts and pushes, so clients
    /// never hear about a row that was rolled back.
    pub fn on_commit(&self, f: impl FnOnce() + Send + 'static) {
        push_callback(&self.after_commit, f);
    }

    /// Runs `f` only if the request does not commit (an error response, or a failed commit).
    /// Use it to undo side effects outside the database, such as a file written for a row.
    pub fn on_rollback(&self, f: impl FnOnce() + Send + 'static) {
        push_callback(&self.after_rollback, f);
    }

    /// The request's transaction. Use as `&mut **db.conn().await` for one statement.
    pub async fn conn(&self) -> MappedMutexGuard<'_, Transaction<'static, Postgres>> {
        MutexGuard::map(self.tx.lock().await, |slot| {
            slot.as_mut().expect("request transaction already finished")
        })
    }

    /// Commits or rolls back. Runs the on-commit callbacks only when the commit succeeded.
    /// Idempotent: a second call does nothing.
    pub async fn finish(&self, commit: bool) -> Result<(), sqlx::Error> {
        let tx = self.tx.lock().await.take();
        let result = match (tx, commit) {
            (Some(tx), true) => tx.commit().await,
            (Some(tx), false) => tx.rollback().await,
            (None, _) => Ok(()),
        };
        if commit && result.is_ok() {
            run_callbacks(&self.after_commit);
            // The rollback hooks are discarded: nothing was undone.
            take_callbacks(&self.after_rollback);
        } else {
            take_callbacks(&self.after_commit);
            run_callbacks(&self.after_rollback);
        }
        result
    }
}

fn push_callback(list: &SyncMutex<Vec<AfterCommit>>, f: impl FnOnce() + Send + 'static) {
    list.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(Box::new(f));
}

fn take_callbacks(list: &SyncMutex<Vec<AfterCommit>>) -> Vec<AfterCommit> {
    std::mem::take(&mut *list.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

fn run_callbacks(list: &SyncMutex<Vec<AfterCommit>>) {
    for callback in take_callbacks(list) {
        callback();
    }
}

/// Handlers take `db: Db` to reach the request transaction. The middleware inserts it.
impl FromRequest for Db {
    type Error = ApiError;
    type Future = Ready<Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        ready(
            req.extensions()
                .get::<Db>()
                .cloned()
                .ok_or_else(|| ApiError::internal("request transaction missing")),
        )
    }
}

/// True for paths that must not be wrapped in a request transaction.
pub fn bypasses_transaction(path: &str) -> bool {
    path == "/health" || path.starts_with("/api/ws/")
}
