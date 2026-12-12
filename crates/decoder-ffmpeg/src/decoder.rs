//! FFmpeg's H.264 decoder, with each picture converted to NV12 in system
//! memory (T129).

use std::{
    ffi::{CStr, c_int, c_void},
    ptr,
    sync::Arc,
    time::Instant,
};

use seriousx_core::{DecodeError, EncodedVideoFrame, FrameData, VideoDecoder, VideoFrame};

use crate::{
    convert::{Layout, Plane, to_nv12},
    library::Ffmpeg,
};

/// `AVERROR(EAGAIN)`: the decoder wants more input, or has no picture yet.
/// `EAGAIN` is 11 on Linux and in Windows' C library alike.
const AGAIN: c_int = -11;
/// `AVERROR_EOF`: `FFERRTAG('E', 'O', 'F', ' ')`.
const END: c_int = -0x2046_4F45;
/// `AV_INPUT_BUFFER_PADDING_SIZE` of FFmpeg 4.4 to 9.1 is at most 64:
/// zeroed bytes after a packet that the decoder may read past its end.
const PADDING: usize = 64;

/// The first fields of `AVFrame`, the same in FFmpeg 4.4 to 9.1 (the T128
/// record). Only these are read; the rest of the structure is FFmpeg's.
#[repr(C)]
struct FrameHead {
    data: [*mut u8; 8],
    linesize: [c_int; 8],
    extended_data: *mut *mut u8,
    width: c_int,
    height: c_int,
    nb_samples: c_int,
    format: c_int,
}

/// An open H.264 decoder of the loaded FFmpeg.
pub struct FfmpegDecoder {
    ffmpeg: Arc<Ffmpeg>,
    context: *mut c_void,
    packet: *mut c_void,
    frame: *mut c_void,
    /// At most one picture waits: a newer one replaces it, so no queue
    /// forms.
    ready: Option<VideoFrame>,
}

impl FfmpegDecoder {
    /// Opens FFmpeg's `h264` decoder: the `low_delay` flag and slice
    /// threading only, so that no frame is held back for another.
    pub(crate) fn open(ffmpeg: Arc<Ffmpeg>) -> Result<Self, String> {
        let mut decoder = Self {
            ffmpeg,
            context: ptr::null_mut(),
            packet: ptr::null_mut(),
            frame: ptr::null_mut(),
            ready: None,
        };
        let f = Arc::clone(&decoder.ffmpeg);
        // SAFETY: the functions are FFmpeg's, called as its headers declare;
        // the strings are NUL-terminated; every pointer that FFmpeg gives is
        // checked for null, and freed in `Drop` if it was set.
        unsafe {
            let codec = (f.find_decoder_by_name)(c"h264".as_ptr());
            if codec.is_null() {
                return Err("this FFmpeg has no h264 decoder".to_owned());
            }
            decoder.context = (f.alloc_context3)(codec);
            if decoder.context.is_null() {
                return Err("the decoder could not be allocated".to_owned());
            }
            for (name, value) in [
                (c"flags", c"+low_delay"),
                (c"thread_type", c"slice"),
                (c"threads", c"0"),
            ] {
                if (f.opt_set)(decoder.context, name.as_ptr(), value.as_ptr(), 0) < 0 {
                    return Err(format!("the option {name:?} was refused"));
                }
            }
            if (f.open2)(decoder.context, codec, ptr::null_mut()) < 0 {
                return Err("the h264 decoder could not be opened".to_owned());
            }
            decoder.packet = (f.packet_alloc)();
            decoder.frame = (f.frame_alloc)();
        }
        if decoder.packet.is_null() || decoder.frame.is_null() {
            return Err("a packet or a picture could not be allocated".to_owned());
        }
        Ok(decoder)
    }

    /// Sends `data` as one packet.
    fn send(&mut self, data: &[u8]) -> Result<(), DecodeError> {
        let length = c_int::try_from(data.len())
            .ok()
            .filter(|_| data.len().checked_add(PADDING).is_some())
            .ok_or_else(|| DecodeError::Failed("a frame is too large".to_owned()))?;
        let f = &self.ffmpeg;
        // SAFETY: `buffer` is FFmpeg's own allocation of `data.len()` plus
        // the padding, filled within those bounds; `av_packet_from_data`
        // takes it over, or it is freed here when that fails; the packet is
        // emptied after the send, which keeps its own reference if needed.
        unsafe {
            let buffer = (f.malloc)(data.len() + PADDING).cast::<u8>();
            if buffer.is_null() {
                return Err(DecodeError::Failed("no memory for a frame".to_owned()));
            }
            ptr::copy_nonoverlapping(data.as_ptr(), buffer, data.len());
            ptr::write_bytes(buffer.add(data.len()), 0, PADDING);
            if (f.packet_from_data)(self.packet, buffer, length) < 0 {
                (f.free)(buffer.cast());
                return Err(DecodeError::Failed(
                    "a frame could not be packed".to_owned(),
                ));
            }
            let sent = (f.send_packet)(self.context, self.packet);
            (f.packet_unref)(self.packet);
            if sent < 0 && sent != AGAIN {
                return Err(DecodeError::KeyframeRequired(format!(
                    "FFmpeg refused the frame ({sent})"
                )));
            }
        }
        Ok(())
    }

    /// Takes every picture that is ready, keeping the newest.
    fn receive(&mut self, received_at: Instant) -> Result<(), DecodeError> {
        loop {
            let f = Arc::clone(&self.ffmpeg);
            // SAFETY: `self.frame` is FFmpeg's frame, which it fills; it is
            // emptied after each picture is read.
            let got = unsafe { (f.receive_frame)(self.context, self.frame) };
            if got == AGAIN || got == END {
                return Ok(());
            }
            if got < 0 {
                return Err(DecodeError::KeyframeRequired(format!(
                    "FFmpeg could not decode the frame ({got})"
                )));
            }
            let picture = self.picture();
            // SAFETY: as above.
            unsafe { (f.frame_unref)(self.frame) };
            self.ready = Some(VideoFrame {
                data: FrameData::Cpu(picture?),
                received_at,
                decoded_at: Instant::now(),
            });
        }
    }

    /// The picture in `self.frame`, as NV12.
    fn picture(&self) -> Result<seriousx_core::Nv12Planes, DecodeError> {
        let failed = |reason: String| DecodeError::KeyframeRequired(reason);
        // SAFETY: `self.frame` holds a decoded picture: its first fields
        // have the layout of `FrameHead` in every FFmpeg this crate loads.
        let head = unsafe { &*self.frame.cast::<FrameHead>() };
        // SAFETY: `av_get_pix_fmt_name` gives a static NUL-terminated name,
        // or null for an unknown format.
        let name = unsafe {
            let name = (self.ffmpeg.pix_fmt_name)(head.format);
            if name.is_null() {
                return Err(failed(format!("unknown pixel format {}", head.format)));
            }
            CStr::from_ptr(name).to_string_lossy().into_owned()
        };
        let layout = Layout::of(&name)
            .ok_or_else(|| failed(format!("the picture is {name}, which is not taken")))?;
        let size = (
            u32::try_from(head.width).map_err(|_| failed("a negative width".to_owned()))?,
            u32::try_from(head.height).map_err(|_| failed("a negative height".to_owned()))?,
        );
        let (chroma_rows, plane_count) = (
            size.1.div_ceil(2) as usize,
            if layout == Layout::Nv12 { 2 } else { 3 },
        );
        let mut planes = Vec::with_capacity(plane_count);
        for index in 0..plane_count {
            let stride = usize::try_from(head.linesize[index])
                .map_err(|_| failed("a picture stored bottom up".to_owned()))?;
            let rows = if index == 0 {
                size.1 as usize
            } else {
                chroma_rows
            };
            if head.data[index].is_null() {
                return Err(failed("a plane of the picture is missing".to_owned()));
            }
            // SAFETY: FFmpeg's plane `index` holds `rows` rows of `stride`
            // bytes from `data[index]`, as long as the frame is not emptied,
            // which happens only after this conversion.
            let bytes = unsafe { std::slice::from_raw_parts(head.data[index], stride * rows) };
            planes.push(Plane { bytes, stride });
        }
        to_nv12(size, layout, &planes).map_err(|error| failed(error.to_string()))
    }
}

// SAFETY: the context, packet and frame are this decoder's alone, created
// in `open` and freed in `Drop`, and reached only through `&mut self`, so
// no two threads use them at once. FFmpeg ties none of them to the thread
// that made them, so the decoder can run on its own thread (T155).
unsafe impl Send for FfmpegDecoder {}

impl VideoDecoder for FfmpegDecoder {
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
        if frame.data.is_empty() {
            return Ok(());
        }
        self.send(&frame.data)?;
        self.receive(frame.received_at)
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
        self.ready.take()
    }
}

impl Drop for FfmpegDecoder {
    fn drop(&mut self) {
        let f = &self.ffmpeg;
        // SAFETY: each pointer is FFmpeg's, or null, which the free
        // functions take; each sets its pointer to null.
        unsafe {
            if !self.frame.is_null() {
                (f.frame_free)(&mut self.frame);
            }
            if !self.packet.is_null() {
                (f.packet_free)(&mut self.packet);
            }
            if !self.context.is_null() {
                (f.free_context)(&mut self.context);
            }
        }
    }
}
