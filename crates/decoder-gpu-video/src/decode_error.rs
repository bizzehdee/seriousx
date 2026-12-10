use gpu_video::{ReferenceManagementError, VideoDecoderError};
use seriousx_core::DecodeError;

/// Sorts an error of `gpu-video` into the two kinds that recovery knows.
///
/// A broken bitstream and lost references end with the next keyframe. A
/// device fault, and a stream feature that `gpu-video` does not decode, do
/// not.
pub(crate) fn decode_error(error: VideoDecoderError) -> DecodeError {
    let text = error.to_string();
    match error {
        VideoDecoderError::InvalidInputData(_)
        | VideoDecoderError::ParserError(_)
        | VideoDecoderError::ReferenceManagementError(
            ReferenceManagementError::CorruptedState | ReferenceManagementError::IncorrectData(_),
        ) => DecodeError::KeyframeRequired(text),
        _ => DecodeError::Failed(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_stream_or_lost_references_ask_for_a_keyframe() {
        let keyframe_kinds = [
            VideoDecoderError::InvalidInputData("a slice was cut".to_owned()),
            VideoDecoderError::ReferenceManagementError(ReferenceManagementError::CorruptedState),
            VideoDecoderError::ReferenceManagementError(ReferenceManagementError::IncorrectData(
                "a gap in frame_num".to_owned(),
            )),
        ];

        for error in keyframe_kinds {
            assert!(decode_error(error).keyframe_required());
        }
    }

    #[test]
    fn a_device_fault_or_an_unsupported_stream_fails() {
        let failed_kinds = [
            VideoDecoderError::DecoderUnsupported,
            VideoDecoderError::DecodeSubmissionTimeout,
            VideoDecoderError::ReferenceManagementError(
                ReferenceManagementError::PicOrderCntTypeNotSupported(1),
            ),
        ];

        for error in failed_kinds {
            assert!(!decode_error(error).keyframe_required());
        }
    }

    #[test]
    fn the_text_of_gpu_video_is_kept() {
        let error = decode_error(VideoDecoderError::DecodeSubmissionTimeout);

        assert_eq!(
            error,
            DecodeError::Failed("Decode submission timed out".to_owned())
        );
    }
}
