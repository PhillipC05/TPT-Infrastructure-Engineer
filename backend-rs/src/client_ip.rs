//! The real client address for rate limiting and audit logs.
//!
//! Behind a reverse proxy every request arrives from the proxy, so the TCP peer address is the
//! proxy's. `X-Forwarded-For` carries the client, but any client can send that header, so it is
//! only believed when the peer is listed in `TRUSTED_PROXIES`. The header is then read from the
//! right, skipping trusted proxies, and the first untrusted address is the client. With no
//! `TRUSTED_PROXIES` set (desktop, `cargo run`, the exe) the peer address is used as before.

use std::net::IpAddr;

use actix_web::HttpRequest;

use crate::state::AppState;

/// An IP address or CIDR range, such as `172.28.0.0/24` or `127.0.0.1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    prefix: u8,
}

impl Cidr {
    pub fn parse(text: &str) -> Option<Self> {
        let (addr_part, prefix_part) = match text.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (text, None),
        };
        let addr: IpAddr = addr_part.trim().parse().ok()?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix_part {
            Some(p) => p.trim().parse::<u8>().ok().filter(|p| *p <= max)?,
            None => max,
        };
        Some(Self { addr, prefix })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - self.prefix)
                };
                (u32::from(net) & mask) == (u32::from(ip) & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                let mask = if self.prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - self.prefix)
                };
                (u128::from(net) & mask) == (u128::from(ip) & mask)
            }
            _ => false,
        }
    }
}

/// Parses a comma-separated `TRUSTED_PROXIES` value. Entries that do not parse are skipped
/// with a warning, so a typo cannot widen trust.
pub fn parse_trusted(value: &str) -> Vec<Cidr> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| {
            let parsed = Cidr::parse(s);
            if parsed.is_none() {
                tracing::warn!(entry = s, "ignoring invalid TRUSTED_PROXIES entry");
            }
            parsed
        })
        .collect()
}

/// The client address for this request, or `None` if the peer address is unknown.
pub fn client_ip(req: &HttpRequest) -> Option<IpAddr> {
    let peer = req.peer_addr()?.ip();
    let trusted: &[Cidr] = req
        .app_data::<actix_web::web::Data<AppState>>()
        .map(|state| state.config.trusted_proxies.as_slice())
        .unwrap_or(&[]);
    resolve(peer, trusted, forwarded_for(req).as_deref())
}

fn forwarded_for(req: &HttpRequest) -> Option<String> {
    req.headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

/// Pure decision logic, separated from the request so it can be tested.
pub fn resolve(peer: IpAddr, trusted: &[Cidr], xff: Option<&str>) -> Option<IpAddr> {
    let is_trusted = |ip: IpAddr| trusted.iter().any(|c| c.contains(ip));

    if trusted.is_empty() || !is_trusted(peer) {
        return Some(peer);
    }
    let Some(xff) = xff else {
        return Some(peer);
    };

    // Walk from the right (the entry added by the nearest proxy) towards the left.
    let mut leftmost = None;
    for entry in xff.rsplit(',') {
        let Ok(ip) = entry.trim().parse::<IpAddr>() else {
            // A malformed entry means the chain cannot be trusted: use the proxy's own address.
            return Some(peer);
        };
        if !is_trusted(ip) {
            return Some(ip);
        }
        leftmost = Some(ip);
    }
    // Every address in the chain is a trusted proxy: the furthest one is the best answer.
    leftmost.or(Some(peer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn trusted() -> Vec<Cidr> {
        parse_trusted("172.28.0.0/24, 127.0.0.1")
    }

    #[test]
    fn cidr_matches_range() {
        let c = Cidr::parse("172.28.0.0/24").unwrap();
        assert!(c.contains(ip("172.28.0.7")));
        assert!(!c.contains(ip("172.28.1.7")));
        assert!(!c.contains(ip("::1")));
        assert!(Cidr::parse("0.0.0.0/0").unwrap().contains(ip("8.8.8.8")));
        assert!(Cidr::parse("10.1.2.3").unwrap().contains(ip("10.1.2.3")));
        assert!(!Cidr::parse("10.1.2.3").unwrap().contains(ip("10.1.2.4")));
    }

    #[test]
    fn invalid_entries_are_rejected() {
        assert!(Cidr::parse("172.28.0.0/33").is_none());
        assert!(Cidr::parse("not-an-ip").is_none());
        assert_eq!(parse_trusted("bogus, 172.28.0.0/24").len(), 1);
    }

    #[test]
    fn no_trusted_proxies_ignores_header() {
        let got = resolve(ip("203.0.113.9"), &[], Some("1.2.3.4"));
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn untrusted_peer_cannot_spoof_header() {
        // A direct client sends a forged header; the peer is not a proxy, so it is ignored.
        let got = resolve(ip("203.0.113.9"), &trusted(), Some("1.2.3.4"));
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn trusted_peer_uses_client_from_chain() {
        // Caddy saw client 203.0.113.9 and set the header; nginx (172.28.0.3) appended caddy.
        let got = resolve(
            ip("172.28.0.3"),
            &trusted(),
            Some("203.0.113.9, 172.28.0.2"),
        );
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn spoofed_prefix_is_ignored_when_proxy_appends() {
        // Client sent "1.1.1.1"; Caddy appended the real address, nginx appended Caddy.
        let got = resolve(
            ip("172.28.0.3"),
            &trusted(),
            Some("1.1.1.1, 203.0.113.9, 172.28.0.2"),
        );
        assert_eq!(got, Some(ip("203.0.113.9")));
    }

    #[test]
    fn malformed_header_falls_back_to_peer() {
        let got = resolve(ip("172.28.0.3"), &trusted(), Some("garbage, 172.28.0.2"));
        assert_eq!(got, Some(ip("172.28.0.3")));
    }

    #[test]
    fn all_trusted_chain_returns_furthest_hop() {
        let got = resolve(ip("172.28.0.3"), &trusted(), Some("172.28.0.9, 172.28.0.2"));
        assert_eq!(got, Some(ip("172.28.0.9")));
    }
}
