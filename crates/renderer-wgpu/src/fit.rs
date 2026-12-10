/// The part of a target that a picture covers, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Scales a picture to the largest size that fits the target with its shape
/// kept, and centres it. The rest of the target stays black.
pub fn fit(picture: (u32, u32), target: (u32, u32)) -> Viewport {
    let (picture_width, picture_height) = (picture.0 as f32, picture.1 as f32);
    let (target_width, target_height) = (target.0 as f32, target.1 as f32);
    let scale = (target_width / picture_width).min(target_height / picture_height);
    let width = picture_width * scale;
    let height = picture_height * scale;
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
            fit((1280, 720), (1920, 720)),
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
            fit((1280, 720), (1280, 1000)),
            Viewport {
                x: 0.0,
                y: 140.0,
                width: 1280.0,
                height: 720.0
            }
        );
    }

    #[test]
    fn a_target_of_the_same_shape_is_filled() {
        assert_eq!(
            fit((1280, 720), (2560, 1440)),
            Viewport {
                x: 0.0,
                y: 0.0,
                width: 2560.0,
                height: 1440.0
            }
        );
    }
}
