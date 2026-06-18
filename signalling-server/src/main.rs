mod message;
mod peer;
mod room;
mod token;

use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Json;
use axum::Router;
use tokio::sync::mpsc;
use tower_http::cors::CorsLayer;
use uuid::Uuid;

use message::{ClientMessage, ServerMessage};
use peer::PeerRegistry;
use room::RoomRegistry;
use token::{generate_credentials, TokenConfig};

#[derive(Clone)]
struct AppState {
    rooms: Arc<RoomRegistry>,
    peers: Arc<PeerRegistry>,
    token_config: Arc<TokenConfig>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let state = AppState {
        rooms: Arc::new(RoomRegistry::new()),
        peers: Arc::new(PeerRegistry::new()),
        token_config: Arc::new(token_config_from_env()),
    };

    let app = Router::new()
        .route("/ws", get(ws_handler))
        .route("/turn-credentials", get(turn_credentials_handler))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_owned());
    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    tracing::info!("Signalling server listening on {addr}");
    axum::serve(listener, app).await.unwrap();
}

fn token_config_from_env() -> TokenConfig {
    let default = TokenConfig::default();
    TokenConfig {
        secret: std::env::var("TURN_SECRET").unwrap_or(default.secret),
        realm: std::env::var("TURN_REALM").unwrap_or(default.realm),
        turn_host: std::env::var("TURN_HOST").unwrap_or(default.turn_host),
        turn_port: std::env::var("TURN_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default.turn_port),
        ttl_secs: std::env::var("TURN_TTL")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default.ttl_secs),
    }
}

async fn turn_credentials_handler(State(state): State<AppState>) -> impl IntoResponse {
    let creds = generate_credentials(&state.token_config);
    let expiry = creds.username.split_once(':').map(|(e, _)| e).unwrap_or("?");
    tracing::info!(username = %creds.username, expiry = %expiry, "issued TURN credentials");
    Json(creds)
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    let peer_id = Uuid::new_v4().to_string();
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    state.peers.register(peer_id.clone(), tx);

    tracing::info!(peer_id = %peer_id, "peer connected");

    let mut current_room: Option<String> = None;

    loop {
        tokio::select! {
            Some(msg) = rx.recv() => {
                if socket.send(msg).await.is_err() {
                    break;
                }
            }
            result = socket.recv() => {
                match result {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ClientMessage>(&text) {
                            Ok(client_msg) => {
                                let should_break = on_client_message(
                                    client_msg, &peer_id, &state, &mut current_room,
                                );
                                if should_break { break; }
                            }
                            Err(e) => {
                                tracing::warn!(peer_id = %peer_id, error = %e, "unparseable message");
                                let err = ServerMessage::Error { message: format!("invalid message: {e}") };
                                let _ = socket.send(err.to_ws()).await;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(e)) => {
                        tracing::warn!(peer_id = %peer_id, error = %e, "websocket error");
                        break;
                    }
                    Some(Ok(_)) => {} // ignore ping / pong / binary
                }
            }
        }
    }

    cleanup(&peer_id, &current_room, &state);
    tracing::info!(peer_id = %peer_id, "peer disconnected");
}

fn on_client_message(
    msg: ClientMessage,
    peer_id: &str,
    state: &AppState,
    current_room: &mut Option<String>,
) -> bool {
    match msg {
        ClientMessage::Join { room_id } => {
            tracing::info!(peer_id = %peer_id, room_id = %room_id, "recv Join");

            let existing = state.rooms.join_room(&room_id, peer_id);

            let joined = ServerMessage::Joined { peer_id: peer_id.to_string(), peers: existing.clone() };
            state.peers.send_to(peer_id, joined.to_ws());
            tracing::info!(peer_id = %peer_id, peers = ?existing, "sent Joined");

            for other in &existing {
                let notif = ServerMessage::PeerJoined { peer_id: peer_id.to_string() };
                if state.peers.send_to(other, notif.to_ws()) {
                    tracing::info!(to = %other, new_peer = %peer_id, "sent PeerJoined");
                }
            }

            *current_room = Some(room_id);
            false
        }
        ClientMessage::Offer { to, sdp } => {
            tracing::info!(peer_id = %peer_id, to = %to, "recv Offer");
            let fwd = ServerMessage::Offer { from: peer_id.to_string(), sdp };
            let sent = state.peers.send_to(&to, fwd.to_ws());
            tracing::info!(peer_id = %peer_id, to = %to, sent = %sent, "forwarded Offer");
            false
        }
        ClientMessage::Answer { to, sdp } => {
            tracing::info!(peer_id = %peer_id, to = %to, "recv Answer");
            let fwd = ServerMessage::Answer { from: peer_id.to_string(), sdp };
            let sent = state.peers.send_to(&to, fwd.to_ws());
            tracing::info!(peer_id = %peer_id, to = %to, sent = %sent, "forwarded Answer");
            false
        }
        ClientMessage::IceCandidate { to, candidate, sdp_mid, sdp_mline_index } => {
            tracing::info!(peer_id = %peer_id, to = %to, "recv IceCandidate");
            let fwd = ServerMessage::IceCandidate { from: peer_id.to_string(), candidate, sdp_mid, sdp_mline_index };
            state.peers.send_to(&to, fwd.to_ws());
            false
        }
        ClientMessage::Leave => {
            tracing::info!(peer_id = %peer_id, "recv Leave");
            true
        }
    }
}

fn cleanup(peer_id: &str, current_room: &Option<String>, state: &AppState) {
    state.peers.unregister(peer_id);
    if let Some(room_id) = current_room {
        let remaining = state.rooms.leave_room(room_id, peer_id);
        for other in &remaining {
            let msg = ServerMessage::PeerLeft { peer_id: peer_id.to_string() };
            if state.peers.send_to(other, msg.to_ws()) {
                tracing::info!(to = %other, left_peer = %peer_id, "sent PeerLeft");
            }
        }
    }
}
