use ::url::{Host, Url};

/// Whether a request goes to this machine (loopback) rather than the network.
pub fn is_local_target(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(text: &str) -> bool {
        is_local_target(&Url::parse(text).expect("valid URL"))
    }

    #[test]
    fn loopback_addresses_are_local() {
        assert!(local("http://127.0.0.1:8080/ok"));
        assert!(local("http://localhost/x"));
        assert!(local("http://LOCALHOST/x"));
        assert!(local("http://[::1]:9000/"));
    }

    #[test]
    fn other_hosts_are_external() {
        assert!(!local("https://example.com/"));
        assert!(!local("http://10.0.0.5/"));
        assert!(!local("http://localhost.example.com/"));
    }
}
