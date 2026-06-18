use std::net::IpAddr;

#[derive(Debug)]
pub struct RelayConfig {
    pub public_ip: IpAddr,
    pub min_port: u16,
    pub max_port: u16,
}

pub fn create_relay_config(
    public_ip: &str,
    min_port: u16,
    max_port: u16,
) -> anyhow::Result<RelayConfig> {
    let ip: IpAddr = public_ip
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid public IP address: {public_ip:?}"))?;

    anyhow::ensure!(
        min_port >= 49152,
        "min_port {min_port} is below the IANA ephemeral range floor (49152)"
    );
    anyhow::ensure!(
        min_port < max_port,
        "min_port {min_port} must be less than max_port {max_port}"
    );

    Ok(RelayConfig { public_ip: ip, min_port, max_port })
}

pub fn relay_port_count(config: &RelayConfig) -> u16 {
    config.max_port - config.min_port
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_config() {
        let cfg = create_relay_config("127.0.0.1", 49152, 49200).unwrap();
        assert_eq!(cfg.min_port, 49152);
        assert_eq!(cfg.max_port, 49200);
        assert_eq!(relay_port_count(&cfg), 48);
    }

    #[test]
    fn invalid_ip() {
        let err = create_relay_config("not.an.ip", 49152, 49200).unwrap_err();
        assert!(err.to_string().contains("invalid public IP address"));
    }

    #[test]
    fn min_not_less_than_max() {
        let err = create_relay_config("127.0.0.1", 49200, 49152).unwrap_err();
        assert!(err.to_string().contains("must be less than max_port"));
    }

    #[test]
    fn min_equal_to_max() {
        let err = create_relay_config("127.0.0.1", 49200, 49200).unwrap_err();
        assert!(err.to_string().contains("must be less than max_port"));
    }

    #[test]
    fn min_below_49152() {
        let err = create_relay_config("127.0.0.1", 1024, 49200).unwrap_err();
        assert!(err.to_string().contains("below the IANA ephemeral range floor"));
    }
}
