//! The log output of the binary.

use std::io;

use tracing::Level;
use tracing_subscriber::{filter::Targets, layer::SubscriberExt, util::SubscriberInitExt};

/// The start of the log target of every crate of this workspace.
const OWN_CRATES: &str = "seriousx";

/// Which messages are written.
///
/// Only the messages of this workspace's crates: they are written to hold
/// no token, session description or network address. The messages of the
/// libraries have no such rule, so none of them is written.
fn targets(verbose: bool) -> Targets {
    let level = if verbose { Level::DEBUG } else { Level::WARN };
    Targets::new().with_target(OWN_CRATES, level)
}

/// Starts the log output, to standard error.
pub fn init(verbose: bool) {
    // A process has one log output. A second call keeps the first.
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(io::stderr))
        .with(targets(verbose))
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_warnings_of_the_client_are_written_by_default() {
        let targets = targets(false);

        assert!(targets.would_enable("seriousx_transport::webrtc", &Level::WARN));
        assert!(!targets.would_enable("seriousx_transport::webrtc", &Level::INFO));
        assert!(!targets.would_enable("str0m::ice", &Level::ERROR));
    }

    #[test]
    fn verbose_adds_the_progress_of_the_client_and_nothing_of_a_library() {
        let targets = targets(true);

        assert!(targets.would_enable("seriousx_signalling::sdp", &Level::INFO));
        assert!(targets.would_enable("seriousx_app::record", &Level::DEBUG));
        assert!(!targets.would_enable("seriousx_app::record", &Level::TRACE));
        assert!(!targets.would_enable("str0m::ice", &Level::WARN));
        assert!(!targets.would_enable("reqwest::connect", &Level::DEBUG));
    }
}
