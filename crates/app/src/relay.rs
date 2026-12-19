//! The relay to OBS Studio (#206): sends the console's video and sound,
//! as they arrive, as an MPEG transport stream to a UDP port on this
//! computer, for OBS's Media Source. The stream's path only clones each
//! item and hands it to the relay's thread; when that thread falls behind,
//! items are dropped from the relay, never waited for. See
//! `docs/decisions/obs-relay.md`.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
    thread::{self, JoinHandle},
};

use seriousx_core::{EncodedAudioPacket, EncodedVideoFrame};

use crate::{
    h264_units::{ParameterSets, contents},
    transport_stream::{Clock, Gate, PACKET_SIZE, TsMuxer},
};

/// How many items wait for the relay's thread before new ones are
/// dropped: about a second of video and sound.
const QUEUE: usize = 128;
/// Transport stream packets in one datagram: 1316 bytes, the usual size
/// for MPEG-TS over UDP.
const PACKETS_PER_DATAGRAM: usize = 7;
const DATAGRAM_SIZE: usize = PACKETS_PER_DATAGRAM * PACKET_SIZE;
/// A null packet (PID `0x1fff`), which fills the last datagram of a write.
const NULL_PACKET_HEADER: [u8; 4] = [0x47, 0x1f, 0xff, 0x10];

/// One item for the relay's thread, numbered within its kind.
enum Item {
    Video(EncodedVideoFrame, u64),
    Audio(EncodedAudioPacket),
}

/// What the relay's thread did, logged when the relay ends.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Sent {
    frames: u64,
    frames_held_back: u64,
    sound_packets: u64,
}

/// A running relay. Dropping it stops the thread.
pub(crate) struct Relay {
    queue: Option<SyncSender<Item>>,
    thread: Option<JoinHandle<Sent>>,
    next_frame: u64,
    dropped_frames: u64,
    dropped_sound: u64,
}

impl Relay {
    /// Starts sending to `127.0.0.1:<port>`.
    pub(crate) fn start(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        socket.connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
        let (queue, items) = mpsc::sync_channel(QUEUE);
        let thread = thread::Builder::new()
            .name("relay".to_owned())
            .spawn(move || run(&socket, &items))?;
        Ok(Self {
            queue: Some(queue),
            thread: Some(thread),
            next_frame: 0,
            dropped_frames: 0,
            dropped_sound: 0,
        })
    }

    /// Hands a video frame to the relay; never waits.
    pub(crate) fn video(&mut self, frame: &EncodedVideoFrame) {
        let number = self.next_frame;
        self.next_frame += 1;
        if !self.hand_over(Item::Video(frame.clone(), number)) {
            self.dropped_frames += 1;
        }
    }

    /// Hands a sound packet to the relay; never waits.
    pub(crate) fn audio(&mut self, packet: &EncodedAudioPacket) {
        if !self.hand_over(Item::Audio(packet.clone())) {
            self.dropped_sound += 1;
        }
    }

    fn hand_over(&self, item: Item) -> bool {
        match self.queue.as_ref().map(|queue| queue.try_send(item)) {
            Some(Ok(())) => true,
            Some(Err(TrySendError::Full(_) | TrySendError::Disconnected(_))) | None => false,
        }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        // Closing the queue ends the thread's loop.
        self.queue = None;
        let sent = self.thread.take().map(JoinHandle::join);
        match sent {
            Some(Ok(sent)) => tracing::info!(
                frames = sent.frames,
                frames_held_back = sent.frames_held_back,
                sound_packets = sent.sound_packets,
                dropped_frames = self.dropped_frames,
                dropped_sound_packets = self.dropped_sound,
                "the relay to OBS ended"
            ),
            Some(Err(_)) => tracing::warn!("the relay's thread panicked"),
            None => {}
        }
    }
}

/// The relay's thread: muxes each item and sends it, until the queue
/// closes.
fn run(socket: &UdpSocket, items: &Receiver<Item>) -> Sent {
    let mut sent = Sent::default();
    let mut clock = Clock::default();
    let mut gate = Gate::default();
    let mut sets = ParameterSets::default();
    let mut muxer = TsMuxer::default();
    let mut sender = Sender::default();
    let mut out = Vec::new();
    for item in items {
        out.clear();
        match item {
            Item::Video(frame, number) => {
                sets.see(&frame.data);
                let found = contents(&frame.data);
                if !gate.pass(number, frame.contiguous, found.idr) {
                    sent.frames_held_back += 1;
                    continue;
                }
                let pts = clock.video(frame.timestamp, frame.received_at);
                muxer.video(&frame.data, &found, &sets, pts, &mut out);
                sent.frames += 1;
            }
            Item::Audio(packet) => {
                let pts = clock.audio(packet.timestamp, packet.received_at);
                muxer.audio(&packet.data, pts, &mut out);
                sent.sound_packets += 1;
            }
        }
        sender.send(socket, &out);
    }
    sent
}

/// Sends the muxer's output in datagrams of `DATAGRAM_SIZE`.
#[derive(Debug, Default)]
struct Sender {
    /// Whether an unexpected send error has been logged.
    warned: bool,
}

impl Sender {
    fn send(&mut self, socket: &UdpSocket, out: &[u8]) {
        for datagram in datagrams(out) {
            match socket.send(&datagram) {
                Ok(_) => {}
                // No reader, a reader that went away, or a full buffer:
                // the relay is passive, so these are normal.
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::ConnectionRefused
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::WouldBlock
                    ) => {}
                Err(error) => {
                    if !self.warned {
                        tracing::warn!(kind = ?error.kind(), "the relay could not send");
                        self.warned = true;
                    }
                }
            }
        }
    }
}

/// `out` in datagrams of `PACKETS_PER_DATAGRAM` packets; the last is
/// filled with null packets.
fn datagrams(out: &[u8]) -> impl Iterator<Item = Vec<u8>> + '_ {
    out.chunks(DATAGRAM_SIZE).map(|chunk| {
        let mut datagram = chunk.to_vec();
        while datagram.len() < DATAGRAM_SIZE {
            datagram.extend_from_slice(&NULL_PACKET_HEADER);
            datagram.extend(std::iter::repeat_n(
                0xff,
                PACKET_SIZE - NULL_PACKET_HEADER.len(),
            ));
        }
        datagram
    })
}

#[cfg(test)]
mod tests {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };

    use super::*;

    const KEYFRAME: [u8; 13] = [0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x65, 0x88, 0x84];
    const SLICE: [u8; 7] = [0, 0, 0, 1, 0x41, 0x9a, 0x02];

    fn video(data: &[u8], timestamp: u64, at: Instant) -> EncodedVideoFrame {
        EncodedVideoFrame {
            data: Arc::from(data),
            timestamp,
            received_at: at,
            contiguous: true,
        }
    }

    fn audio(timestamp: u64, at: Instant) -> EncodedAudioPacket {
        EncodedAudioPacket {
            data: Arc::from(&[0xfc][..]),
            timestamp,
            received_at: at,
            contiguous: true,
        }
    }

    #[test]
    fn every_datagram_is_seven_whole_packets() {
        let out = vec![0x47; PACKET_SIZE * 9];

        let sizes: Vec<usize> = datagrams(&out).map(|datagram| datagram.len()).collect();

        assert_eq!(sizes, [DATAGRAM_SIZE, DATAGRAM_SIZE]);
        let last = datagrams(&out).last().unwrap();
        assert_eq!(&last[2 * PACKET_SIZE..][..4], &NULL_PACKET_HEADER);
    }

    #[test]
    fn the_stream_arrives_at_the_port() {
        let reader = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        reader
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let port = reader.local_addr().unwrap().port();
        let mut relay = Relay::start(port).unwrap();
        let now = Instant::now();

        relay.video(&video(&KEYFRAME, 0, now));
        relay.audio(&audio(0, now));
        relay.video(&video(&SLICE, 1_500, now));

        let mut pids = Vec::new();
        let mut buffer = [0; 2 * DATAGRAM_SIZE];
        while !(pids.contains(&0x0100) && pids.contains(&0x0101)) {
            let size = reader.recv(&mut buffer).unwrap();
            assert_eq!(size, DATAGRAM_SIZE);
            for packet in buffer[..size].chunks(PACKET_SIZE) {
                assert_eq!(packet[0], 0x47);
                pids.push(u16::from_be_bytes([packet[1], packet[2]]) & 0x1fff);
            }
        }
        assert_eq!(pids[0], 0x0000, "the PAT comes first");
    }

    #[test]
    fn the_relay_runs_and_stops_with_no_reader() {
        let port = {
            let unused = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            unused.local_addr().unwrap().port()
        };
        let mut relay = Relay::start(port).unwrap();
        let now = Instant::now();

        for i in 0..200 {
            relay.video(&video(&KEYFRAME, i * 1_500, now));
            relay.audio(&audio(i * 960, now));
        }

        drop(relay);
    }

    #[test]
    #[ignore = "needs ffprobe on the PATH; run by hand"]
    fn ffprobe_reads_the_relay_from_its_port() {
        let port = {
            let unused = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            unused.local_addr().unwrap().port()
        };
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-of", "csv", "-show_entries"])
            .arg("stream=codec_name,width,height,sample_rate,channels")
            .arg(format!("udp://127.0.0.1:{port}?timeout=3000000"))
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // Time for ffprobe to bind the port.
        thread::sleep(Duration::from_millis(500));
        let frames = crate::transport_stream::fixture::frames();
        let mut relay = Relay::start(port).unwrap();
        // The fixture's frames, again and again, at 60 a second, with a
        // 20 ms sound packet every 20 ms.
        for i in 0..180_u64 {
            let at = Instant::now();
            let data = &frames[(i % 10) as usize];
            relay.video(&video(data, i * 1_500, at));
            if i % 6 == 0 {
                relay.audio(&audio(i / 6 * 960, at));
            }
            thread::sleep(Duration::from_micros(16_667));
        }
        drop(relay);
        let output = probe.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(stdout.contains("stream,h264,64,64"), "{stdout}");
        assert!(stdout.contains("stream,opus,48000,2"), "{stdout}");
    }
}
