//! The backends that this build holds, in the order they are tried. This is
//! the only place that names them.

use seriousx_core::{DecoderBackend, PresentMode, RendererBackend};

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
