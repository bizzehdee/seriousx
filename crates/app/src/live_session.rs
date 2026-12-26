//! One live session with a console or in the cloud: the console's choice, the session's
//! start and stop, the connection, and the stream of video frames until the
//! caller ends it.

use std::{
    cell::Cell,
    future::Future,
    io::{self, Write},
    pin::Pin,
    time::{Duration, Instant},
};

use seriousx_core::{
    Channel, ConnectionFigures, EncodedAudioPacket, EncodedVideoFrame, Transport, TransportError,
    TransportEvent,
};
use seriousx_signalling::{Keepalive, Queue, Session, SignallingClient, SignallingError};
use seriousx_transport::{Handshake, keyframe_request};

use seriousx_input::{GamepadChange, PadMap, Rumble, WindowInput};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{
    gamepad_link::GamepadLink,
    input_delay::InputDelayMeter,
    session::{self, AskConsole, SessionError},
    title_info::{self, TitleInfo},
};

/// The session's link to the gamepad reader: the gamepad's changes, to
/// send to the console, and the console's rumble, to play. With keyboard and
/// mouse or the virtual pad chosen, it also carries the window's keyboard
/// and mouse changes.
pub struct GamepadChannel {
    pub changes: UnboundedReceiver<GamepadChange>,
    pub rumble: std::sync::mpsc::Sender<Rumble>,
    pub keyboard_mouse: Option<UnboundedReceiver<WindowInput>>,
    /// The virtual pad's mapping, when it is the input device (#202).
    pub virtual_pad: Option<PadMap>,
    /// New mappings for the virtual pad, as a game's profile asks (#214).
    pub pad_maps: Option<UnboundedReceiver<PadMap>>,
    /// With `--measure-input-delay`: given each gamepad state sent (T151).
    pub input_delay: Option<InputDelayMeter>,
}

/// The shortest time between two keyframe requests that a sink asks for.
/// While a decoder waits for a keyframe, every frame asks again.
const MIN_KEYFRAME_REQUEST_GAP: Duration = Duration::from_millis(500);

/// Receives a message of the console, as it arrived.
pub type MessageCapture<'a> = &'a dyn Fn(&[u8]);

/// What a sink wants after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    Nothing,
    /// A new keyframe from the console, as soon as possible.
    Keyframe,
}

/// Takes each video frame of a session as it arrives.
pub trait FrameSink {
    /// Why the sink could not take a frame. It ends the session.
    type Error;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<Wants, Self::Error>;

    /// Waits until the sink has shown a picture that it decoded apart from
    /// [`FrameSink::take`], on a thread of its own (T155), and gives what
    /// it wants then. A sink that decodes in `take` never ends it.
    fn decoded(&mut self) -> impl Future<Output = Result<Wants, Self::Error>> {
        std::future::pending()
    }

    /// Takes an audio packet as it arrives. A sink without sound ignores
    /// it.
    fn take_audio(&mut self, packet: EncodedAudioPacket) -> Result<(), Self::Error> {
        let _ = packet;
        Ok(())
    }

    /// Called about 30 times a second while the session starts and until
    /// the sink says otherwise, so that a window can redraw what it shows
    /// while it waits. Gives whether the sink still waits for its first
    /// picture. A sink that shows nothing gives `false` at once.
    fn waiting(&mut self) -> Result<bool, Self::Error> {
        Ok(false)
    }

    /// Called as each stage of the session start begins. A sink that shows
    /// no progress ignores it.
    fn stage(&mut self, stage: Stage) {
        let _ = stage;
    }

    /// Called when a cloud session starts to wait for a free server, and
    /// when that is over (#235). A sink that shows no progress ignores it.
    fn queue(&mut self, queue: Queue) {
        let _ = queue;
    }

    /// Called with the server ID of the console the session is started
    /// on, once it is chosen (#212). A sink that sends it nothing ignores
    /// it.
    fn console(&mut self, server_id: &str) {
        let _ = server_id;
    }

    /// Called for each message of the console that names the running
    /// title. A sink that shows no title ignores it.
    fn title(&mut self, title: TitleInfo) {
        let _ = title;
    }

    /// Called with the transport's connection figures, at each
    /// [`LiveOptions::figures_interval`] once connected (#216). A sink that
    /// shows no warning ignores them.
    fn connection(&mut self, figures: ConnectionFigures) {
        let _ = figures;
    }
}

/// How often a session hands the transport's connection figures to its
/// sink: as often as the transport takes its statistics (#216).
pub const FIGURES_INTERVAL: Duration = Duration::from_secs(1);

/// A stage of a session start, as the command line prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The session is requested, and the client waits until it is ready.
    Starting,
    /// The session is ready, and the client connects to the console.
    Connecting,
    /// The connection to the console is up.
    Connected,
}

/// Runs `work`, and meanwhile lets `sink` redraw while it waits.
async fn while_waiting<S: FrameSink, O>(
    sink: &mut S,
    work: impl Future<Output = O>,
) -> Result<O, LiveError<S::Error>> {
    tokio::pin!(work);
    let mut redraw = tokio::time::interval(crate::loading::REDRAW);
    let mut waiting = true;
    loop {
        tokio::select! {
            output = &mut work => return Ok(output),
            _ = redraw.tick(), if waiting => {
                waiting = sink.waiting().map_err(LiveError::Frames)?;
            }
        }
    }
}

/// As `while_waiting`, for the wait for a cloud server: `sink` is also given
/// what `told` last holds of the queue.
async fn while_queued<S: FrameSink, O>(
    sink: &mut S,
    work: impl Future<Output = O>,
    told: &Cell<Option<Queue>>,
) -> Result<O, LiveError<S::Error>> {
    tokio::pin!(work);
    let mut redraw = tokio::time::interval(crate::loading::REDRAW);
    let mut waiting = true;
    loop {
        let output = tokio::select! {
            output = &mut work => Some(output),
            _ = redraw.tick() => None,
        };
        if let Some(queue) = told.take() {
            sink.queue(queue);
        }
        if let Some(output) = output {
            return Ok(output);
        }
        if waiting {
            waiting = sink.waiting().map_err(LiveError::Frames)?;
        }
    }
}

/// What the caller chooses for one session.
#[derive(Clone, Copy)]
pub struct LiveOptions<'a> {
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<&'a str>,
    /// Chooses among several consoles when none was named.
    pub ask_console: Option<AskConsole<'a>>,
    /// The title ID of the cloud game to play, in place of a session on a
    /// console. The client must then be one for the cloud (#234).
    pub cloud_title: Option<&'a str>,
    /// How long to wait for the session, for the SDP answer and for the
    /// console's candidates, each.
    pub timeout: Duration,
    /// The time between two keepalive requests.
    pub keepalive_interval: Duration,
    /// The time between two keyframe requests.
    pub keyframe_interval: Duration,
    /// The time between two readings of the transport's connection figures
    /// for the sink (#216).
    pub figures_interval: Duration,
    /// Receives each message that the console sends on the message channel,
    /// as it arrived. A message can name what the console is running, so the
    /// function must keep it private.
    pub console_messages: Option<MessageCapture<'a>>,
    /// The line written once the connection is up.
    pub connected_note: &'a str,
}

/// Why a session failed. `E` is the error of the frame sink.
#[derive(Debug, thiserror::Error)]
pub enum LiveError<E> {
    /// The console could not be chosen, or the session failed.
    #[error(transparent)]
    Session(#[from] SessionError),
    /// The SDP or the candidates could not be exchanged, or a keepalive
    /// request failed.
    #[error("the streaming service did not complete a request for the connection")]
    Signalling(#[source] SignallingError),
    /// The connection to the console failed.
    #[error("the connection to the console failed")]
    Transport(#[from] TransportError),
    /// The console named no candidate that the client can use.
    #[error("the console named no network address that the client can use")]
    NoCandidate,
    /// The sink could not take a frame.
    #[error("a video frame could not be used")]
    Frames(#[source] E),
    /// The progress could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// What arrived in one session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Received {
    pub frames: u64,
    pub bytes: u64,
    /// Frames that followed a gap in the stream.
    pub after_gap: u64,
    /// Audio packets, whether or not the sink plays them.
    pub audio_packets: u64,
    pub first: Option<Instant>,
    pub last: Option<Instant>,
    /// How a session that ended without an error ended.
    pub ending: Ending,
}

/// How a session ended without an error.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The caller ended it: the future `until` ended.
    #[default]
    Stopped,
    /// The streaming service answered a keepalive that the session ended.
    ByService,
    /// The connection to the console was lost or closed.
    ConnectionLost,
}

/// The state of one stream: the handshake and the sink.
struct Stream<'a, S> {
    handshake: Handshake,
    console_messages: Option<MessageCapture<'a>>,
    sink: &'a mut S,
    received: Received,
    connected: bool,
    closed: bool,
    /// When the last keyframe request went out, periodic or asked for.
    last_keyframe_request: Option<Instant>,
    /// Set when a request that a sink asked for went out, so that the
    /// periodic timer starts again.
    asked: bool,
    /// Where the console's rumble goes, when a gamepad is read.
    rumble: Option<std::sync::mpsc::Sender<Rumble>>,
}

impl<S: FrameSink> Stream<'_, S> {
    fn on_event<T: Transport>(
        &mut self,
        transport: &mut T,
        event: TransportEvent,
    ) -> Result<(), LiveError<S::Error>> {
        self.handshake.handle(transport, &event, Instant::now())?;
        match event {
            TransportEvent::Connected => self.connected = true,
            TransportEvent::ChannelMessage {
                channel: Channel::Message,
                data,
            } => {
                if let Some(capture) = self.console_messages {
                    capture(&data);
                }
                if let Some(title) = title_info::parse(&data) {
                    self.sink.title(title);
                }
            }
            TransportEvent::ChannelMessage {
                channel: Channel::Input,
                data,
            } => {
                if let (Some(rumble), Some(sender)) = (Rumble::parse(&data), &self.rumble) {
                    // A reader that has gone plays nothing; the stream goes on.
                    let _ = sender.send(rumble);
                }
            }
            TransportEvent::VideoFrame(frame) => {
                self.received.frames += 1;
                self.received.bytes += frame.data.len() as u64;
                self.received.after_gap += u64::from(!frame.contiguous);
                self.received.first.get_or_insert(frame.received_at);
                self.received.last = Some(frame.received_at);
                let wants = self.sink.take(frame);
                self.on_wants(transport, wants)?;
            }
            TransportEvent::AudioPacket(packet) => {
                self.received.audio_packets += 1;
                self.sink.take_audio(packet).map_err(LiveError::Frames)?;
            }
            TransportEvent::Closed => self.closed = true,
            _ => {}
        }
        Ok(())
    }

    /// Asks for a keyframe when the sink wants one.
    fn on_wants<T: Transport>(
        &mut self,
        transport: &mut T,
        wants: Result<Wants, S::Error>,
    ) -> Result<(), LiveError<S::Error>> {
        if wants.map_err(LiveError::Frames)? == Wants::Keyframe {
            self.ask_for_keyframe(transport)?;
        }
        Ok(())
    }

    /// Sends a keyframe request now, unless the handshake is not complete or
    /// one went out a moment ago.
    fn ask_for_keyframe<T: Transport>(
        &mut self,
        transport: &mut T,
    ) -> Result<(), LiveError<S::Error>> {
        let now = Instant::now();
        let recent = self
            .last_keyframe_request
            .is_some_and(|last| now.duration_since(last) < MIN_KEYFRAME_REQUEST_GAP);
        if !self.handshake.is_complete() || recent {
            return Ok(());
        }
        self.request_keyframe(transport, now)?;
        self.asked = true;
        tracing::debug!("keyframe requested by the frame sink");
        Ok(())
    }

    fn request_keyframe<T: Transport>(
        &mut self,
        transport: &mut T,
        now: Instant,
    ) -> Result<(), LiveError<S::Error>> {
        transport.send(Channel::Control, &keyframe_request())?;
        self.last_keyframe_request = Some(now);
        Ok(())
    }
}

/// Starts a session on a console or in the cloud, connects, and gives each
/// video frame to `sink` until `until` completes or the connection ends.
///
/// The session is stopped whatever happens after its start. `out` receives
/// the progress, and no token, SDP or network address.
///
/// A console is ready within seconds, so `until` counts once it streams. A
/// cloud session can wait long for a server, so there `until` ends the wait
/// too (#235).
pub async fn run_live<T: Transport, S: FrameSink>(
    client: &SignallingClient,
    transport: &mut T,
    options: &LiveOptions<'_>,
    sink: &mut S,
    gamepad: Option<&mut GamepadChannel>,
    until: impl Future<Output = ()>,
    out: &mut impl Write,
) -> Result<Received, LiveError<S::Error>> {
    let session = match options.cloud_title {
        Some(title_id) => {
            writeln!(out, "Starting a cloud session.")?;
            out.flush()?;
            sink.stage(Stage::Starting);
            while_waiting(sink, client.start_cloud_session(title_id)).await?
        }
        None => {
            let list = while_waiting(sink, client.consoles())
                .await?
                .map_err(SessionError::Consoles)?;
            let console =
                session::choose_or_ask(&list.consoles, options.console, options.ask_console)?;
            sink.console(console.server_id());
            writeln!(out, "Starting a session on {}.", console.name())?;
            out.flush()?;
            sink.stage(Stage::Starting);
            while_waiting(sink, client.start_session(console)).await?
        }
    }
    .map_err(SessionError::Start)?;

    let streamed = stream(
        &Call {
            client,
            session: &session,
            options,
        },
        transport,
        sink,
        gamepad,
        until,
        out,
    )
    .await;
    let stopped = client.stop_session(session).await;
    writeln!(
        out,
        "{}",
        match stopped {
            Ok(()) => "The session is stopped.",
            Err(_) => "The session could not be stopped.",
        }
    )?;

    // A stream that failed is the error to report, also when the stop
    // failed as well.
    let received = streamed?;
    stopped.map_err(SessionError::Stop)?;
    Ok(received)
}

/// The session that the loop serves.
#[derive(Clone, Copy)]
struct Call<'a> {
    client: &'a SignallingClient,
    session: &'a Session,
    options: &'a LiveOptions<'a>,
}

async fn stream<T: Transport, S: FrameSink>(
    call: &Call<'_>,
    transport: &mut T,
    sink: &mut S,
    gamepad: Option<&mut GamepadChannel>,
    until: impl Future<Output = ()>,
    out: &mut impl Write,
) -> Result<Received, LiveError<S::Error>> {
    let Call {
        client,
        session,
        options,
    } = *call;
    tokio::pin!(until);
    let ready = match options.cloud_title {
        Some(title_id) => {
            let told = Cell::new(None);
            let wait = client.wait_for_server(
                session,
                title_id,
                options.timeout,
                tokio::time::sleep,
                Instant::now,
                |queue| told.set(Some(queue)),
            );
            tokio::select! {
                ready = while_queued(sink, wait, &told) => ready?,
                () = &mut until => return Ok(Received::default()),
            }
        }
        None => {
            let wait =
                client.wait_until_ready(session, options.timeout, tokio::time::sleep, Instant::now);
            while_waiting(sink, wait).await?
        }
    };
    ready.map_err(SessionError::NotReady)?;
    let peer = match options.cloud_title {
        Some(_) => "server",
        None => "console",
    };
    writeln!(out, "The session is ready. Connecting to the {peer}.")?;
    out.flush()?;
    sink.stage(Stage::Connecting);
    let connecting = while_waiting(sink, negotiate(client, transport, session, options.timeout));
    tokio::select! {
        connected = connecting => connected??,
        () = &mut until, if options.cloud_title.is_some() => return Ok(Received::default()),
    }

    let started = Instant::now();
    let rumble = gamepad.as_ref().map(|channel| channel.rumble.clone());
    // Borrowed field by field, so that both receivers stay in the channel
    // for the next session.
    let (mut changes, mut keyboard_mouse, meter, pad, mut pad_maps) = match gamepad {
        Some(channel) => (
            Some(&mut channel.changes),
            channel.keyboard_mouse.as_mut(),
            channel.input_delay.as_mut(),
            channel.virtual_pad.clone(),
            channel.pad_maps.as_mut(),
        ),
        None => (None, None, None, None, None),
    };
    let mut link = GamepadLink::new(started).measured_by(meter).with_pad(pad);
    let mut stream = Stream {
        handshake: Handshake::new(started),
        console_messages: options.console_messages,
        sink,
        received: Received::default(),
        connected: false,
        closed: false,
        last_keyframe_request: None,
        asked: false,
        rumble,
    };
    let start = tokio::time::Instant::now();
    let mut keepalive = tokio::time::interval_at(
        start + options.keepalive_interval,
        options.keepalive_interval,
    );
    let mut keyframe =
        tokio::time::interval_at(start + options.keyframe_interval, options.keyframe_interval);
    let mut figures =
        tokio::time::interval_at(start + options.figures_interval, options.figures_interval);
    // The keepalive under way, if any.
    let mut asking = None;
    let mut announced = false;
    // The sink redraws while it waits for its first picture.
    let mut redraw = tokio::time::interval(crate::loading::REDRAW);
    let mut waiting = true;

    while !stream.closed {
        let pad_deadline = link.pad_deadline();
        tokio::select! {
            event = transport.next_event() => stream.on_event(transport, event?)?,
            wants = stream.sink.decoded() => stream.on_wants(transport, wants)?,
            () = &mut until => break,
            // The request runs beside everything else, so that a slow answer
            // holds back neither the video, the input nor the end (#225).
            _ = keepalive.tick(), if asking.is_none() => {
                asking = Some(Box::pin(client.send_keepalive(session)));
            }
            outcome = answered(&mut asking) => {
                asking = None;
                if outcome.map_err(LiveError::Signalling)? == Keepalive::Ended {
                    writeln!(out, "The streaming service ended the session.")?;
                    stream.received.ending = Ending::ByService;
                    break;
                }
            }
            Some(change) = next_change(&mut changes) => link.change(change),
            Some(input) = next_keyboard_mouse(&mut keyboard_mouse) => {
                link.window_input(input, Instant::now());
            }
            Some(map) = next_pad_map(&mut pad_maps) => link.set_pad_map(map),
            () = until_deadline(pad_deadline) => link.pad_tick(Instant::now()),
            _ = keyframe.tick(), if stream.handshake.is_complete() => {
                stream.request_keyframe(transport, Instant::now())?;
            }
            _ = figures.tick(), if stream.connected => {
                if let Some(figures) = transport.connection_figures() {
                    stream.sink.connection(figures);
                }
            }
            _ = redraw.tick(), if waiting => {
                waiting = stream.sink.waiting().map_err(LiveError::Frames)?;
            }
        }
        if stream.handshake.is_complete() {
            link.flush(transport)?;
        }
        if std::mem::take(&mut stream.asked) {
            keyframe.reset();
        }
        if stream.handshake.ended_by_console() {
            writeln!(out, "The console ended the session.")?;
            stream.received.ending = Ending::ByService;
            break;
        }
        if stream.connected && !announced {
            writeln!(out, "{}", options.connected_note)?;
            out.flush()?;
            stream.sink.stage(Stage::Connected);
            announced = true;
        }
    }
    if stream.closed {
        writeln!(out, "The connection to the console ended.")?;
        stream.received.ending = Ending::ConnectionLost;
    }
    Ok(stream.received)
}

/// The next change of the gamepad, or never when there is no gamepad or
/// its reader has gone.
async fn next_change(
    changes: &mut Option<&mut UnboundedReceiver<GamepadChange>>,
) -> Option<GamepadChange> {
    match changes {
        Some(changes) => match changes.recv().await {
            Some(change) => Some(change),
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

/// The outcome of the request `asking`, or never when none is under way.
async fn answered<F: Future>(asking: &mut Option<Pin<Box<F>>>) -> F::Output {
    match asking {
        Some(request) => request.as_mut().await,
        None => std::future::pending().await,
    }
}

/// Completes at `deadline`, or never when there is none.
async fn until_deadline(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
        None => std::future::pending().await,
    }
}

/// The next change of the keyboard or the mouse, or never when they are not
/// chosen or the window has gone.
async fn next_keyboard_mouse(
    changes: &mut Option<&mut UnboundedReceiver<WindowInput>>,
) -> Option<WindowInput> {
    match changes {
        Some(changes) => match changes.recv().await {
            Some(input) => Some(input),
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

/// The next mapping of the virtual pad, or never when there is none to
/// come (#214).
async fn next_pad_map(maps: &mut Option<&mut UnboundedReceiver<PadMap>>) -> Option<PadMap> {
    match maps {
        Some(maps) => match maps.recv().await {
            Some(map) => Some(map),
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

/// Exchanges the offer and the candidates with the console.
async fn negotiate<T: Transport, E>(
    client: &SignallingClient,
    transport: &mut T,
    session: &Session,
    timeout: Duration,
) -> Result<(), LiveError<E>> {
    let offer = transport.create_offer()?;
    let answer = client
        .exchange_sdp(session, &offer, timeout, tokio::time::sleep, Instant::now)
        .await
        .map_err(LiveError::Signalling)?;
    transport.accept_answer(&answer)?;

    let candidates = client
        .exchange_ice(
            session,
            &transport.local_candidates(),
            timeout,
            tokio::time::sleep,
            Instant::now,
        )
        .await
        .map_err(LiveError::Signalling)?;
    let mut usable = 0;
    for candidate in &candidates {
        // One candidate that cannot be read must not end the connection:
        // another may work.
        match transport.add_remote_candidate(candidate) {
            Ok(()) => usable += 1,
            Err(_) => tracing::warn!("a candidate of the console was not accepted"),
        }
    }
    if usable == 0 {
        return Err(LiveError::NoCandidate);
    }
    Ok(())
}
