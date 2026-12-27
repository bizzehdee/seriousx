//! Windows' H.264 decoder, with each picture copied to NV12 in memory.

use std::{
    collections::VecDeque,
    mem::ManuallyDrop,
    time::{Duration, Instant},
};

use seriousx_core::{
    DecodeError, EncodedVideoFrame, FrameData, Nv12Planes, VideoDecoder, VideoFrame,
};
use windows::{
    Win32::{
        Media::MediaFoundation::{
            CLSID_MSH264DecoderMFT, IMFDXGIBuffer, IMFMediaType, IMFSample, IMFTransform,
            MF_E_NOTACCEPTING, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE,
            MF_LOW_LATENCY, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
            MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MFMediaType_Video,
            MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_START_OF_STREAM,
            MFT_MESSAGE_SET_D3D_MANAGER, MFT_OUTPUT_DATA_BUFFER,
            MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFVideoFormat_H264, MFVideoFormat_NV12,
            MFVideoInterlace_Progressive,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{Error, Interface, Result as WindowsResult},
};

use crate::{
    gpu::{Copy, Gpu, Read},
    picture::{Area, cut},
    platform::{self, Platform},
};

/// The size that the decoder is opened for. The stream says its own.
const SIZE: (u32, u32) = (1920, 1080);
/// The time from one frame to the next that the decoder is told, in its unit
/// of 100 ns. It gives the time back with the picture, which tells the frame.
const FRAME_TIME: i64 = 166_667;
/// The most frames whose pictures are waited for. The oldest are given up, as
/// a frame that could not be decoded has none.
const MAX_WAITING: usize = 32;
/// The most pictures that the GPU works on at once. With more, the decoder
/// waits for the oldest, so that the frames it cannot keep up with wait where
/// their number is limited, and not in the GPU's own queue.
const MOST_AT_WORK: usize = 4;
/// How long the wait for the GPU rests between two looks.
const LOOK: Duration = Duration::from_micros(500);

/// How the pictures of the present stream lie in memory.
#[derive(Debug, Clone, Copy)]
struct Shape {
    stride: usize,
    rows: usize,
    area: Area,
}

/// An open decoder of Windows.
pub struct MediaFoundationDecoder {
    platform: &'static Platform,
    transform: IMFTransform,
    /// None when the processor decodes.
    gpu: Option<Gpu>,
    shape: Option<Shape>,
    /// The frames in the decoder: the time of each, and its arrival.
    waiting: VecDeque<(i64, Instant)>,
    next: i64,
    /// The pictures that the GPU still works on, oldest first, each with the
    /// arrival of its frame.
    at_work: VecDeque<(Copy, Instant)>,
    ready: Option<VideoFrame>,
    /// Whether the log has said what decodes.
    told: bool,
}

// SAFETY: the decoder is made in COM's multithreaded apartment, where every
// thread of the client that chose none is too, and Microsoft's decoder and
// Direct3D 11 belong to no thread. `&mut self` keeps two threads from using
// them at once.
unsafe impl Send for MediaFoundationDecoder {}

impl MediaFoundationDecoder {
    pub(crate) fn open() -> Result<Self, String> {
        let platform = platform::shared()?;
        // The caller can be the window's thread, which is in an apartment of
        // its own.
        std::thread::scope(|scope| {
            scope
                .spawn(|| Self::open_here(platform))
                .join()
                .unwrap_or_else(|_| Err("its start did not come to an end".to_owned()))
        })
    }

    fn open_here(platform: &'static Platform) -> Result<Self, String> {
        let refused = |error: Error| format!("Windows' decoder did not start: {error}");
        // SAFETY: the ID is that of Microsoft's H.264 decoder, which is a
        // media transform.
        let transform: IMFTransform =
            unsafe { CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER) }
                .map_err(|error| format!("this Windows has no H.264 decoder: {error}"))?;
        // SAFETY: the decoder has its own attributes; an attribute that it
        // does not know changes nothing.
        unsafe {
            transform
                .GetAttributes()
                .and_then(|attributes| attributes.SetUINT32(&MF_LOW_LATENCY, 1))
        }
        .map_err(refused)?;
        let gpu = Gpu::open(platform)
            .and_then(|gpu| {
                // SAFETY: the message takes a device manager, which the
                // decoder keeps a reference to.
                unsafe {
                    transform.ProcessMessage(
                        MFT_MESSAGE_SET_D3D_MANAGER,
                        gpu.manager.as_raw() as usize,
                    )?;
                }
                Ok(gpu)
            })
            .inspect_err(|error| tracing::info!(%error, "Windows' decoder gets no GPU"))
            .ok();
        let mut decoder = Self {
            platform,
            transform,
            gpu,
            shape: None,
            waiting: VecDeque::new(),
            next: 0,
            at_work: VecDeque::new(),
            ready: None,
            told: false,
        };
        decoder.set_types().map_err(refused)?;
        Ok(decoder)
    }

    /// Says what goes in and what comes out, and starts the stream.
    fn set_types(&mut self) -> WindowsResult<()> {
        let input = self.platform.media_type()?;
        // SAFETY: each attribute has the type that Media Foundation gives
        // it, and the messages take nothing.
        unsafe {
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            input.SetUINT64(
                &MF_MT_FRAME_SIZE,
                u64::from(SIZE.0) << 32 | u64::from(SIZE.1),
            )?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            self.transform.SetInputType(0, &input, 0)?;
        }
        self.take_nv12()?;
        // SAFETY: as above.
        unsafe {
            self.transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            self.transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
        }
    }

    /// Asks for NV12 out of what the decoder offers for the present stream.
    fn take_nv12(&mut self) -> WindowsResult<()> {
        self.shape = None;
        let mut index = 0;
        loop {
            // SAFETY: the decoder gives an error after its last type, which
            // ends the loop.
            unsafe {
                let offered = self.transform.GetOutputAvailableType(0, index)?;
                if offered.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 {
                    self.transform.SetOutputType(0, &offered, 0)?;
                    self.shape = shape_of(&offered);
                    return Ok(());
                }
            }
            index += 1;
        }
    }

    /// Gives `data` to the decoder.
    fn send(&mut self, data: &[u8], received_at: Instant) -> Result<(), DecodeError> {
        let length = u32::try_from(data.len())
            .map_err(|_| DecodeError::Failed("a frame is too large".to_owned()))?;
        let time = self.next;
        let sample = self.packed(data, length, time).map_err(failed)?;
        // SAFETY: the sample holds one whole frame.
        let mut sent = unsafe { self.transform.ProcessInput(0, &sample, 0) };
        if matches!(&sent, Err(error) if error.code() == MF_E_NOTACCEPTING) {
            // It has pictures to give first.
            self.receive()?;
            // SAFETY: as above.
            sent = unsafe { self.transform.ProcessInput(0, &sample, 0) };
        }
        sent.map_err(refused)?;
        self.next += FRAME_TIME;
        if self.waiting.len() == MAX_WAITING {
            self.waiting.pop_front();
        }
        self.waiting.push_back((time, received_at));
        Ok(())
    }

    fn packed(&self, data: &[u8], length: u32, time: i64) -> WindowsResult<IMFSample> {
        let buffer = self.platform.buffer(length)?;
        let sample = self.platform.sample()?;
        // SAFETY: the locked memory has room for the `length` bytes that the
        // buffer was made for, and is written before it is unlocked.
        unsafe {
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len());
            }
            buffer.Unlock()?;
            buffer.SetCurrentLength(length)?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(time)?;
            sample.SetSampleDuration(FRAME_TIME)?;
        }
        Ok(sample)
    }

    /// Takes every picture that is ready, keeping the newest.
    fn receive(&mut self) -> Result<(), DecodeError> {
        loop {
            match self.output() {
                Ok(Some(sample)) => self.take(&sample)?,
                Ok(None) => {}
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    self.take_nv12().map_err(failed)?;
                }
                Err(error) => return Err(refused(error)),
            }
        }
    }

    /// The decoder's next output.
    fn output(&self) -> WindowsResult<Option<IMFSample>> {
        // SAFETY: the stream 0 is the decoder's only one.
        let wants = unsafe { self.transform.GetOutputStreamInfo(0)? };
        let own = if wants.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
            let sample = self.platform.sample()?;
            let buffer = self.platform.buffer(wants.cbSize.max(1))?;
            // SAFETY: the sample keeps its own reference to the buffer.
            unsafe { sample.AddBuffer(&buffer)? };
            Some(sample)
        } else {
            None
        };
        let mut output = [MFT_OUTPUT_DATA_BUFFER {
            pSample: ManuallyDrop::new(own),
            ..MFT_OUTPUT_DATA_BUFFER::default()
        }];
        let mut status = 0;
        // SAFETY: there is one place for the one stream, with a sample where
        // the decoder brings none.
        let result = unsafe { self.transform.ProcessOutput(0, &mut output, &mut status) };
        let [output] = output;
        // Both belong to the caller, also after an error.
        drop(ManuallyDrop::into_inner(output.pEvents));
        let sample = ManuallyDrop::into_inner(output.pSample);
        result.map(|()| sample)
    }

    /// Copies the picture in `sample` out.
    fn take(&mut self, sample: &IMFSample) -> Result<(), DecodeError> {
        // SAFETY: the sample is a decoded picture with its time.
        let time = unsafe { sample.GetSampleTime() }.unwrap_or(i64::MAX);
        let mut received_at = None;
        while self.waiting.front().is_some_and(|(of, _)| *of <= time) {
            received_at = self.waiting.pop_front().map(|(_, at)| at);
        }
        let shape = self
            .shape
            .ok_or_else(|| DecodeError::Failed("the picture's size is not known".to_owned()))?;
        let Some(received_at) = received_at else {
            return Ok(());
        };
        if self.start_copy(sample, shape, received_at)? {
            return Ok(());
        }
        let picture = Self::read(sample, shape)
            .map_err(failed)?
            .ok_or_else(layout_not_taken)?;
        self.give(picture, received_at);
        Ok(())
    }

    fn give(&mut self, picture: Nv12Planes, received_at: Instant) {
        self.ready = Some(VideoFrame {
            data: FrameData::Cpu(picture),
            received_at,
            decoded_at: Instant::now(),
        });
    }

    /// Starts the copy of a picture that is on the GPU, and says whether it
    /// is.
    fn start_copy(
        &mut self,
        sample: &IMFSample,
        shape: Shape,
        received_at: Instant,
    ) -> Result<bool, DecodeError> {
        // SAFETY: a decoded sample has one buffer.
        let first = unsafe { sample.GetBufferByIndex(0) }.map_err(failed)?;
        let on_gpu = first.cast::<IMFDXGIBuffer>().ok();
        if !self.told {
            self.told = true;
            tracing::info!(gpu = on_gpu.is_some(), ?shape, "Windows' decoder decodes");
        }
        let (Some(gpu), Some(decoded)) = (&mut self.gpu, on_gpu) else {
            return Ok(false);
        };
        let mut waited_for = None;
        if self.at_work.len() == MOST_AT_WORK
            && let Some((oldest, arrived)) = self.at_work.pop_front()
        {
            gpu.finish(&oldest).map_err(failed)?;
            // Kept, as a GPU that is always behind may have no newer one done.
            if let Read::Picture(picture) = gpu.read(&oldest).map_err(failed)? {
                waited_for = Some((picture, arrived));
            }
            gpu.give_back(oldest);
        }
        let copy = gpu
            .start(&decoded, shape.area)
            .map_err(failed)?
            .ok_or_else(layout_not_taken)?;
        self.at_work.push_back((copy, received_at));
        if let Some((picture, arrived)) = waited_for {
            self.give(picture, arrived);
        }
        Ok(true)
    }

    /// Reads the newest picture that the GPU is done with, and passes over
    /// those before it. Says whether there was one.
    fn collect(&mut self) -> Result<bool, DecodeError> {
        let Some(gpu) = &mut self.gpu else {
            return Ok(false);
        };
        for index in (0..self.at_work.len()).rev() {
            let (copy, received_at) = &self.at_work[index];
            let received_at = *received_at;
            let picture = match gpu.read(copy).map_err(failed)? {
                Read::Working => continue,
                Read::Outside => return Err(layout_not_taken()),
                Read::Picture(picture) => picture,
            };
            for (copy, _) in self.at_work.drain(..=index) {
                gpu.give_back(copy);
            }
            self.give(picture, received_at);
            return Ok(true);
        }
        Ok(false)
    }

    /// The picture in a sample that the processor decoded.
    fn read(sample: &IMFSample, shape: Shape) -> WindowsResult<Option<Nv12Planes>> {
        // SAFETY: the locked memory holds `length` bytes, which are read
        // before it is unlocked.
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer()?;
            let (mut from, mut length) = (std::ptr::null_mut(), 0);
            buffer.Lock(&mut from, None, Some(&mut length))?;
            let picture = (!from.is_null()).then(|| {
                let bytes = std::slice::from_raw_parts(from, length as usize);
                cut(bytes, shape.stride, shape.rows, shape.area)
            });
            buffer.Unlock()?;
            Ok(picture.flatten())
        }
    }
}

/// How the pictures of the type `offered` lie in memory.
fn shape_of(offered: &IMFMediaType) -> Option<Shape> {
    let mut bytes = [0; 16];
    // SAFETY: each attribute is asked for with its own type, and the area
    // is written within the 16 bytes that it has.
    let (size, stride, shown) = unsafe {
        (
            offered.GetUINT64(&MF_MT_FRAME_SIZE).ok()?,
            offered.GetUINT32(&MF_MT_DEFAULT_STRIDE).ok(),
            offered
                .GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut bytes, None)
                .is_ok(),
        )
    };
    let (width, height) = ((size >> 32) as u32, size as u32);
    let whole = Area {
        left: 0,
        top: 0,
        size: (width, height),
    };
    let area = if shown {
        Area::of_video_area(&bytes).unwrap_or(whole)
    } else {
        whole
    };
    Some(Shape {
        // A signed number: a picture stored bottom up has a negative one,
        // which NV12 does not have.
        stride: stride
            .filter(|stride| stride.cast_signed() > 0)
            .unwrap_or(width) as usize,
        rows: height as usize,
        area,
    })
}

fn layout_not_taken() -> DecodeError {
    DecodeError::Failed("the picture's layout is not taken".to_owned())
}

/// An error that a keyframe does not mend.
fn failed(error: Error) -> DecodeError {
    DecodeError::Failed(format!("Windows' decoder gave {error}"))
}

/// An error about one frame.
fn refused(error: Error) -> DecodeError {
    DecodeError::KeyframeRequired(format!("Windows' decoder gave {error}"))
}

impl VideoDecoder for MediaFoundationDecoder {
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
        if frame.data.is_empty() {
            return Ok(());
        }
        self.send(&frame.data, frame.received_at)?;
        self.receive()?;
        self.collect().map(|_| ())
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
        self.ready.take()
    }

    fn is_working(&self) -> bool {
        !self.at_work.is_empty()
    }

    fn wait(&mut self, most: Duration) -> Result<(), DecodeError> {
        let until = Instant::now() + most;
        while !self.collect()? && !self.at_work.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(LOOK));
        }
        Ok(())
    }
}
