//! The NAL units of an Annex B H.264 frame, and the parameter sets and
//! keyframes in them, for the recording and the relay to OBS.

/// The H.264 NAL unit types that the recording and the relay need.
pub(crate) const NAL_IDR: u8 = 5;
pub(crate) const NAL_SPS: u8 = 7;
pub(crate) const NAL_PPS: u8 = 8;

/// The four-byte start code written before a parameter set.
pub(crate) const START_CODE: [u8; 4] = [0, 0, 0, 1];

/// The NAL units of an Annex B frame, each without its start code.
pub(crate) fn nal_units(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let starts: Vec<usize> = (0..data.len().saturating_sub(2))
        .filter(|&i| data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1)
        .map(|i| i + 3)
        .collect();
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .map(|&next| {
            // The zero before a four-byte start code is not the unit's.
            let end = next - 3;
            if end > 0 && data[end - 1] == 0 {
                end - 1
            } else {
                end
            }
        })
        .chain(std::iter::once(data.len()))
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .filter(|(start, end)| start < end)
        .map(move |(start, end)| &data[start..end])
}

pub(crate) fn nal_type(unit: &[u8]) -> u8 {
    unit[0] & 0x1f
}

/// The last sequence and picture parameter sets of the stream.
#[derive(Debug, Default, Clone)]
pub(crate) struct ParameterSets {
    pub(crate) sps: Option<Vec<u8>>,
    pub(crate) pps: Option<Vec<u8>>,
}

impl ParameterSets {
    /// Keeps the parameter sets that `frame` holds.
    pub(crate) fn see(&mut self, frame: &[u8]) {
        for unit in nal_units(frame) {
            match nal_type(unit) {
                NAL_SPS => self.sps = Some(unit.to_vec()),
                NAL_PPS => self.pps = Some(unit.to_vec()),
                _ => {}
            }
        }
    }
}

/// What a frame holds that decides where a recording, or a relayed
/// stream, can start.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Contents {
    pub(crate) idr: bool,
    pub(crate) sps: bool,
    pub(crate) pps: bool,
}

pub(crate) fn contents(frame: &[u8]) -> Contents {
    nal_units(frame).fold(Contents::default(), |mut found, unit| {
        match nal_type(unit) {
            NAL_IDR => found.idr = true,
            NAL_SPS => found.sps = true,
            NAL_PPS => found.pps = true,
            _ => {}
        }
        found
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPS: [u8; 3] = [0x67, 0x42, 0x00];
    const PPS: [u8; 2] = [0x68, 0xce];
    const IDR: [u8; 3] = [0x65, 0x88, 0x84];
    const SLICE: [u8; 3] = [0x41, 0x9a, 0x02];

    /// An Annex B frame of `units`, with four-byte start codes.
    fn frame(units: &[&[u8]]) -> Vec<u8> {
        units
            .iter()
            .flat_map(|unit| START_CODE.iter().chain(unit.iter()).copied())
            .collect()
    }

    #[test]
    fn a_frame_is_split_at_three_and_four_byte_start_codes() {
        let data = [
            0, 0, 0, 1, 0x67, 0x42, 0, 0, 1, 0x68, 0xce, 0, 0, 0, 1, 0x65, 0x88,
        ];

        let units: Vec<&[u8]> = nal_units(&data).collect();

        assert_eq!(units, [&[0x67, 0x42][..], &[0x68, 0xce], &[0x65, 0x88]]);
    }

    #[test]
    fn a_frame_with_an_idr_slice_is_a_keyframe() {
        assert!(contents(&frame(&[&SPS, &PPS, &IDR])).idr);
        assert!(!contents(&frame(&[&SLICE])).idr);
    }
}
