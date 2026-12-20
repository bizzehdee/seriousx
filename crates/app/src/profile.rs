//! Which settings a session applies while a title runs (#214): the
//! running game's profile, or the session's normal settings.

use seriousx_core::ScalingFilter;
use seriousx_input::{ButtonMaps, PadMap};

// The dashboard is not a game, so its settings are the normal ones even
// when the file names a profile for it.
use crate::{config::Profiles, window_title::DASHBOARD_ID as DASHBOARD};

/// The settings a profile can replace, as a session uses them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GameSettings {
    pub(crate) scaling_filter: ScalingFilter,
    pub(crate) button_maps: ButtonMaps,
    pub(crate) virtual_pad: PadMap,
}

/// The settings to apply while the title `running` runs: its profile in
/// `profiles`, or `normal` when it has none, is the dashboard, or nothing
/// runs yet. Gives whether they are a profile's.
pub(crate) fn wanted(
    profiles: &Profiles,
    running: Option<&str>,
    normal: &GameSettings,
) -> (GameSettings, bool) {
    match running
        .filter(|id| *id != DASHBOARD)
        .and_then(|id| profiles.get(id))
    {
        Some(profile) => (
            GameSettings {
                scaling_filter: profile.scaling_filter.unwrap_or_default().into(),
                button_maps: profile.button_maps.clone(),
                virtual_pad: profile.virtual_pad.clone(),
            },
            true,
        ),
        None => (normal.clone(), false),
    }
}

#[cfg(test)]
mod tests {
    use seriousx_input::{Button, ButtonMap};

    use super::*;
    use crate::config::{Profile, ScalingFilterSetting};

    fn profiles() -> Profiles {
        let mut swapped = ButtonMap::default();
        swapped.set(Button::X, Some(Button::Y));
        Profiles::from([
            (
                "6659117A".to_owned(),
                Profile {
                    scaling_filter: Some(ScalingFilterSetting::Lanczos3),
                    button_maps: ButtonMaps::from([("Pad".to_owned(), swapped)]),
                    virtual_pad: PadMap::default(),
                },
            ),
            (DASHBOARD.to_owned(), Profile::default()),
        ])
    }

    fn normal() -> GameSettings {
        GameSettings {
            scaling_filter: ScalingFilterSetting::Fsr1.into(),
            ..GameSettings::default()
        }
    }

    #[test]
    fn a_game_with_a_profile_gets_its_settings() {
        let (wanted, own) = wanted(&profiles(), Some("6659117A"), &normal());

        assert!(own);
        assert_eq!(wanted.scaling_filter, ScalingFilterSetting::Lanczos3.into());
        assert!(wanted.button_maps.contains_key("Pad"));
    }

    #[test]
    fn a_game_without_one_and_nothing_running_get_the_normal_settings() {
        assert_eq!(
            wanted(&profiles(), Some("12345678"), &normal()),
            (normal(), false)
        );
        assert_eq!(wanted(&profiles(), None, &normal()), (normal(), false));
    }

    #[test]
    fn the_dashboard_gets_the_normal_settings_even_with_a_profile() {
        assert_eq!(
            wanted(&profiles(), Some(DASHBOARD), &normal()),
            (normal(), false)
        );
    }

    #[test]
    fn a_profile_without_a_filter_uses_the_default_filter() {
        let profiles = Profiles::from([("6659117A".to_owned(), Profile::default())]);

        let (wanted, _) = wanted(&profiles, Some("6659117A"), &normal());

        assert_eq!(wanted.scaling_filter, ScalingFilter::default());
    }
}
