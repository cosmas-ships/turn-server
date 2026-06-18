use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Join { room_id: String },
    Offer { to: String, sdp: String },
    Answer { to: String, sdp: String },
    IceCandidate { to: String, candidate: String, sdp_mid: String, sdp_mline_index: u32 },
    Leave,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Joined { peer_id: String, peers: Vec<String> },
    PeerJoined { peer_id: String },
    PeerLeft { peer_id: String },
    Offer { from: String, sdp: String },
    Answer { from: String, sdp: String },
    IceCandidate { from: String, candidate: String, sdp_mid: String, sdp_mline_index: u32 },
    Error { message: String },
}

impl ServerMessage {
    pub fn to_ws(&self) -> axum::extract::ws::Message {
        let json = serde_json::to_string(self).expect("ServerMessage always serializes");
        axum::extract::ws::Message::Text(json.into())
    }
}
