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

/// The names of the decoders that the selection tries without an
/// override, in order.
pub fn decoder_names() -> Vec<&'static str> {
    decoders()
        .iter()
        .filter(|candidate| !candidate.override_only)
        .map(|candidate| candidate.backend.name())
        .collect()
}

/// The names of the renderers that the selection tries without an
/// override, in order.
pub fn renderer_names() -> Vec<&'static str> {
    renderers(PresentMode::default())
        .iter()
        .filter(|candidate| !candidate.override_only)
        .map(|candidate| candidate.backend.name())
        .collect()
}

#[cfg(test)]
mod names_tests {
    use super::*;

    #[test]
    fn the_names_are_those_of_this_build_without_the_overrides_only() {
        let decoders: Vec<&str> = vec![
            #[cfg(feature = "gpu-video")]
            "gpu-video",
        ];
        let renderers: Vec<&str> = vec![
            #[cfg(feature = "renderer-wgpu")]
            "wgpu",
        ];

        assert_eq!(decoder_names(), decoders);
        assert_eq!(renderer_names(), renderers);
    }
}
