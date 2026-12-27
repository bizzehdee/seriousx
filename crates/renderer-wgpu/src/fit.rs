use seriousx_core::ViewMode;

/// The part of a target that a picture covers, in pixels. A cropped picture
/// reaches beyond the target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Scales a picture to the target by `mode`, and centres it. What it leaves
/// of the target stays black.
pub fn fit(picture: (u32, u32), target: (u32, u32), mode: ViewMode) -> Viewport {
    let (picture_width, picture_height) = (picture.0 as f32, picture.1 as f32);
    let (target_width, target_height) = (target.0 as f32, target.1 as f32);
    // Whether the picture is wider for its height than the target.
    let wider = picture_width * target_height > target_width * picture_height;
    // A side that fills the target takes its size as it is: a scaled one can
    // come out a little short, and leave an edge undrawn.
    let as_wide = (target_width, picture_height * target_width / picture_width);
    let as_high = (
        picture_width * target_height / picture_height,
        target_height,
    );
    let (width, height) = match (mode, wider) {
        (ViewMode::Stretch, _) => (target_width, target_height),
        (ViewMode::Native, true) | (ViewMode::Crop, false) => as_wide,
        (ViewMode::Native, false) | (ViewMode::Crop, true) => as_high,
    };
    Viewport {
        x: (target_width - width) / 2.0,
        y: (target_height - height) / 2.0,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wider_target_has_bars_left_and_right() {
        assert_eq!(
            fit((1280, 720), (1920, 720), ViewMode::Native),
            Viewport {
                x: 320.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0
            }
        );
    }

    #[test]
    fn a_taller_target_has_bars_above_and_below() {
        assert_eq!(
            fit((1280, 720), (1280, 1000), ViewMode::Native),
            Viewport {
                x: 0.0,
                y: 140.0,
                width: 1280.0,
                height: 720.0
            }
        );
    }

    #[test]
    fn a_target_of_the_same_shape_is_filled_in_each_mode() {
        for mode in [ViewMode::Native, ViewMode::Stretch, ViewMode::Crop] {
            assert_eq!(
                fit((1280, 720), (2560, 1440), mode),
                Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: 2560.0,
                    height: 1440.0
                },
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_stretched_picture_covers_the_target_exactly() {
        for (width, height) in [(1920, 720), (1280, 1000)] {
            assert_eq!(
                fit((1280, 720), (width, height), ViewMode::Stretch),
                Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: width as f32,
                    height: height as f32
                }
            );
        }
    }

    #[test]
    fn a_cropped_picture_loses_as_much_at_both_sides() {
        assert_eq!(
            fit((1280, 720), (2560, 1080), ViewMode::Crop),
            Viewport {
                x: 0.0,
                y: -180.0,
                width: 2560.0,
                height: 1440.0
            }
        );
        assert_eq!(
            fit((1280, 720), (1280, 1440), ViewMode::Crop),
            Viewport {
                x: -640.0,
                y: 0.0,
                width: 2560.0,
                height: 1440.0
            }
        );
    }
}
