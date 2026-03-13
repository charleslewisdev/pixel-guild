use guildwire::protocol::Event;
use guildwire::session::SessionTracker;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};

pub struct DaemonState {
    pub sessions: RwLock<HashMap<String, SessionTracker>>,
    pub event_tx: broadcast::Sender<Event>,
}

impl DaemonState {
    pub fn new() -> Arc<Self> {
        let (event_tx, _) = broadcast::channel(1024);
        Arc::new(Self {
            sessions: RwLock::new(HashMap::new()),
            event_tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.event_tx.subscribe()
    }

    pub fn emit(&self, event: Event) {
        // Ignore errors — no receivers is fine.
        let _ = self.event_tx.send(event);
    }
}
