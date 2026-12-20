//! The level the client plays a session's sound at: the volume, the mute,
//! and the mute while the window does not have the focus (#215).

use crate::config::Volume;

/// The notice when the mute is switched on.
pub(crate) const MUTED: &str = "Sound muted";

/// The notice when the mute is switched off.
pub(crate) const UNMUTED: &str = "Sound on";

/// The gain for `volume`, silent when `muted` or `unfocused_muted`.
pub(crate) fn gain(volume: Volume, muted: bool, unfocused_muted: bool) -> f32 {
    if muted || unfocused_muted {
        0.0
    } else {
        volume.gain()
    }
}

/// What changed since the last frame.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct LevelChange {
    /// The gain to give the output, when it differs from the one given.
    pub(crate) gain: Option<f32>,
    /// The notice to show, when the mute was switched.
    pub(crate) notice: Option<&'static str>,
}

/// The session's sound level as the draw thread follows it, frame by
/// frame.
#[derive(Debug, Default)]
pub(crate) struct SoundLevel {
    pub(crate) volume: Volume,
    /// Whether the sound is muted while the window does not have the focus.
    pub(crate) mute_unfocused: bool,
    /// The gain last given to the output; none before the first.
    given: Option<f32>,
    /// The mute as last seen.
    muted: bool,
    /// Whether the lost focus muted the sound, as last seen.
    unfocused_muted: bool,
}

impl SoundLevel {
    /// Starts a session's sound: the mute off, and the gain not yet given
    /// to its new output.
    pub(crate) fn start(&mut self) {
        self.given = None;
        self.muted = false;
        self.unfocused_muted = false;
    }

    /// What to change now that the mute is `muted` and the window
    /// `unfocused` or not.
    pub(crate) fn follow(&mut self, muted: bool, unfocused: bool) -> LevelChange {
        let notice = (muted != self.muted).then(|| {
            self.muted = muted;
            tracing::info!(muted, "the sound's mute changed");
            if muted { MUTED } else { UNMUTED }
        });
        let unfocused_muted = self.mute_unfocused && unfocused;
        if unfocused_muted != self.unfocused_muted {
            self.unfocused_muted = unfocused_muted;
            tracing::info!(
                muted = unfocused_muted,
                "the window's focus changed the mute"
            );
        }
        let gain = gain(self.volume, muted, unfocused_muted);
        let changed = self.given != Some(gain);
        if changed {
            self.given = Some(gain);
        }
        LevelChange {
            gain: changed.then_some(gain),
            notice,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(percent: u8) -> Volume {
        Volume::new(percent).unwrap()
    }

    #[test]
    fn the_gain_is_the_volumes_unless_muted() {
        assert_eq!(gain(volume(100), false, false), 1.0);
        assert_eq!(gain(volume(50), false, false), 0.25);
        assert_eq!(gain(volume(0), false, false), 0.0);
        assert_eq!(gain(volume(80), true, false), 0.0);
        assert_eq!(gain(volume(80), false, true), 0.0);
    }

    #[test]
    fn the_first_frame_gives_the_gain_and_the_next_only_a_change() {
        let mut level = SoundLevel {
            volume: volume(50),
            ..SoundLevel::default()
        };

        assert_eq!(level.follow(false, false).gain, Some(0.25));
        assert_eq!(level.follow(false, false), LevelChange::default());
        level.volume = volume(100);
        assert_eq!(level.follow(false, false).gain, Some(1.0));
    }

    #[test]
    fn switching_the_mute_gives_silence_and_a_notice_each_way() {
        let mut level = SoundLevel::default();
        level.follow(false, false);

        assert_eq!(
            level.follow(true, false),
            LevelChange {
                gain: Some(0.0),
                notice: Some(MUTED),
            }
        );
        assert_eq!(
            level.follow(false, false),
            LevelChange {
                gain: Some(1.0),
                notice: Some(UNMUTED),
            }
        );
    }

    #[test]
    fn the_lost_focus_mutes_only_with_its_setting_and_without_a_notice() {
        let mut level = SoundLevel::default();
        level.follow(false, false);
        assert_eq!(level.follow(false, true), LevelChange::default());

        level.mute_unfocused = true;
        assert_eq!(
            level.follow(false, true),
            LevelChange {
                gain: Some(0.0),
                notice: None,
            }
        );
        assert_eq!(level.follow(false, false).gain, Some(1.0));
    }

    #[test]
    fn a_new_session_gives_its_output_the_gain_and_starts_unmuted() {
        let mut level = SoundLevel::default();
        level.follow(true, false);

        level.start();

        assert_eq!(level.follow(false, false).gain, Some(1.0));
    }
}
