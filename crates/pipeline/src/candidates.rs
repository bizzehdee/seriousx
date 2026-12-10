//! The backends that this build holds, in the order they are tried. This is
//! the only place that names them.

use seriousx_core::{DecoderBackend, PresentMode, RendererBackend};

/// A backend, and whether it is taken only when an override names it.
pub(crate) struct Candidate<B: ?Sized> {
    pub(crate) backend: Box<B>,
    pub(crate) override_only: bool,
}

pub(crate) fn decoders() -> Vec<Candidate<dyn DecoderBackend>> {
    vec![
        #[cfg(feature = "gpu-video")]
        Candidate {
            backend: Box::new(seriousx_decoder_gpu_video::GpuVideoBackend),
            override_only: false,
        },
        #[cfg(feature = "test-pattern")]
        Candidate {
            backend: Box::new(seriousx_decoder_test_pattern::TestPatternBackend),
            override_only: true,
        },
    ]
}

pub(crate) fn renderers(present_mode: PresentMode) -> Vec<Candidate<dyn RendererBackend>> {
    #[cfg(not(feature = "renderer-wgpu"))]
    let _ = present_mode;
    vec![
        #[cfg(feature = "renderer-wgpu")]
        Candidate {
            backend: Box::new(seriousx_renderer_wgpu::WgpuRendererBackend { present_mode }),
            override_only: false,
        },
    ]
}
