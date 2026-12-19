//! An MPEG transport stream (ISO/IEC 13818-1) of the console's H.264
//! video and Opus sound, as FFmpeg's `mpegts` muxer lays them out, for
//! OBS Studio's Media Source (#206). See `research/extracts/obs-relay.md`.

use crate::h264_units::{Contents, ParameterSets, START_CODE, nal_type, nal_units};

/// The size of a transport stream packet.
pub(crate) const PACKET_SIZE: usize = 188;
/// The PTS and PCR base count at 90 kHz in 33 bits.
const PTS_MODULO: u64 = 1 << 33;
/// The tables are written again at least this often, in 90 kHz units:
/// 100 ms, as FFmpeg does.
const TABLE_PERIOD: u64 = 9_000;

const SYNC_BYTE: u8 = 0x47;
const PID_PAT: u16 = 0x0000;
/// FFmpeg's default PIDs: the PMT at `0x1000`, the streams from `0x0100`.
const PID_PMT: u16 = 0x1000;
const PID_VIDEO: u16 = 0x0100;
const PID_AUDIO: u16 = 0x0101;
const PROGRAM: u16 = 1;

const STREAM_TYPE_H264: u8 = 0x1b;
/// Opus is private data, named by its registration descriptor.
const STREAM_TYPE_PRIVATE: u8 = 0x06;
const STREAM_ID_VIDEO: u8 = 0xe0;
const STREAM_ID_PRIVATE_1: u8 = 0xbd;

/// The Opus descriptors of the PMT: the registration descriptor `Opus`,
/// then the DVB extension descriptor with the provisional Opus tag `0x80`
/// and the channel configuration, 2 for stereo.
const OPUS_DESCRIPTORS: [u8; 10] = [0x05, 0x04, b'O', b'p', b'u', b's', 0x7f, 0x02, 0x80, 0x02];

/// An access unit delimiter for any kind of picture.
const NAL_AUD: u8 = 9;
const AUD: [u8; 6] = [0, 0, 0, 1, 0x09, 0xf0];

/// The fixed start of each Opus packet's control header.
const OPUS_CONTROL_PREFIX: [u8; 2] = [0x7f, 0xe0];

/// Writes the transport stream, one call per frame or sound packet.
#[derive(Debug, Default)]
pub(crate) struct TsMuxer {
    pat_counter: u8,
    pmt_counter: u8,
    video_counter: u8,
    audio_counter: u8,
    /// The PTS at which the tables were last written.
    tables_at: Option<u64>,
}

impl TsMuxer {
    /// Appends the packets of the Annex B `frame`, whose NAL units are
    /// `found`, shown at `pts` (90 kHz). A keyframe that lacks the
    /// parameter sets gets the last ones in `sets`.
    pub(crate) fn video(
        &mut self,
        frame: &[u8],
        found: &Contents,
        sets: &ParameterSets,
        pts: u64,
        out: &mut Vec<u8>,
    ) {
        self.tables_if_due(pts, found.idr, out);
        let mut pes = pes_header(STREAM_ID_VIDEO, true, pts, None);
        access_unit(frame, found, sets, &mut pes);
        let pcr = Pcr {
            base: pts,
            random_access: found.idr,
        };
        packetise(PID_VIDEO, &mut self.video_counter, &pes, Some(pcr), out);
    }

    /// Appends the packets of one Opus `packet`, played at `pts` (90 kHz).
    pub(crate) fn audio(&mut self, packet: &[u8], pts: u64, out: &mut Vec<u8>) {
        self.tables_if_due(pts, false, out);
        let payload = opus_control_header(packet.len())
            .into_iter()
            .chain(packet.iter().copied());
        let payload: Vec<u8> = payload.collect();
        let mut pes = pes_header(STREAM_ID_PRIVATE_1, false, pts, Some(payload.len()));
        pes.extend_from_slice(&payload);
        packetise(PID_AUDIO, &mut self.audio_counter, &pes, None, out);
    }

    /// Writes the PAT and the PMT before the first packet, before a
    /// keyframe, and when `TABLE_PERIOD` has passed.
    fn tables_if_due(&mut self, pts: u64, keyframe: bool, out: &mut Vec<u8>) {
        let due = match self.tables_at {
            None => true,
            Some(at) => keyframe || pts.saturating_sub(at) >= TABLE_PERIOD,
        };
        if due {
            table_packet(PID_PAT, &mut self.pat_counter, &pat(), out);
            table_packet(PID_PMT, &mut self.pmt_counter, &pmt(), out);
            self.tables_at = Some(pts);
        }
    }
}

/// The frame as one access unit: an AUD first, unless it has one, then the
/// parameter sets a keyframe lacks, then the frame.
fn access_unit(frame: &[u8], found: &Contents, sets: &ParameterSets, pes: &mut Vec<u8>) {
    let missing: Vec<&[u8]> = if found.idr {
        [(found.sps, &sets.sps), (found.pps, &sets.pps)]
            .into_iter()
            .filter(|(held, _)| !held)
            .filter_map(|(_, set)| set.as_deref())
            .collect()
    } else {
        Vec::new()
    };
    let rest = match nal_units(frame).next() {
        // An AUD must open the access unit, so the sets go after it.
        Some(first) if nal_type(first) == NAL_AUD => {
            let end = first.as_ptr() as usize - frame.as_ptr() as usize + first.len();
            pes.extend_from_slice(&frame[..end]);
            &frame[end..]
        }
        _ => {
            pes.extend_from_slice(&AUD);
            frame
        }
    };
    for set in missing {
        pes.extend_from_slice(&START_CODE);
        pes.extend_from_slice(set);
    }
    pes.extend_from_slice(rest);
}

/// The control header that precedes each Opus packet in the stream: the
/// prefix, then the size in runs of 255.
fn opus_control_header(size: usize) -> Vec<u8> {
    let mut header = OPUS_CONTROL_PREFIX.to_vec();
    header.extend(std::iter::repeat_n(0xff, size / 255));
    header.push((size % 255) as u8);
    header
}

/// A PES header with a PTS. `payload` is the length of what follows, or
/// none for a video PES of unbounded length.
fn pes_header(stream_id: u8, aligned: bool, pts: u64, payload: Option<usize>) -> Vec<u8> {
    const OPTIONAL_HEADER: usize = 3 + 5;
    let length = payload
        .map(|size| size + OPTIONAL_HEADER)
        .filter(|&length| length <= usize::from(u16::MAX))
        .map_or(0, |length| length as u16);
    let mut header = vec![0x00, 0x00, 0x01, stream_id];
    header.extend_from_slice(&length.to_be_bytes());
    // '10', not scrambled, no priority, the alignment, no copyright.
    header.push(if aligned { 0x84 } else { 0x80 });
    // A PTS and nothing else; five bytes of it.
    header.extend_from_slice(&[0x80, 0x05]);
    header.extend_from_slice(&pts_bytes(pts));
    header
}

/// The five bytes of a PTS, with the `0010` prefix and marker bits.
fn pts_bytes(pts: u64) -> [u8; 5] {
    let pts = pts % PTS_MODULO;
    [
        0x20 | ((pts >> 29) as u8 & 0x0e) | 1,
        (pts >> 22) as u8,
        ((pts >> 14) as u8 & 0xfe) | 1,
        (pts >> 7) as u8,
        ((pts << 1) as u8 & 0xfe) | 1,
    ]
}

/// A program clock reference for a packet's adaptation field.
#[derive(Debug, Clone, Copy)]
struct Pcr {
    /// In 90 kHz units; the extension is 0.
    base: u64,
    random_access: bool,
}

impl Pcr {
    /// The adaptation field's flags byte and the six bytes of the PCR.
    fn field(self) -> [u8; 7] {
        let base = self.base % PTS_MODULO;
        let flags = 0x10 | if self.random_access { 0x40 } else { 0x00 };
        [
            flags,
            (base >> 25) as u8,
            (base >> 17) as u8,
            (base >> 9) as u8,
            (base >> 1) as u8,
            // The last bit of the base, six reserved bits, extension 0.
            ((base as u8 & 1) << 7) | 0x7e,
            0x00,
        ]
    }
}

/// Splits `pes` into packets of `pid`. The first carries `pcr`, and the
/// last is padded through its adaptation field.
fn packetise(pid: u16, counter: &mut u8, pes: &[u8], pcr: Option<Pcr>, out: &mut Vec<u8>) {
    let mut rest = pes;
    let mut first = true;
    while first || !rest.is_empty() {
        let mut adaptation: Vec<u8> = match pcr.filter(|_| first) {
            Some(pcr) => pcr.field().to_vec(),
            None => Vec::new(),
        };
        let header_room = |adaptation: &Vec<u8>| {
            if adaptation.is_empty() {
                PACKET_SIZE - 4
            } else {
                PACKET_SIZE - 4 - 1 - adaptation.len()
            }
        };
        let room = header_room(&adaptation);
        let has_field = !adaptation.is_empty() || rest.len() < room;
        if rest.len() < room {
            let short = room - rest.len();
            if adaptation.is_empty() {
                // One byte: the field's length, 0. More: a flags byte too.
                if short > 1 {
                    adaptation.push(0x00);
                    adaptation.extend(std::iter::repeat_n(0xff, short - 2));
                }
            } else {
                adaptation.extend(std::iter::repeat_n(0xff, short));
            }
        }
        let start = out.len();
        out.push(SYNC_BYTE);
        out.push((if first { 0x40 } else { 0x00 }) | (pid >> 8) as u8 & 0x1f);
        out.push(pid as u8);
        let control = if has_field { 0x30 } else { 0x10 };
        out.push(control | *counter);
        *counter = (*counter + 1) & 0x0f;
        if has_field {
            out.push(adaptation.len() as u8);
            out.extend_from_slice(&adaptation);
        }
        let take = PACKET_SIZE - (out.len() - start);
        out.extend_from_slice(&rest[..take]);
        rest = &rest[take..];
        first = false;
    }
}

/// One packet holding the table `section`, padded with `0xff`.
fn table_packet(pid: u16, counter: &mut u8, section: &[u8], out: &mut Vec<u8>) {
    let start = out.len();
    out.extend_from_slice(&[SYNC_BYTE, 0x40 | (pid >> 8) as u8 & 0x1f, pid as u8]);
    out.push(0x10 | *counter);
    *counter = (*counter + 1) & 0x0f;
    // The pointer field: the section starts at once.
    out.push(0x00);
    out.extend_from_slice(section);
    out.resize(start + PACKET_SIZE, 0xff);
}

/// The program association table: program 1 at `PID_PMT`.
fn pat() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&PROGRAM.to_be_bytes());
    body.extend_from_slice(&pid_field(PID_PMT));
    section(0x00, 1, &body)
}

/// The program map table: the PCR on the video, H.264 and Opus.
fn pmt() -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&pid_field(PID_VIDEO));
    // No program descriptors.
    body.extend_from_slice(&[0xf0, 0x00]);
    stream_entry(STREAM_TYPE_H264, PID_VIDEO, &[], &mut body);
    stream_entry(STREAM_TYPE_PRIVATE, PID_AUDIO, &OPUS_DESCRIPTORS, &mut body);
    section(0x02, PROGRAM, &body)
}

fn stream_entry(stream_type: u8, pid: u16, descriptors: &[u8], body: &mut Vec<u8>) {
    body.push(stream_type);
    body.extend_from_slice(&pid_field(pid));
    let length = descriptors.len() as u16;
    body.extend_from_slice(&(0xf000 | length).to_be_bytes());
    body.extend_from_slice(descriptors);
}

/// A PID with the three reserved bits set.
fn pid_field(pid: u16) -> [u8; 2] {
    (0xe000 | pid).to_be_bytes()
}

/// A long-form table section: `table_id`, the id after its length
/// (`transport_stream_id` or `program_number`), version 0, current, one
/// section, then `body` and the CRC.
fn section(table_id: u8, id: u16, body: &[u8]) -> Vec<u8> {
    const AFTER_LENGTH: usize = 5;
    const CRC: usize = 4;
    let length = (AFTER_LENGTH + body.len() + CRC) as u16;
    let mut section = vec![table_id];
    // Section syntax, '0', reserved, then the length.
    section.extend_from_slice(&(0xb000 | length).to_be_bytes());
    section.extend_from_slice(&id.to_be_bytes());
    // Reserved, version 0, current; section 0 of 0.
    section.extend_from_slice(&[0xc1, 0x00, 0x00]);
    section.extend_from_slice(body);
    let crc = crc32_mpeg2(&section);
    section.extend_from_slice(&crc.to_be_bytes());
    section
}

/// The CRC-32 of MPEG-2 tables: polynomial `0x04c11db7`, initial value
/// `0xffffffff`, not reflected, no final XOR.
fn crc32_mpeg2(data: &[u8]) -> u32 {
    data.iter().fold(0xffff_ffff, |crc, &byte| {
        (0..8).fold(crc ^ (u32::from(byte) << 24), |crc, _| {
            if crc & 0x8000_0000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x04c1_1db7
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::h264_units::contents;

    const SPS: [u8; 3] = [0x67, 0x42, 0x00];
    const PPS: [u8; 2] = [0x68, 0xce];
    const IDR: [u8; 3] = [0x65, 0x88, 0x84];
    const SLICE: [u8; 3] = [0x41, 0x9a, 0x02];

    fn frame(units: &[&[u8]]) -> Vec<u8> {
        units
            .iter()
            .flat_map(|unit| START_CODE.iter().chain(unit.iter()).copied())
            .collect()
    }

    fn sets() -> ParameterSets {
        let mut sets = ParameterSets::default();
        sets.see(&frame(&[&SPS, &PPS]));
        sets
    }

    fn packets(out: &[u8]) -> Vec<&[u8]> {
        out.chunks(PACKET_SIZE).collect()
    }

    fn pid(packet: &[u8]) -> u16 {
        u16::from_be_bytes([packet[1], packet[2]]) & 0x1fff
    }

    fn mux_video(muxer: &mut TsMuxer, data: &[u8], pts: u64) -> Vec<u8> {
        let mut out = Vec::new();
        muxer.video(data, &contents(data), &sets(), pts, &mut out);
        out
    }

    /// The payload of each packet of `pid`, joined.
    fn payload_of(out: &[u8], wanted: u16) -> Vec<u8> {
        packets(out)
            .into_iter()
            .filter(|packet| pid(packet) == wanted)
            .flat_map(|packet| {
                let start = if packet[3] & 0x20 != 0 {
                    5 + usize::from(packet[4])
                } else {
                    4
                };
                packet[start..].to_vec()
            })
            .collect()
    }

    #[test]
    fn the_crc_is_mpeg_twos() {
        assert_eq!(crc32_mpeg2(b"123456789"), 0x0376_e6e7);
    }

    #[test]
    fn a_table_section_checks_against_its_crc() {
        // The CRC over a section with its CRC is 0.
        assert_eq!(crc32_mpeg2(&pat()), 0);
        assert_eq!(crc32_mpeg2(&pmt()), 0);
    }

    #[test]
    fn every_packet_is_whole_and_starts_with_the_sync_byte() {
        let mut muxer = TsMuxer::default();
        let big_slice: Vec<u8> = [0x41].into_iter().chain([0x5a; 1_000]).collect();
        let mut out = mux_video(&mut muxer, &frame(&[&SPS, &PPS, &IDR]), 0);
        out.extend(mux_video(&mut muxer, &frame(&[&big_slice]), 1_500));
        muxer.audio(&[0xfc; 300], 1_600, &mut out);

        assert_eq!(out.len() % PACKET_SIZE, 0);
        assert!(packets(&out).iter().all(|packet| packet[0] == SYNC_BYTE));
    }

    #[test]
    fn each_pid_counts_its_packets_modulo_sixteen() {
        let mut muxer = TsMuxer::default();
        let mut out = Vec::new();
        for i in 0..40 {
            out.extend(mux_video(&mut muxer, &frame(&[&SLICE]), i * 1_500));
            muxer.audio(&[0xfc], i * 1_500, &mut out);
        }

        for wanted in [PID_VIDEO, PID_AUDIO, PID_PAT, PID_PMT] {
            let counters: Vec<u8> = packets(&out)
                .into_iter()
                .filter(|packet| pid(packet) == wanted)
                .map(|packet| packet[3] & 0x0f)
                .collect();
            assert!(counters.len() > 1, "{wanted:#x}");
            for (i, counter) in counters.iter().enumerate() {
                assert_eq!(usize::from(*counter), i % 16, "{wanted:#x}");
            }
        }
    }

    #[test]
    fn the_pts_is_coded_as_the_standard_says() {
        assert_eq!(pts_bytes(0), [0x21, 0x00, 0x01, 0x00, 0x01]);
        assert_eq!(pts_bytes(1 << 32), [0x29, 0x00, 0x01, 0x00, 0x01]);
        assert_eq!(pts_bytes(PTS_MODULO - 1), [0x2f, 0xff, 0xff, 0xff, 0xff]);
        // Past 33 bits it wraps.
        assert_eq!(pts_bytes(PTS_MODULO), pts_bytes(0));
    }

    #[test]
    fn the_opus_size_is_written_in_runs_of_255() {
        assert_eq!(opus_control_header(0), [0x7f, 0xe0, 0]);
        assert_eq!(opus_control_header(254), [0x7f, 0xe0, 254]);
        assert_eq!(opus_control_header(255), [0x7f, 0xe0, 0xff, 0]);
        assert_eq!(opus_control_header(600), [0x7f, 0xe0, 0xff, 0xff, 90]);
    }

    #[test]
    fn an_opus_packet_follows_its_header_in_one_pes() {
        let mut muxer = TsMuxer::default();
        let mut out = Vec::new();
        muxer.audio(&[0xfc, 0x01, 0x02], 3_000, &mut out);

        let pes = payload_of(&out, PID_AUDIO);
        assert_eq!(&pes[..4], &[0x00, 0x00, 0x01, STREAM_ID_PRIVATE_1]);
        let length = usize::from(u16::from_be_bytes([pes[4], pes[5]]));
        assert_eq!(length, 3 + 5 + 3 + 3);
        assert_eq!(&pes[9..14], &pts_bytes(3_000));
        assert_eq!(&pes[14..20], &[0x7f, 0xe0, 3, 0xfc, 0x01, 0x02]);
    }

    #[test]
    fn the_tables_come_before_a_keyframe_and_again_after_a_hundred_milliseconds() {
        let mut muxer = TsMuxer::default();
        let pids = |out: &[u8]| -> Vec<u16> { packets(out).into_iter().map(pid).collect() };

        let first = mux_video(&mut muxer, &frame(&[&SLICE]), 0);
        let soon = mux_video(&mut muxer, &frame(&[&SLICE]), TABLE_PERIOD - 1);
        let keyframe = mux_video(&mut muxer, &frame(&[&IDR]), TABLE_PERIOD);
        let later = mux_video(&mut muxer, &frame(&[&SLICE]), 2 * TABLE_PERIOD);

        assert_eq!(&pids(&first)[..2], &[PID_PAT, PID_PMT]);
        assert!(!pids(&soon).contains(&PID_PAT));
        assert_eq!(&pids(&keyframe)[..2], &[PID_PAT, PID_PMT]);
        assert_eq!(&pids(&later)[..2], &[PID_PAT, PID_PMT]);
    }

    #[test]
    fn the_pmt_names_h264_and_opus_with_its_descriptors() {
        let section = pmt();

        let h264 = [STREAM_TYPE_H264, 0xe1, 0x00, 0xf0, 0x00];
        let opus_entry: Vec<u8> = [STREAM_TYPE_PRIVATE, 0xe1, 0x01, 0xf0, 0x0a]
            .into_iter()
            .chain(OPUS_DESCRIPTORS)
            .collect();
        assert!(section.windows(5).any(|window| window == h264));
        assert!(
            section
                .windows(opus_entry.len())
                .any(|window| window == opus_entry)
        );
    }

    #[test]
    fn an_aud_is_added_to_a_frame_without_one_and_not_to_one_with_one() {
        let mut pes = Vec::new();
        let plain = frame(&[&SLICE]);
        access_unit(&plain, &contents(&plain), &sets(), &mut pes);
        assert_eq!(pes, [&AUD[..], &plain].concat());

        let mut pes = Vec::new();
        let with_aud = frame(&[&[0x09, 0xf0], &SLICE]);
        access_unit(&with_aud, &contents(&with_aud), &sets(), &mut pes);
        assert_eq!(pes, with_aud);
    }

    #[test]
    fn a_keyframe_without_parameter_sets_gets_them_after_the_aud() {
        let mut pes = Vec::new();
        let keyframe = frame(&[&[0x09, 0xf0], &IDR]);
        access_unit(&keyframe, &contents(&keyframe), &sets(), &mut pes);
        assert_eq!(pes, frame(&[&[0x09, 0xf0], &SPS, &PPS, &IDR]));
    }

    #[test]
    fn a_video_pes_starts_with_a_pcr_equal_to_its_pts() {
        let mut muxer = TsMuxer::default();
        let out = mux_video(&mut muxer, &frame(&[&SPS, &PPS, &IDR]), 123_456);

        let video: Vec<&[u8]> = packets(&out)
            .into_iter()
            .filter(|packet| pid(packet) == PID_VIDEO)
            .collect();
        let first = video[0];
        assert_eq!(first[1] & 0x40, 0x40, "payload unit start");
        assert_eq!(first[3] & 0x30, 0x30, "adaptation field and payload");
        assert_eq!(first[5] & 0x50, 0x50, "PCR and random access");
        let pcr = &first[6..12];
        let base = (u64::from(pcr[0]) << 25)
            | (u64::from(pcr[1]) << 17)
            | (u64::from(pcr[2]) << 9)
            | (u64::from(pcr[3]) << 1)
            | (u64::from(pcr[4]) >> 7);
        assert_eq!(base, 123_456);
    }

    #[test]
    fn a_pes_of_any_size_fills_whole_packets_and_keeps_its_bytes() {
        for size in [1, 170, 171, 172, 183, 184, 185, 400, 5_000] {
            let mut muxer = TsMuxer::default();
            let mut out = Vec::new();
            let packet = vec![0xab; size];
            muxer.audio(&packet, 0, &mut out);

            assert_eq!(out.len() % PACKET_SIZE, 0, "{size}");
            let pes = payload_of(&out, PID_AUDIO);
            let header = opus_control_header(size).len();
            assert_eq!(pes.len(), 14 + header + size, "{size}");
            assert!(pes.ends_with(&packet), "{size}");
        }
    }

    #[test]
    #[ignore = "needs ffprobe on the PATH; run by hand"]
    fn ffprobe_reads_the_stream() {
        let mut muxer = TsMuxer::default();
        let mut sets = ParameterSets::default();
        let mut out = Vec::new();
        let frames = crate::relay::fixture::frames();
        assert_eq!(frames.len(), 10);
        for (i, data) in frames.iter().enumerate() {
            let i = i as u64;
            sets.see(data);
            muxer.video(data, &contents(data), &sets, 90_000 + i * 1_500, &mut out);
            // A one-byte Opus packet: TOC 0xfc, one 20 ms frame of 0 bytes.
            muxer.audio(&[0xfc], 90_000 + i * 1_800, &mut out);
        }
        let path = std::env::temp_dir().join(format!("seriousx-relay-{}.ts", std::process::id()));
        std::fs::write(&path, &out).unwrap();

        let probe = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-of",
                "json",
                "-show_streams",
                "-show_packets",
            ])
            .arg(&path)
            .output();
        let _ = std::fs::remove_file(&path);
        let probe = probe.unwrap();
        assert!(
            probe.status.success(),
            "{}",
            String::from_utf8_lossy(&probe.stderr)
        );
        assert!(
            probe.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&probe.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();

        let streams = report["streams"].as_array().unwrap();
        let video = streams.iter().find(|s| s["codec_type"] == "video").unwrap();
        assert_eq!(video["codec_name"], "h264");
        assert_eq!(video["width"], 64);
        assert_eq!(video["height"], 64);
        let audio = streams.iter().find(|s| s["codec_type"] == "audio").unwrap();
        assert_eq!(audio["codec_name"], "opus");
        assert_eq!(audio["sample_rate"], "48000");
        assert_eq!(audio["channels"], 2);

        let pts_of = |index: &serde_json::Value| -> Vec<u64> {
            report["packets"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|p| p["stream_index"] == *index)
                .map(|p| p["pts"].as_u64().unwrap())
                .collect()
        };
        let video_pts: Vec<u64> = (0..10).map(|i| 90_000 + i * 1_500).collect();
        let audio_pts: Vec<u64> = (0..10).map(|i| 90_000 + i * 1_800).collect();
        assert_eq!(pts_of(&video["index"]), video_pts);
        assert_eq!(pts_of(&audio["index"]), audio_pts);
    }
}
