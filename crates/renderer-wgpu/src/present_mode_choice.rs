use seriousx_core::PresentMode;

/// The mode that the driver will use for `wanted`, from the modes it offers.
/// A mode that the driver lacks gives way to `Fifo`, which every driver has.
/// The flag is true when that happened.
pub(crate) fn choose(
    wanted: PresentMode,
    offered: &[wgpu::PresentMode],
) -> (wgpu::PresentMode, bool) {
    let has = |mode| offered.contains(&mode);
    match wanted {
        PresentMode::NoTearing if has(wgpu::PresentMode::Mailbox) => {
            (wgpu::PresentMode::Mailbox, false)
        }
        PresentMode::NoTearing | PresentMode::Vsync => (wgpu::PresentMode::Fifo, false),
        PresentMode::Mailbox if has(wgpu::PresentMode::Mailbox) => {
            (wgpu::PresentMode::Mailbox, false)
        }
        PresentMode::Immediate if has(wgpu::PresentMode::Immediate) => {
            (wgpu::PresentMode::Immediate, false)
        }
        PresentMode::Mailbox | PresentMode::Immediate => (wgpu::PresentMode::Fifo, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [wgpu::PresentMode; 3] = [
        wgpu::PresentMode::Fifo,
        wgpu::PresentMode::Mailbox,
        wgpu::PresentMode::Immediate,
    ];
    const FIFO_ONLY: [wgpu::PresentMode; 1] = [wgpu::PresentMode::Fifo];

    #[test]
    fn each_mode_is_used_where_the_driver_has_it() {
        assert_eq!(
            choose(PresentMode::NoTearing, &ALL),
            (wgpu::PresentMode::Mailbox, false)
        );
        assert_eq!(
            choose(PresentMode::Vsync, &ALL),
            (wgpu::PresentMode::Fifo, false)
        );
        assert_eq!(
            choose(PresentMode::Mailbox, &ALL),
            (wgpu::PresentMode::Mailbox, false)
        );
        assert_eq!(
            choose(PresentMode::Immediate, &ALL),
            (wgpu::PresentMode::Immediate, false)
        );
    }

    #[test]
    fn no_tearing_without_mailbox_is_vsync_and_no_fallback() {
        assert_eq!(
            choose(PresentMode::NoTearing, &FIFO_ONLY),
            (wgpu::PresentMode::Fifo, false)
        );
    }

    #[test]
    fn a_mode_the_driver_lacks_falls_back_to_vsync() {
        assert_eq!(
            choose(PresentMode::Mailbox, &FIFO_ONLY),
            (wgpu::PresentMode::Fifo, true)
        );
        assert_eq!(
            choose(PresentMode::Immediate, &FIFO_ONLY),
            (wgpu::PresentMode::Fifo, true)
        );
    }
}
