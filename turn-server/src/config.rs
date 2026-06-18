pub struct ServerSettings {
    pub realm: String,
    pub public_ip: String,
    pub port: u16,
    pub min_port: u16,
    pub max_port: u16,
    pub credentials: Vec<(String, String)>,
}

impl ServerSettings {
    pub fn from_env() -> anyhow::Result<Self> {
        let realm = std::env::var("TURN_REALM")
            .unwrap_or_else(|_| "turn.example.com".to_owned());

        let public_ip = std::env::var("TURN_PUBLIC_IP")
            .unwrap_or_else(|_| "127.0.0.1".to_owned());

        let port = std::env::var("TURN_PORT")
            .unwrap_or_else(|_| "3478".to_owned())
            .parse::<u16>()
            .map_err(|_| anyhow::anyhow!("TURN_PORT must be a valid port number (0-65535)"))?;

        let min_port = std::env::var("TURN_MIN_PORT")
            .unwrap_or_else(|_| "49152".to_owned())
            .parse::<u16>()
            .map_err(|_| anyhow::anyhow!("TURN_MIN_PORT must be a valid port number (0-65535)"))?;

        let max_port = std::env::var("TURN_MAX_PORT")
            .unwrap_or_else(|_| "49200".to_owned())
            .parse::<u16>()
            .map_err(|_| anyhow::anyhow!("TURN_MAX_PORT must be a valid port number (0-65535)"))?;

        let users_raw = std::env::var("TURN_USERS")
            .unwrap_or_else(|_| "testuser:testpass".to_owned());
        let credentials = parse_users(&users_raw)?;

        Ok(ServerSettings { realm, public_ip, port, min_port, max_port, credentials })
    }
}

fn parse_users(s: &str) -> anyhow::Result<Vec<(String, String)>> {
    s.split(',')
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| {
            let mut parts = entry.splitn(2, ':');
            let user = parts.next().unwrap_or("").trim().to_owned();
            let pass = parts
                .next()
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "TURN_USERS entry {entry:?} is missing ':' — expected format: username:password"
                    )
                })?
                .trim()
                .to_owned();
            anyhow::ensure!(!user.is_empty(), "TURN_USERS entry {entry:?} has an empty username");
            anyhow::ensure!(!pass.is_empty(), "TURN_USERS entry {entry:?} has an empty password");
            Ok((user, pass))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_user() {
        let creds = parse_users("alice:secret").unwrap();
        assert_eq!(creds, vec![("alice".to_owned(), "secret".to_owned())]);
    }

    #[test]
    fn parse_multiple_users() {
        let creds = parse_users("alice:secret,bob:password").unwrap();
        assert_eq!(creds.len(), 2);
        assert_eq!(creds[0], ("alice".to_owned(), "secret".to_owned()));
        assert_eq!(creds[1], ("bob".to_owned(), "password".to_owned()));
    }

    #[test]
    fn missing_colon() {
        let err = parse_users("alicenocolon").unwrap_err();
        assert!(err.to_string().contains("missing ':'"));
    }

    #[test]
    fn empty_username() {
        let err = parse_users(":password").unwrap_err();
        assert!(err.to_string().contains("empty username"));
    }

    #[test]
    fn empty_password() {
        let err = parse_users("alice:").unwrap_err();
        assert!(err.to_string().contains("empty password"));
    }

    #[test]
    fn ignores_blank_entries() {
        let creds = parse_users("alice:secret,,bob:password,").unwrap();
        assert_eq!(creds.len(), 2);
    }
}
