use std::{
    sync::mpsc::{self, Receiver},
    time::Instant,
};

use gpu_video::{
    DecoderEvent, EncodedInputChunk, OutputFrame, VideoTexture, WgpuTexturesDecoderH264,
    parameters::DecoderParameters,
};
use seriousx_core::{
    DecodeError, EncodedVideoFrame, FrameData, GpuTexture, VideoDecoder, VideoFrame,
};

use crate::decode_error::decode_error;

/// Decodes H.264 frames on the GPU into pictures in GPU memory.
pub struct GpuVideoDecoder {
    decoder: WgpuTexturesDecoderH264,
    pictures: Receiver<OutputFrame<VideoTexture>>,
    /// The shared device, which holds the decoded pictures.
    device: wgpu::Device,
    ready: Option<VideoFrame>,
    /// Set once the decoder has held a frame, so that the warning is
    /// written once.
    held_a_frame: bool,
}

impl GpuVideoDecoder {
    pub(crate) fn new(
        video_device: &gpu_video::VideoDevice,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Self, gpu_video::VideoDecoderError> {
        let (sender, pictures) = mpsc::channel();
        let parameters = DecoderParameters {
            usage_flags: gpu_video::parameters::DecoderUsage::Streaming,
            ..DecoderParameters::default()
        };
        // The receiver lives as long as the decoder, which owns this
        // callback, so a send cannot fail while the callback runs.
        let decoder =
            video_device.create_wgpu_textures_decoder_h264(queue, parameters, move |picture| {
                let _ = sender.send(picture);
            })?;
        Ok(Self {
            decoder,
            pictures,
            device: device.clone(),
            ready: None,
            held_a_frame: false,
        })
    }
}

impl VideoDecoder for GpuVideoDecoder {
    fn submit(&mut self, frame: &EncodedVideoFrame) -> Result<(), DecodeError> {
        if !frame.contiguous {
            self.decoder
                .process_event(DecoderEvent::SignalDataLoss)
                .map_err(decode_error)?;
        }
        self.decoder
            .decode(EncodedInputChunk {
                data: &frame.data,
                pts: Some(frame.timestamp),
            })
            .map_err(decode_error)?;
        // The parser would otherwise wait for the next frame before it
        // decodes this one: one frame of delay.
        self.decoder
            .process_event(DecoderEvent::SignalFrameEnd)
            .map_err(decode_error)?;

        let mut newest = None;
        let mut dropped = 0usize;
        while let Ok(picture) = self.pictures.try_recv() {
            dropped += usize::from(newest.is_some());
            newest = Some(picture);
        }
        match newest {
            Some(picture) => {
                if dropped > 0 || self.ready.is_some() {
                    tracing::debug!(
                        dropped = dropped + usize::from(self.ready.is_some()),
                        "pictures dropped for a newer one"
                    );
                }
                self.ready = Some(video_frame(picture, &self.device, frame.received_at));
            }
            None if !self.held_a_frame => {
                self.held_a_frame = true;
                tracing::warn!("the decoder held a frame; each held frame adds delay");
            }
            None => {}
        }
        Ok(())
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
        self.ready.take()
    }
}

fn video_frame(
    picture: OutputFrame<VideoTexture>,
    device: &wgpu::Device,
    received_at: Instant,
) -> VideoFrame {
    let texture = picture.data;
    let gpu = GpuTexture {
        size: (texture.width(), texture.height()),
        y: texture.y_plane().create_view(Some("luma")),
        uv: texture.uv_plane().create_view(Some("chroma")),
        device: device.clone(),
    };
    VideoFrame {
        data: FrameData::Gpu(gpu),
        received_at,
        decoded_at: Instant::now(),
    }
}
