mod auth;
mod config;
mod relay;

use std::sync::Arc;

use tokio::net::UdpSocket;
use turn::relay::relay_range::RelayAddressGeneratorRanges;
use turn::server::config::{ConnConfig, ServerConfig};
use turn::server::Server;
use webrtc_util::vnet::net::Net;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let settings = config::ServerSettings::from_env()?;
    let cred_count = settings.credentials.len();

    let secret = std::env::var("TURN_SECRET").unwrap_or_else(|_| "devsecret".to_string());

    let socket = Arc::new(UdpSocket::bind(format!("0.0.0.0:{}", settings.port)).await?);
    let auth_handler = Arc::new(auth::create_auth_handler(secret, settings.credentials, &settings.realm));
    let relay_cfg = relay::create_relay_config(&settings.public_ip, settings.min_port, settings.max_port)?;

    log::info!("Realm: {}", settings.realm);
    log::info!("Listen address: 0.0.0.0:{}", settings.port);
    log::info!("Public IP: {}", settings.public_ip);
    log::info!(
        "Relay port range: {}-{} ({} ports available)",
        relay_cfg.min_port,
        relay_cfg.max_port,
        relay::relay_port_count(&relay_cfg)
    );
    log::info!("Credentials loaded: {} user(s)", cred_count);

    let server = Server::new(ServerConfig {
        conn_configs: vec![ConnConfig {
            conn: socket,
            relay_addr_generator: Box::new(RelayAddressGeneratorRanges {
                relay_address: relay_cfg.public_ip,
                min_port: relay_cfg.min_port,
                max_port: relay_cfg.max_port,
                max_retries: 10,
                address: "0.0.0.0".to_owned(),
                net: Arc::new(Net::new(None)),
            }),
        }],
        realm: settings.realm,
        auth_handler,
        channel_bind_timeout: std::time::Duration::from_secs(0),
        alloc_close_notify: None,
    })
    .await?;

    log::info!("TURN server ready");

    tokio::signal::ctrl_c().await?;
    log::info!("Ctrl+C received, shutting down...");

    server.close().await?;
    log::info!("All connections closed");
    log::info!("Goodbye");

    Ok(())
}
