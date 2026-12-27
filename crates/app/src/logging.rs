//! The log output of the binary: a `tracing` subscriber that writes the
//! workspace's own messages to standard error, one line each.

use std::{
    fmt::{self, Write as _},
    time::SystemTime,
};

use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
    level_filters::LevelFilter,
    span,
    subscriber::Interest,
};

use crate::utc_time;

/// The start of the log target of every crate of this workspace.
const OWN_CRATES: &str = "seriousx";

/// The field that holds an event's message.
const MESSAGE: &str = "message";

/// Which messages are written.
///
/// Only the messages of this workspace's crates: they are written to hold
/// no token, session description or network address. The messages of the
/// libraries have no such rule, so none of them is written.
#[derive(Debug, Clone, Copy)]
struct Filter {
    /// The least severe level written.
    level: Level,
}

impl Filter {
    fn new(verbose: bool) -> Self {
        let level = if verbose { Level::DEBUG } else { Level::WARN };
        Self { level }
    }

    fn enabled(self, target: &str, level: Level) -> bool {
        // `Level` orders TRACE as the greatest: "at most" the chosen level
        // means as severe or more.
        target.starts_with(OWN_CRATES) && level <= self.level
    }
}

/// Writes each event that the filter keeps as one line to `out`.
struct LineWriter<W> {
    filter: Filter,
    out: W,
}

impl<W> LineWriter<W>
where
    W: Fn(&[u8]) + Send + Sync + 'static,
{
    fn new(filter: Filter, out: W) -> Self {
        Self { filter, out }
    }
}

impl<W> Subscriber for LineWriter<W>
where
    W: Fn(&[u8]) + Send + Sync + 'static,
{
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        // Decided once per call site, so that a filtered message costs
        // nothing afterwards.
        if self.enabled(metadata) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        self.filter.enabled(metadata.target(), *metadata.level())
    }

    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::from_level(self.filter.level))
    }

    // The workspace creates no spans; each gets an ID and is ignored.
    fn new_span(&self, _span: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _span: &span::Id, _values: &span::Record<'_>) {}

    fn record_follows_from(&self, _span: &span::Id, _follows: &span::Id) {}

    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        if !self.filter.enabled(metadata.target(), *metadata.level()) {
            return;
        }
        let line = format_line(SystemTime::now(), event);
        (self.out)(line.as_bytes());
    }

    fn enter(&self, _span: &span::Id) {}

    fn exit(&self, _span: &span::Id) {}
}

/// One line for `event`: the time, the level, the target, the message and
/// the fields, ending with a line break.
fn format_line(time: SystemTime, event: &Event<'_>) -> String {
    let metadata = event.metadata();
    let stamp = utc_time::log_stamp_utc(time).unwrap_or_else(|| utc_time::OUT_OF_RANGE.to_owned());
    let mut fields = Fields::default();
    event.record(&mut fields);
    let mut line = format!(
        "{stamp} {:>5} {}: {}",
        metadata.level(),
        metadata.target(),
        fields.message
    );
    line.push_str(&fields.rest);
    line.push('\n');
    line
}

/// An event's message, and its other fields as ` name=value`.
#[derive(Default)]
struct Fields {
    message: String,
    rest: String,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        // Quoted, as `tracing-subscriber` wrote them; the message is not.
        if field.name() == MESSAGE {
            self.message.push_str(value);
        } else {
            let _ = write!(self.rest, " {}={value:?}", field.name());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == MESSAGE {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.rest, " {}={value:?}", field.name());
        }
    }
}

/// Starts the log output, to Android's log.
#[cfg(target_os = "android")]
pub fn init(verbose: bool) {
    use seriousx_android_host as host;

    let writer = LineWriter::new(Filter::new(verbose || host::is_verbose()), host::write_log);
    let _ = tracing::subscriber::set_global_default(writer);
}

/// Starts the log output, to standard error.
#[cfg(not(target_os = "android"))]
pub fn init(verbose: bool) {
    use std::io::{self, Write as _};

    let writer = LineWriter::new(Filter::new(verbose), |line: &[u8]| {
        // One call per line, under the lock, so that two threads' lines do
        // not mix. A log line that cannot be written is dropped.
        let _ = io::stderr().lock().write_all(line);
    });
    // A process has one log output. A second call keeps the first.
    let _ = tracing::subscriber::set_global_default(writer);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn only_warnings_of_the_client_are_written_by_default() {
        let filter = Filter::new(false);

        assert!(filter.enabled("seriousx_transport::webrtc", Level::WARN));
        assert!(filter.enabled("seriousx_transport::webrtc", Level::ERROR));
        assert!(!filter.enabled("seriousx_transport::webrtc", Level::INFO));
        assert!(!filter.enabled("str0m::ice", Level::ERROR));
    }

    #[test]
    fn verbose_adds_the_progress_of_the_client_and_nothing_of_a_library() {
        let filter = Filter::new(true);

        assert!(filter.enabled("seriousx_signalling::sdp", Level::INFO));
        assert!(filter.enabled("seriousx_app::record", Level::DEBUG));
        assert!(!filter.enabled("seriousx_app::record", Level::TRACE));
        assert!(!filter.enabled("str0m::ice", Level::WARN));
        assert!(!filter.enabled("reqwest::connect", Level::DEBUG));
    }

    /// The lines that `run` writes, with the filter of `verbose`.
    fn lines_of(verbose: bool, run: impl FnOnce()) -> String {
        let written = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&written);
        let writer = LineWriter::new(Filter::new(verbose), move |line: &[u8]| {
            sink.lock().unwrap().extend_from_slice(line);
        });
        tracing::subscriber::with_default(writer, run);
        let bytes = written.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn a_line_has_the_time_level_target_message_and_fields() {
        let written = lines_of(true, || {
            tracing::info!(target: "seriousx_app::play", decoder = "gpu-video", frames = 12_u64, "the session ended");
        });

        let (stamp, rest) = written.split_once(' ').unwrap();
        assert_eq!(stamp.len(), "2026-12-11T08:43:05.264619Z".len(), "{stamp}");
        assert!(
            stamp.ends_with('Z') && stamp.as_bytes()[10] == b'T',
            "{stamp}"
        );
        assert_eq!(
            rest,
            " INFO seriousx_app::play: the session ended decoder=\"gpu-video\" frames=12\n"
        );
    }

    #[test]
    fn a_shown_value_is_written_without_quotes() {
        let adapter = "NVIDIA";
        let written = lines_of(false, || {
            tracing::warn!(target: "seriousx_pipeline::graphics", adapter = %adapter, "passed over");
        });

        assert!(
            written.ends_with(" WARN seriousx_pipeline::graphics: passed over adapter=NVIDIA\n"),
            "{written}"
        );
    }

    #[test]
    fn a_filtered_message_writes_nothing() {
        let written = lines_of(false, || {
            tracing::info!(target: "seriousx_app::play", "progress");
            tracing::error!(target: "str0m::ice", "a library's message");
        });

        assert_eq!(written, "");
    }

    #[test]
    fn two_events_give_two_lines() {
        let written = lines_of(true, || {
            tracing::debug!(target: "seriousx_app::play", "one");
            tracing::error!(target: "seriousx_app::play", "two");
        });

        let lines: Vec<_> = written.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(
            lines[0].ends_with("DEBUG seriousx_app::play: one"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].ends_with("ERROR seriousx_app::play: two"),
            "{}",
            lines[1]
        );
    }
}
