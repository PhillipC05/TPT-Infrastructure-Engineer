use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::util::iso_or_now;

#[derive(Debug, Clone, Serialize)]
pub struct Presence {
    pub user_id: String,
    pub name: String,
    pub page: String,
    pub cursor_x: Option<f64>,
    pub cursor_y: Option<f64>,
    pub last_seen: String,
    pub is_typing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentLock {
    pub document_id: String,
    pub document_type: String,
    pub user_id: String,
    pub user_name: String,
    pub locked_at: String,
}

struct Conn {
    presence: Presence,
    tx: UnboundedSender<String>,
}

#[derive(Default)]
struct Inner {
    connections: HashMap<String, HashMap<u64, Conn>>,
    locks: HashMap<String, DocumentLock>,
}

pub struct WsManager {
    inner: Mutex<Inner>,
}

impl Default for WsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WsManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn register(
        &self,
        project_id: &str,
        user_id: &str,
        name: &str,
        tx: UnboundedSender<String>,
    ) -> (u64, Vec<Presence>) {
        let id = fastrand::u64(1..u64::MAX);
        let presence = Presence {
            user_id: user_id.to_string(),
            name: name.to_string(),
            page: "project".to_string(),
            cursor_x: None,
            cursor_y: None,
            last_seen: iso_or_now(None),
            is_typing: false,
        };

        let mut inner = self.inner.lock().unwrap();
        inner
            .connections
            .entry(project_id.to_string())
            .or_default()
            .insert(
                id,
                Conn {
                    presence: presence.clone(),
                    tx,
                },
            );
        let users = inner
            .connections
            .get(project_id)
            .map(|conns| conns.values().map(|c| c.presence.clone()).collect())
            .unwrap_or_default();
        (id, users)
    }

    pub fn unregister(&self, project_id: &str, connection_id: u64) -> Option<Presence> {
        let mut inner = self.inner.lock().unwrap();
        let presence = inner
            .connections
            .get_mut(project_id)
            .and_then(|conns| conns.remove(&connection_id))
            .map(|conn| conn.presence);

        if let Some(ref presence) = presence {
            // Release every lock held by this user (mirrors the Python manager).
            inner
                .locks
                .retain(|_, lock| lock.user_id != presence.user_id);
        }

        if inner
            .connections
            .get(project_id)
            .map(|conns| conns.is_empty())
            .unwrap_or(false)
        {
            inner.connections.remove(project_id);
        }

        presence
    }

    pub fn send_to(&self, project_id: &str, connection_id: u64, value: &Value) {
        let payload = value.to_string();
        let inner = self.inner.lock().unwrap();
        if let Some(conn) = inner
            .connections
            .get(project_id)
            .and_then(|conns| conns.get(&connection_id))
        {
            let _ = conn.tx.send(payload);
        }
    }

    pub fn broadcast(&self, project_id: &str, value: &Value, except: Option<u64>) {
        let payload = value.to_string();
        let inner = self.inner.lock().unwrap();
        if let Some(conns) = inner.connections.get(project_id) {
            for (id, conn) in conns {
                if Some(*id) == except {
                    continue;
                }
                let _ = conn.tx.send(payload.clone());
            }
        }
    }

    pub fn send_notification(&self, user_id: &str, notification: Value) {
        let payload = serde_json::json!({
            "type": "notification",
            "notification": notification,
        })
        .to_string();
        let inner = self.inner.lock().unwrap();
        for conns in inner.connections.values() {
            for conn in conns.values() {
                if conn.presence.user_id == user_id {
                    let _ = conn.tx.send(payload.clone());
                }
            }
        }
    }

    pub fn presence_list(&self, project_id: &str) -> Vec<Presence> {
        let inner = self.inner.lock().unwrap();
        inner
            .connections
            .get(project_id)
            .map(|conns| conns.values().map(|c| c.presence.clone()).collect())
            .unwrap_or_default()
    }

    pub fn locks_for_project(&self, project_id: &str) -> Vec<DocumentLock> {
        let inner = self.inner.lock().unwrap();
        inner
            .locks
            .values()
            .filter(|lock| lock.document_id.starts_with(project_id))
            .cloned()
            .collect()
    }

    pub fn update_cursor(
        &self,
        project_id: &str,
        connection_id: u64,
        x: Option<f64>,
        y: Option<f64>,
        page: Option<String>,
    ) -> Option<Presence> {
        let mut inner = self.inner.lock().unwrap();
        let conn = inner
            .connections
            .get_mut(project_id)
            .and_then(|conns| conns.get_mut(&connection_id))?;
        conn.presence.cursor_x = x;
        conn.presence.cursor_y = y;
        if let Some(page) = page {
            conn.presence.page = page;
        }
        conn.presence.last_seen = iso_or_now(None);
        Some(conn.presence.clone())
    }

    pub fn set_typing(&self, project_id: &str, connection_id: u64, typing: bool) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(conn) = inner
            .connections
            .get_mut(project_id)
            .and_then(|conns| conns.get_mut(&connection_id))
        {
            conn.presence.is_typing = typing;
            conn.presence.last_seen = iso_or_now(None);
        }
    }

    pub fn try_lock(
        &self,
        document_id: &str,
        document_type: &str,
        user_id: &str,
        user_name: &str,
    ) -> Result<DocumentLock, DocumentLock> {
        let mut inner = self.inner.lock().unwrap();
        if let Some(existing) = inner.locks.get(document_id) {
            return Err(existing.clone());
        }
        let lock = DocumentLock {
            document_id: document_id.to_string(),
            document_type: document_type.to_string(),
            user_id: user_id.to_string(),
            user_name: user_name.to_string(),
            locked_at: iso_or_now(None),
        };
        inner.locks.insert(document_id.to_string(), lock.clone());
        Ok(lock)
    }

    pub fn unlock(&self, document_id: &str, user_id: &str) -> bool {
        let mut inner = self.inner.lock().unwrap();
        match inner.locks.get(document_id) {
            Some(lock) if lock.user_id == user_id => {
                inner.locks.remove(document_id);
                true
            }
            _ => false,
        }
    }
}
