use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

pub struct AuthHandler {
    secret: String,
    credentials: HashMap<String, Vec<u8>>,
}

impl turn::auth::AuthHandler for AuthHandler {
    fn auth_handle(
        &self,
        username: &str,
        _realm: &str,
        src_addr: SocketAddr,
    ) -> Result<Vec<u8>, turn::Error> {
        if let Some((timestamp_part, _user_part)) = username.split_once(':') {
            if let Ok(timestamp) = timestamp_part.parse::<u64>() {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);

                if now > timestamp {
                    log::warn!("token expired: username={username} src={src_addr}");
                    return Err(turn::Error::Other(format!("token expired: {username}")));
                }

                let mut mac = HmacSha1::new_from_slice(self.secret.as_bytes())
                    .map_err(|e| turn::Error::Other(format!("invalid hmac key: {e}")))?;
                mac.update(username.as_bytes());
                let key = mac.finalize().into_bytes().to_vec();

                log::debug!("auth OK (hmac token): username={username} src={src_addr}");
                return Ok(key);
            }
        }

        match self.credentials.get(username) {
            Some(key) => {
                log::debug!("auth OK: username={username} src={src_addr}");
                Ok(key.clone())
            }
            None => {
                log::warn!("auth FAIL: unknown username={username} src={src_addr}");
                Err(turn::Error::Other(format!("unknown username: {username}")))
            }
        }
    }
}

/// Derives the HMAC-MD5 key for a credential as mandated by RFC 8489 §9.2.
/// Key = MD5(username ":" realm ":" password)
pub fn generate_auth_key(username: &str, realm: &str, password: &str) -> Vec<u8> {
    let mut h = Md5::new();
    h.update(format!("{username}:{realm}:{password}").as_bytes());
    h.finalize().to_vec()
}

pub fn create_auth_handler(
    secret: String,
    credentials: Vec<(String, String)>,
    realm: &str,
) -> AuthHandler {
    let map = credentials
        .into_iter()
        .map(|(user, pass)| {
            let key = generate_auth_key(&user, realm, &pass);
            (user, key)
        })
        .collect();
    AuthHandler { secret, credentials: map }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_auth_key_matches_turn_crate_reference() {
        let our = generate_auth_key("testuser", "turn.example.com", "testpass");
        let reference = turn::auth::generate_auth_key("testuser", "turn.example.com", "testpass");
        assert_eq!(our, reference, "our MD5 derivation must match the turn crate's RFC 8489 implementation");
    }

    fn dummy_addr() -> SocketAddr {
        "127.0.0.1:0".parse().unwrap()
    }

    #[test]
    fn hmac_token_auth_accepted() {
        use turn::auth::AuthHandler as _;

        let handler = create_auth_handler("testsecret".to_string(), vec![], "turn.example.com");

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let username = format!("{}:user", now + 3600);

        let mut mac = HmacSha1::new_from_slice(b"testsecret").unwrap();
        mac.update(username.as_bytes());
        let expected = mac.finalize().into_bytes().to_vec();

        let result = handler.auth_handle(&username, "turn.example.com", dummy_addr());
        assert_eq!(result.unwrap(), expected);
    }

    #[test]
    fn hmac_token_expired_rejected() {
        use turn::auth::AuthHandler as _;

        let handler = create_auth_handler("testsecret".to_string(), vec![], "turn.example.com");

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let username = format!("{}:user", now - 1);

        let result = handler.auth_handle(&username, "turn.example.com", dummy_addr());
        assert!(result.is_err());
    }
}
