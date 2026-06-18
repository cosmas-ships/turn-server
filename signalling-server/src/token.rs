use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

#[derive(Clone, Debug)]
pub struct TokenConfig {
    pub secret: String,
    pub realm: String,
    pub ttl_secs: u64,
    pub turn_host: String,
    pub turn_port: u16,
}

impl Default for TokenConfig {
    fn default() -> Self {
        TokenConfig {
            secret: "devsecret".to_string(),
            realm: "turn.example.com".to_string(),
            ttl_secs: 86400,
            turn_host: "127.0.0.1".to_string(),
            turn_port: 3478,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TurnCredentials {
    pub username: String,
    pub credential: String,
    pub ttl: u64,
    pub uris: Vec<String>,
}

pub fn generate_credentials(config: &TokenConfig) -> TurnCredentials {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before unix epoch")
        .as_secs();
    let expiry = now + config.ttl_secs;

    let username = format!("{expiry}:user");

    let mut mac = HmacSha1::new_from_slice(config.secret.as_bytes())
        .expect("HMAC can take key of any size");
    mac.update(username.as_bytes());
    let credential = STANDARD.encode(mac.finalize().into_bytes());

    let uris = vec![
        format!("turn:{}:{}?transport=udp", config.turn_host, config.turn_port),
        format!("turn:{}:{}?transport=tcp", config.turn_host, config.turn_port),
    ];

    TurnCredentials {
        username,
        credential,
        ttl: config.ttl_secs,
        uris,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_well_formed_credentials() {
        let config = TokenConfig {
            secret: "test-secret".to_string(),
            realm: "turn.example.com".to_string(),
            ttl_secs: 3600,
            turn_host: "127.0.0.1".to_string(),
            turn_port: 3478,
        };

        let creds = generate_credentials(&config);

        let (expiry_part, label_part) = creds
            .username
            .split_once(':')
            .expect("username must contain a colon");
        assert!(expiry_part.parse::<u64>().is_ok(), "expiry must be a unix timestamp");
        assert_eq!(label_part, "user");

        assert!(!creds.credential.is_empty());
        assert!(
            base64::engine::general_purpose::STANDARD.decode(&creds.credential).is_ok(),
            "credential must be valid base64"
        );

        assert_eq!(creds.ttl, 3600);

        assert!(creds.uris.iter().any(|u| u.contains("transport=udp")));
        assert!(creds.uris.iter().any(|u| u.contains("transport=tcp")));
    }
}
