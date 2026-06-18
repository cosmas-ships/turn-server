use dashmap::DashMap;

pub struct RoomRegistry {
    map: DashMap<String, Vec<String>>,
}

impl RoomRegistry {
    pub fn new() -> Self {
        RoomRegistry { map: DashMap::new() }
    }

    /// Adds `peer_id` to `room_id` and returns the peers that were already there.
    pub fn join_room(&self, room_id: &str, peer_id: &str) -> Vec<String> {
        let mut entry = self.map.entry(room_id.to_string()).or_default();
        let existing = entry.clone();
        entry.push(peer_id.to_string());
        existing
    }

    /// Removes `peer_id` from `room_id`, deletes the room if empty, and returns remaining peers.
    pub fn leave_room(&self, room_id: &str, peer_id: &str) -> Vec<String> {
        let remaining = match self.map.get_mut(room_id) {
            Some(mut peers) => {
                peers.retain(|p| p != peer_id);
                peers.clone()
            }
            None => return vec![],
        };
        if remaining.is_empty() {
            self.map.remove(room_id);
        }
        remaining
    }

    pub fn peer_count(&self, room_id: &str) -> usize {
        self.map.get(room_id).map(|r| r.len()).unwrap_or(0)
    }
}
