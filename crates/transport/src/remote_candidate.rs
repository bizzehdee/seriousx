//! The candidates of the console.
//!
//! The extra candidates for a Teredo address are ported from
//! `xbox-xcloud-player` (see `NOTICE`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use seriousx_core::TransportError;
use str0m::Candidate;

/// The port on which a console listens beside the port in its Teredo address.
const CONSOLE_PORT: u16 = 9002;
/// The first 32 bits of every Teredo address (RFC 4380).
const TEREDO_PREFIX: [u16; 2] = [0x2001, 0x0000];

/// Reads one candidate text of the console.
///
/// Returns the candidate, and before it the two IPv4 candidates that a
/// Teredo address stands for.
pub(crate) fn parse(text: &str) -> Result<Vec<Candidate>, TransportError> {
    let text = text.trim();
    let text = text.strip_prefix("a=").unwrap_or(text);
    let candidate = Candidate::from_sdp_string(text)
        .map_err(|error| TransportError::Candidate(error.to_string()))?;

    let mut candidates = Vec::new();
    if let IpAddr::V6(address) = candidate.addr().ip()
        && let Some((ip, port)) = teredo_client(address)
    {
        for (foundation, port) in [(10, CONSOLE_PORT), (11, port)] {
            let text = format!("candidate:{foundation} 1 UDP 1 {ip} {port} typ host");
            candidates.push(
                Candidate::from_sdp_string(&text)
                    .map_err(|error| TransportError::Candidate(error.to_string()))?,
            );
        }
    }
    candidates.push(candidate);
    Ok(candidates)
}

/// The IPv4 address and port inside a Teredo address. Both are stored
/// with every bit inverted.
fn teredo_client(address: Ipv6Addr) -> Option<(Ipv4Addr, u16)> {
    let groups = address.segments();
    if groups[..2] != TEREDO_PREFIX {
        return None;
    }
    let [a, b] = (!groups[6]).to_be_bytes();
    let [c, d] = (!groups[7]).to_be_bytes();
    Some((Ipv4Addr::new(a, b, c, d), !groups[5]))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::*;

    fn addresses(text: &str) -> Vec<SocketAddr> {
        parse(text)
            .expect("the candidate is read")
            .iter()
            .map(Candidate::addr)
            .collect()
    }

    #[test]
    fn a_candidate_is_read_with_or_without_the_attribute_prefix() {
        let expected: SocketAddr = "198.51.100.20:9002".parse().unwrap();

        for text in [
            "candidate:1 1 UDP 100 198.51.100.20 9002 typ host",
            "a=candidate:1 1 UDP 100 198.51.100.20 9002 typ host ",
        ] {
            assert_eq!(addresses(text), [expected], "{text}");
        }
    }

    #[test]
    fn a_teredo_address_adds_its_two_ipv4_candidates_first() {
        // RFC 4380, section 5.2: client 192.0.2.45, port 40000.
        let text = "a=candidate:3 1 UDP 1 2001:0000:4136:e378:8000:63bf:3fff:fdd2 3074 typ host ";

        let found = addresses(text);

        assert_eq!(
            found,
            [
                "192.0.2.45:9002".parse().unwrap(),
                "192.0.2.45:40000".parse().unwrap(),
                "[2001:0:4136:e378:8000:63bf:3fff:fdd2]:3074"
                    .parse::<SocketAddr>()
                    .unwrap(),
            ]
        );
    }

    #[test]
    fn another_ipv6_address_that_starts_with_2001_is_not_teredo() {
        let text = "candidate:4 1 UDP 1 2001:db8::20 9002 typ host";

        assert_eq!(addresses(text).len(), 1);
    }

    #[test]
    fn a_text_that_is_no_candidate_is_an_error() {
        let error = parse("a=end-of-candidates").expect_err("no candidate");

        assert!(matches!(error, TransportError::Candidate(_)), "{error:?}");
    }
}
