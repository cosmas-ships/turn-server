use axum::extract::ws::Message;
use dashmap::DashMap;
use tokio::sync::mpsc::UnboundedSender;

pub struct PeerRegistry {
    map: DashMap<String, UnboundedSender<Message>>,
}

impl PeerRegistry {
    pub fn new() -> Self {
        PeerRegistry { map: DashMap::new() }
    }

    pub fn register(&self, peer_id: String, sender: UnboundedSender<Message>) {
        self.map.insert(peer_id, sender);
    }

    pub fn unregister(&self, peer_id: &str) {
        self.map.remove(peer_id);
    }

    /// Returns false if the peer is not found or the channel is closed.
    pub fn send_to(&self, peer_id: &str, message: Message) -> bool {
        match self.map.get(peer_id) {
            Some(tx) => tx.send(message).is_ok(),
            None => false,
        }
    }
}
