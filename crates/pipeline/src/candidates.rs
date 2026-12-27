//! The backends that this build holds, in the order they are tried. This is
//! the only place that names them.

use seriousx_core::{DecoderBackend, PresentMode, RendererBackend, ScalingFilter};

/// A backend, and whether it is taken only when an override names it.
pub(crate) struct Candidate<B: ?Sized> {
    pub(crate) backend: Box<B>,
    pub(crate) override_only: bool,
}

impl<B: ?Sized> Candidate<B> {
    /// Whether the selection tries this candidate, whose name is `name`.
    /// `wanted` names the only backend to try. Without it, a backend meant
    /// for overrides only is not tried.
    pub(crate) fn is_tried(&self, name: &str, wanted: Option<&str>) -> bool {
        match wanted {
            Some(wanted) => name == wanted,
            None => !self.override_only,
        }
    }
}

pub(crate) fn decoders() -> Vec<Candidate<dyn DecoderBackend>> {
    vec![
        #[cfg(target_os = "android")]
        Candidate {
            backend: Box::new(seriousx_decoder_mediacodec::MediaCodecBackend),
            override_only: false,
        },
        // Which phones have Vulkan Video is not known (#220).
        #[cfg(all(feature = "gpu-video", not(target_os = "android")))]
        Candidate {
            backend: Box::new(seriousx_decoder_gpu_video::GpuVideoBackend),
            override_only: false,
        },
        // Before FFmpeg, as there is nothing to install for it (#283).
        #[cfg(windows)]
        Candidate {
            backend: Box::new(seriousx_decoder_media_foundation::MediaFoundationBackend),
            override_only: false,
        },
        // Where the user has installed FFmpeg; refused with the reason
        // elsewhere. A phone has none to load.
        #[cfg(all(feature = "ffmpeg", not(target_os = "android")))]
        Candidate {
            backend: Box::new(seriousx_decoder_ffmpeg::FfmpegBackend),
            override_only: false,
        },
        #[cfg(feature = "test-pattern")]
        Candidate {
            backend: Box::new(seriousx_decoder_test_pattern::TestPatternBackend),
            override_only: true,
        },
    ]
}

pub(crate) fn renderers(
    present_mode: PresentMode,
    scaling: ScalingFilter,
) -> Vec<Candidate<dyn RendererBackend>> {
    #[cfg(not(feature = "renderer-wgpu"))]
    let _ = (present_mode, scaling);
    vec![
        #[cfg(feature = "renderer-wgpu")]
        Candidate {
            backend: Box::new(seriousx_renderer_wgpu::WgpuRendererBackend {
                present_mode,
                scaling,
            }),
            override_only: false,
        },
        // Only when named: it needs a GPU context on the software adapter,
        // which `create_graphics` makes for it alone.
        #[cfg(feature = "renderer-wgpu")]
        Candidate {
            backend: Box::new(seriousx_renderer_wgpu::SoftwareRendererBackend {
                present_mode,
                scaling,
            }),
            override_only: true,
        },
    ]
}

/// The names of the decoders that the selection tries without an
/// override, in order. FFmpeg's and Windows' own are among them only where
/// they are installed, so that the settings window offers them only then.
pub fn decoder_names() -> Vec<&'static str> {
    decoders()
        .iter()
        .filter(|candidate| !candidate.override_only)
        .filter(|candidate| present(candidate.backend.name()))
        .map(|candidate| candidate.backend.name())
        .collect()
}

/// Whether the backend named `name` can be offered on this machine.
fn present(name: &str) -> bool {
    #[cfg(feature = "ffmpeg")]
    if name == seriousx_decoder_ffmpeg::FfmpegBackend::NAME {
        return seriousx_decoder_ffmpeg::installed();
    }
    // The editions "N" of Windows lack it.
    #[cfg(windows)]
    if name == seriousx_decoder_media_foundation::MediaFoundationBackend::NAME {
        return seriousx_decoder_media_foundation::installed();
    }
    let _ = name;
    true
}

/// The names of the renderers that the selection tries without an
/// override, in order.
pub fn renderer_names() -> Vec<&'static str> {
    renderers(PresentMode::default(), ScalingFilter::default())
        .iter()
        .filter(|candidate| !candidate.override_only)
        .map(|candidate| candidate.backend.name())
        .collect()
}

/// Every renderer of this build, those taken only when named included, for
/// the settings window's choice.
pub fn renderer_choices() -> Vec<&'static str> {
    renderers(PresentMode::default(), ScalingFilter::default())
        .iter()
        .map(|candidate| candidate.backend.name())
        .collect()
}

/// Whether the decoder named `name` decodes on the processor, or is waited
/// for as MediaCodec and Windows' own are, for long enough that the client
/// runs it on a thread of its own, so that the socket is read meanwhile (T155). FFmpeg took a median 6.7 ms a frame
/// at 1440p; the GPU decoders take a fraction of a millisecond.
pub fn decodes_on_processor(name: &str) -> bool {
    #[cfg(target_os = "android")]
    if name == seriousx_decoder_mediacodec::MediaCodecBackend::NAME {
        return true;
    }
    #[cfg(windows)]
    if name == seriousx_decoder_media_foundation::MediaFoundationBackend::NAME {
        return true;
    }
    #[cfg(feature = "ffmpeg")]
    if name == seriousx_decoder_ffmpeg::FfmpegBackend::NAME {
        return true;
    }
    let _ = name;
    false
}

/// Whether `renderer`, an override, names the software renderer, whose GPU
/// context is made on the software adapter.
pub fn is_software_renderer(renderer: Option<&str>) -> bool {
    #[cfg(feature = "renderer-wgpu")]
    {
        renderer == Some(seriousx_renderer_wgpu::SoftwareRendererBackend::NAME)
    }
    #[cfg(not(feature = "renderer-wgpu"))]
    {
        let _ = renderer;
        false
    }
}

#[cfg(test)]
mod names_tests {
    use super::*;

    #[test]
    fn the_names_are_those_of_this_build_without_the_overrides_only() {
        let decoders: Vec<&str> = vec![
            #[cfg(feature = "gpu-video")]
            "gpu-video",
            #[cfg(windows)]
            "media-foundation",
            #[cfg(feature = "ffmpeg")]
            "ffmpeg",
        ];
        #[cfg(windows)]
        let decoders: Vec<&str> = decoders
            .into_iter()
            .filter(|name| {
                *name != "media-foundation" || seriousx_decoder_media_foundation::installed()
            })
            .collect();
        #[cfg(feature = "ffmpeg")]
        let decoders: Vec<&str> = decoders
            .into_iter()
            .filter(|name| *name != "ffmpeg" || seriousx_decoder_ffmpeg::installed())
            .collect();
        let renderers: Vec<&str> = vec![
            #[cfg(feature = "renderer-wgpu")]
            "wgpu",
        ];

        assert_eq!(decoder_names(), decoders);
        assert_eq!(renderer_names(), renderers);
    }

    #[test]
    fn only_a_decoder_that_is_waited_for_gets_its_own_thread() {
        assert_eq!(decodes_on_processor("media-foundation"), cfg!(windows));
        assert_eq!(decodes_on_processor("ffmpeg"), cfg!(feature = "ffmpeg"));
        assert!(!decodes_on_processor("gpu-video"));
        assert!(!decodes_on_processor("test-pattern"));
    }

    #[cfg(feature = "renderer-wgpu")]
    #[test]
    fn the_software_renderer_is_a_choice_taken_only_when_named() {
        assert_eq!(renderer_choices(), ["wgpu", "software"]);
        assert!(!renderer_names().contains(&"software"));
        assert!(is_software_renderer(Some("software")));
        assert!(!is_software_renderer(Some("wgpu")));
        assert!(!is_software_renderer(None));
    }
}
