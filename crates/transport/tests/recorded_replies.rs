//! The answer and the candidates of a real console, given to the transport.
//!
//! The fixtures are those of the `signalling` tests: the bodies that the
//! streaming service sent on 2026-12-10, with every network address and
//! every value of that one session replaced with made-up ones.

use std::net::{IpAddr, Ipv4Addr};

use serde_json::Value;
use seriousx_core::{IceCandidate, Transport};
use seriousx_transport::{ReceiveBuffer, WebRtcTransport};

const SDP_REPLY: &str = include_str!("../../signalling/tests/fixtures/sdp-answer.json");
const ICE_REPLY: &str = include_str!("../../signalling/tests/fixtures/ice-candidates.json");

/// The JSON value inside the `exchangeResponse` text of `reply`.
fn exchange_response(reply: &str) -> Value {
    let outer: Value = serde_json::from_str(reply).unwrap();
    serde_json::from_str(outer["exchangeResponse"].as_str().unwrap()).unwrap()
}

/// The mids of `sdp`, in the order of its sections.
fn mids(sdp: &str) -> Vec<&str> {
    sdp.lines()
        .filter_map(|line| line.strip_prefix("a=mid:"))
        .collect()
}

/// The recorded answer, with the mids of `offer` in place of the mids of
/// the offer that the console answered. `str0m` chooses new mids for each
/// offer.
fn answer_to(offer: &str) -> String {
    let recorded = exchange_response(SDP_REPLY);
    let recorded = recorded["sdp"].as_str().unwrap();
    let (old, new) = (mids(recorded), mids(offer));
    assert_eq!(old.len(), 3);
    assert_eq!(new.len(), 3);

    let mut answer = recorded.replace(
        &format!("a=group:BUNDLE {}\r\n", old.join(" ")),
        &format!("a=group:BUNDLE {}\r\n", new.join(" ")),
    );
    for (old, new) in old.iter().zip(&new) {
        answer = answer.replace(&format!("a=mid:{old}\r\n"), &format!("a=mid:{new}\r\n"));
    }
    assert_eq!(mids(&answer), new);
    answer
}

#[tokio::test]
async fn the_transport_accepts_the_recorded_answer_and_candidates_of_a_console() {
    let mut transport = WebRtcTransport::with_local_address(
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        ReceiveBuffer::default(),
    )
    .await
    .unwrap();
    let offer = transport.create_offer().unwrap();

    transport.accept_answer(&answer_to(&offer)).unwrap();

    let candidates = exchange_response(ICE_REPLY);
    let candidates: Vec<&Value> = candidates
        .as_array()
        .unwrap()
        .iter()
        .filter(|candidate| candidate["candidate"] != "a=end-of-candidates")
        .collect();
    assert_eq!(candidates.len(), 5);
    for candidate in candidates {
        let text = candidate["candidate"].as_str().unwrap();
        transport
            .add_remote_candidate(&IceCandidate {
                candidate: text.to_owned(),
                sdp_mid: candidate["sdpMid"].as_str().map(str::to_owned),
                sdp_m_line_index: Some(0),
                username_fragment: None,
            })
            .unwrap_or_else(|error| panic!("{text}: {error}"));
    }
}
