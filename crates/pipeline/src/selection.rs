use std::fmt;

use seriousx_core::{
    DecoderBackend, GraphicsContext, PresentMode, Renderer, ScalingFilter, Unsupported,
    VideoDecoder,
};

use crate::candidates::{self, Candidate};

/// A backend that was tried and does not work here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub backend: &'static str,
    pub reason: String,
}

/// Why no decoder or no renderer was selected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectionError {
    #[error("no decoder is named {name}; the decoders are: {known}")]
    UnknownDecoder { name: String, known: String },
    #[error("no renderer is named {name}; the renderers are: {known}")]
    UnknownRenderer { name: String, known: String },
    #[error("no decoder works here{}", Reasons(.0))]
    NoDecoder(Vec<PassedOver>),
    #[error("no renderer works here{}", Reasons(.0))]
    NoRenderer(Vec<PassedOver>),
}

struct Reasons<'a>(&'a [PassedOver]);

impl fmt::Display for Reasons<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|passed| write!(f, "; {}: {}", passed.backend, passed.reason))
    }
}

/// The first decoder that works on `gfx`, with its name. `wanted` names the
/// only decoder to try. Without it, a decoder that is meant for overrides
/// only is not tried.
pub fn select_decoder(
    gfx: &GraphicsContext,
    wanted: Option<&str>,
) -> Result<(&'static str, Box<dyn VideoDecoder>), SelectionError> {
    let candidates = candidates::decoders();
    let (index, decoder) = select_decoder_from(gfx, &candidates, wanted)?;
    Ok((candidates[index].backend.name(), decoder))
}

/// As `select_decoder`, from a list of candidates, and with the position
/// of the selected one in the list.
pub(crate) fn select_decoder_from(
    gfx: &GraphicsContext,
    candidates: &[Candidate<dyn DecoderBackend>],
    wanted: Option<&str>,
) -> Result<(usize, Box<dyn VideoDecoder>), SelectionError> {
    pick(
        candidates,
        wanted,
        |backend| backend.name(),
        |backend| backend.probe(gfx),
    )
    .map_err(|failure| match failure {
        Failure::Unknown { name, known } => SelectionError::UnknownDecoder { name, known },
        Failure::NoneWorks(passed) => SelectionError::NoDecoder(passed),
    })
}

/// The first renderer that works on `gfx`, with its name. `wanted` names
/// the only renderer to try; `scaling` is how it scales the picture.
pub fn select_renderer(
    gfx: &GraphicsContext,
    wanted: Option<&str>,
    present_mode: PresentMode,
    scaling: ScalingFilter,
) -> Result<(&'static str, Box<dyn Renderer>), SelectionError> {
    let candidates = candidates::renderers(present_mode, scaling);
    pick(
        &candidates,
        wanted,
        |backend| backend.name(),
        |backend| backend.probe(gfx),
    )
    .map_err(|failure| match failure {
        Failure::Unknown { name, known } => SelectionError::UnknownRenderer { name, known },
        Failure::NoneWorks(passed) => SelectionError::NoRenderer(passed),
    })
    .map(|(index, renderer)| (candidates[index].backend.name(), renderer))
}

enum Failure {
    Unknown { name: String, known: String },
    NoneWorks(Vec<PassedOver>),
}

/// Probes the candidates in order and returns the first that works, with
/// its position. Each one that does not work is logged with its reason.
fn pick<B: ?Sized, T>(
    candidates: &[Candidate<B>],
    wanted: Option<&str>,
    name_of: impl Fn(&B) -> &'static str,
    probe: impl Fn(&B) -> Result<T, Unsupported>,
) -> Result<(usize, T), Failure> {
    if let Some(wanted) = wanted
        && !candidates.iter().any(|c| name_of(&c.backend) == wanted)
    {
        let known: Vec<_> = candidates.iter().map(|c| name_of(&c.backend)).collect();
        return Err(Failure::Unknown {
            name: wanted.to_owned(),
            known: known.join(", "),
        });
    }
    let mut passed_over = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        let name = name_of(&candidate.backend);
        if !candidate.is_tried(name, wanted) {
            continue;
        }
        match probe(&candidate.backend) {
            Ok(selected) => {
                tracing::info!(backend = name, "backend selected");
                return Ok((index, selected));
            }
            Err(unsupported) => {
                tracing::info!(backend = name, reason = %unsupported, "backend passed over");
                passed_over.push(PassedOver {
                    backend: name,
                    reason: unsupported.reason,
                });
            }
        }
    }
    Err(Failure::NoneWorks(passed_over))
}

#[cfg(test)]
mod tests {
    use seriousx_core::graphics_without_gpu;

    use super::*;

    #[test]
    fn the_error_lists_every_reason() {
        let error = SelectionError::NoRenderer(vec![
            PassedOver {
                backend: "one",
                reason: "first reason".to_owned(),
            },
            PassedOver {
                backend: "two",
                reason: "second reason".to_owned(),
            },
        ]);

        assert_eq!(
            error.to_string(),
            "no renderer works here; one: first reason; two: second reason"
        );
    }

    #[tokio::test]
    async fn an_unknown_decoder_name_is_refused_with_the_names() {
        let gfx = graphics_without_gpu().await;

        let refused = select_decoder(&gfx, Some("no-such-decoder")).err();

        let known = candidates::decoders()
            .iter()
            .map(|c| c.backend.name())
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(
            refused,
            Some(SelectionError::UnknownDecoder {
                name: "no-such-decoder".to_owned(),
                known
            })
        );
    }

    #[tokio::test]
    async fn an_unknown_renderer_name_is_refused_with_the_names() {
        let gfx = graphics_without_gpu().await;

        let refused = select_renderer(
            &gfx,
            Some("no-such-renderer"),
            PresentMode::default(),
            ScalingFilter::default(),
        )
        .err();

        assert!(matches!(
            refused,
            Some(SelectionError::UnknownRenderer { name, .. }) if name == "no-such-renderer"
        ));
    }

    #[cfg(feature = "test-pattern")]
    #[tokio::test]
    async fn the_test_pattern_is_taken_only_when_named() {
        let gfx = graphics_without_gpu().await;

        let unnamed = select_decoder(&gfx, None);
        let (name, _) = select_decoder(&gfx, Some("test-pattern")).expect("it works everywhere");

        // Without a name the test pattern is never taken: on the GPU-free
        // device the selection fails, or, where FFmpeg is installed, takes
        // FFmpeg's decoder, which needs no GPU.
        match unnamed {
            Ok((name, _)) => assert_ne!(name, "test-pattern"),
            Err(SelectionError::NoDecoder(passed)) => {
                assert!(passed.iter().all(|p| p.backend != "test-pattern"));
            }
            Err(other) => panic!("unexpected: {other:?}"),
        }
        assert_eq!(name, "test-pattern");
    }

    #[cfg(feature = "renderer-wgpu")]
    #[tokio::test]
    async fn without_a_window_no_renderer_works_and_the_reason_is_given() {
        let gfx = graphics_without_gpu().await;

        let refused =
            select_renderer(&gfx, None, PresentMode::default(), ScalingFilter::default()).err();

        assert_eq!(
            refused,
            Some(SelectionError::NoRenderer(vec![PassedOver {
                backend: "wgpu",
                reason: "the graphics context has no window surface".to_owned()
            }]))
        );
    }
}
