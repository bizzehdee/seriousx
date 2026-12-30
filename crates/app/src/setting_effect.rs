//! When each setting takes effect once saved: at once, from the next
//! session, or from the next start of the client (#163). The settings
//! window in a session marks those that wait.

use seriousx_core::PresentMode;
use seriousx_input::ButtonMaps;

use crate::{config_edit::Settings, settings_screen::InputPick, text};

/// When a saved setting takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    AtOnce,
    /// From the next session: a session reads it when it starts.
    NextSession,
    /// From the next start of the client: it is used once, when the window
    /// opens or the client signs in.
    NextStart,
}

/// One setting of [`Settings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Setting {
    InputDevice,
    Decoder,
    Renderer,
    PresentMode,
    MaxResolution,
    ScalingFilter,
    /// How the picture is placed in the window (#269).
    ViewMode,
    AudioCatchUp,
    ReceiveBuffer,
    /// The region of the cloud servers (#238).
    CloudRegion,
    /// How the library shows the cloud's games (#246).
    CloudGames,
    /// The country of the store's prices (#291).
    StoreCountry,
    RecordingsFolder,
    Keys,
    ButtonMaps,
    SessionStart,
    VirtualPad,
    /// The relay to OBS and its port (#206).
    Relay,
    /// The instant replay and its length (#207).
    Replay,
    /// The folder screenshots go to (#208).
    ScreenshotsFolder,
    /// The end-session combination (#210).
    EndCombination,
    /// How long it is held (#239).
    EndHold,
    /// Turning the console off after a session the user ended (#211).
    TurnOffAfter,
    /// The volume (#215).
    Volume,
    /// Muting while the window is not focused (#215).
    MuteUnfocused,
    /// The poor connection warning (#216).
    ConnectionWarning,
    /// The notice of an unlocked achievement (#260).
    AchievementNotice,
    /// The notification when an install ends (#258).
    NotifyInstalls,
    /// The notification when a friend comes online (#258).
    NotifyFriends,
    /// The check for a newer release (#218).
    CheckReleases,
    /// The window's language (#243).
    Language,
    /// The settings of each game (#214).
    Profiles,
}

impl Setting {
    pub(crate) fn effect(self) -> Effect {
        match self {
            Self::ScalingFilter
            | Self::ViewMode
            | Self::AudioCatchUp
            | Self::RecordingsFolder
            | Self::Keys
            | Self::ScreenshotsFolder
            | Self::Volume
            | Self::MuteUnfocused
            | Self::ConnectionWarning
            | Self::AchievementNotice
            | Self::NotifyInstalls
            | Self::NotifyFriends
            | Self::CheckReleases
            | Self::Language
            | Self::CloudGames
            | Self::StoreCountry
            // A game's profile applies at once in a session.
            | Self::Profiles
            // Read when a session ends, after a save in it has applied.
            | Self::TurnOffAfter => Effect::AtOnce,
            Self::InputDevice
            | Self::ReceiveBuffer
            | Self::MaxResolution
            | Self::CloudRegion
            | Self::ButtonMaps
            | Self::VirtualPad
            | Self::Relay
            | Self::Replay
            | Self::EndCombination
            | Self::EndHold => Effect::NextSession,
            // The picker starts a session by itself only before the first.
            Self::Decoder
            | Self::Renderer
            | Self::PresentMode
            | Self::SessionStart => Effect::NextStart,
        }
    }
}

impl Effect {
    /// The note beside a setting that waits; none for one that applies at
    /// once.
    pub(crate) fn note(self) -> Option<&'static str> {
        match self {
            Self::AtOnce => None,
            Self::NextSession => Some(text::settings_next_session()),
            Self::NextStart => Some(text::settings_next_start()),
        }
    }
}

/// The settings in which `draft` differs from `running`, the settings the
/// client runs with. A stored default is the same as no stored value.
pub(crate) fn changed(draft: &Settings, running: &Settings) -> Vec<Setting> {
    // No `..`: a new setting fails to build here until it is placed.
    let Settings {
        input_device,
        decoder,
        renderer,
        present_mode,
        max_resolution,
        scaling_filter,
        view_mode,
        audio_catch_up,
        receive_buffer,
        cloud_region,
        cloud_games,
        store_country,
        recordings_folder,
        keys,
        button_maps,
        session_start,
        virtual_pad,
        relay,
        relay_port,
        replay,
        replay_seconds,
        screenshots_folder,
        end_combination,
        end_hold,
        turn_off_after,
        volume,
        mute_unfocused,
        connection_warning_off,
        achievement_notice,
        notify_installs_off,
        notify_friends,
        check_releases,
        language,
        profiles,
    } = draft;
    let Settings {
        input_device: running_input_device,
        decoder: running_decoder,
        renderer: running_renderer,
        present_mode: running_present_mode,
        max_resolution: running_max_resolution,
        scaling_filter: running_scaling_filter,
        view_mode: running_view_mode,
        audio_catch_up: running_audio_catch_up,
        receive_buffer: running_receive_buffer,
        cloud_region: running_cloud_region,
        cloud_games: running_cloud_games,
        store_country: running_store_country,
        recordings_folder: running_recordings_folder,
        keys: running_keys,
        button_maps: running_button_maps,
        session_start: running_session_start,
        virtual_pad: running_virtual_pad,
        relay: running_relay,
        relay_port: running_relay_port,
        replay: running_replay,
        replay_seconds: running_replay_seconds,
        screenshots_folder: running_screenshots_folder,
        end_combination: running_end_combination,
        end_hold: running_end_hold,
        turn_off_after: running_turn_off_after,
        volume: running_volume,
        mute_unfocused: running_mute_unfocused,
        connection_warning_off: running_connection_warning_off,
        achievement_notice: running_achievement_notice,
        notify_installs_off: running_notify_installs_off,
        notify_friends: running_notify_friends,
        check_releases: running_check_releases,
        language: running_language,
        profiles: running_profiles,
    } = running;
    let present = |mode: &Option<_>| mode.map(PresentMode::from).unwrap_or_default();
    [
        (
            Setting::InputDevice,
            InputPick::of(input_device.as_deref())
                != InputPick::of(running_input_device.as_deref()),
        ),
        (Setting::Decoder, decoder != running_decoder),
        (Setting::Renderer, renderer != running_renderer),
        (
            Setting::PresentMode,
            present(present_mode) != present(running_present_mode),
        ),
        (
            Setting::MaxResolution,
            max_resolution.unwrap_or_default() != running_max_resolution.unwrap_or_default(),
        ),
        (
            Setting::ScalingFilter,
            scaling_filter.unwrap_or_default() != running_scaling_filter.unwrap_or_default(),
        ),
        (
            Setting::ViewMode,
            view_mode.unwrap_or_default() != running_view_mode.unwrap_or_default(),
        ),
        (
            Setting::AudioCatchUp,
            audio_catch_up.unwrap_or_default() != running_audio_catch_up.unwrap_or_default(),
        ),
        (
            Setting::ReceiveBuffer,
            receive_buffer.unwrap_or_default() != running_receive_buffer.unwrap_or_default(),
        ),
        (Setting::CloudRegion, cloud_region != running_cloud_region),
        (Setting::CloudGames, cloud_games != running_cloud_games),
        (
            Setting::StoreCountry,
            store_country != running_store_country,
        ),
        (
            Setting::RecordingsFolder,
            recordings_folder != running_recordings_folder,
        ),
        (Setting::Keys, keys != running_keys),
        (
            Setting::ButtonMaps,
            changed_maps(button_maps) != changed_maps(running_button_maps),
        ),
        (
            Setting::SessionStart,
            session_start.unwrap_or_default() != running_session_start.unwrap_or_default(),
        ),
        (Setting::VirtualPad, virtual_pad != running_virtual_pad),
        (
            Setting::Relay,
            relay != running_relay
                || relay_port.unwrap_or_default() != running_relay_port.unwrap_or_default(),
        ),
        (
            Setting::Replay,
            replay != running_replay
                || replay_seconds.unwrap_or_default() != running_replay_seconds.unwrap_or_default(),
        ),
        (
            Setting::ScreenshotsFolder,
            screenshots_folder != running_screenshots_folder,
        ),
        (
            Setting::EndCombination,
            end_combination.unwrap_or_default() != running_end_combination.unwrap_or_default(),
        ),
        (
            Setting::EndHold,
            end_hold.unwrap_or_default() != running_end_hold.unwrap_or_default(),
        ),
        (
            Setting::TurnOffAfter,
            turn_off_after != running_turn_off_after,
        ),
        (
            Setting::Volume,
            volume.unwrap_or_default() != running_volume.unwrap_or_default(),
        ),
        (
            Setting::MuteUnfocused,
            mute_unfocused != running_mute_unfocused,
        ),
        (
            Setting::ConnectionWarning,
            connection_warning_off != running_connection_warning_off,
        ),
        (
            Setting::AchievementNotice,
            achievement_notice != running_achievement_notice,
        ),
        (
            Setting::NotifyInstalls,
            notify_installs_off != running_notify_installs_off,
        ),
        (
            Setting::NotifyFriends,
            notify_friends != running_notify_friends,
        ),
        (
            Setting::CheckReleases,
            check_releases != running_check_releases,
        ),
        (Setting::Language, language != running_language),
        (Setting::Profiles, profiles != running_profiles),
    ]
    .into_iter()
    .filter_map(|(setting, differs)| differs.then_some(setting))
    .collect()
}

/// The settings in which `draft` waits: those it changes from `running`
/// that do not apply at once.
pub(crate) fn waiting(draft: &Settings, running: &Settings) -> Vec<Setting> {
    changed(draft, running)
        .into_iter()
        .filter(|setting| setting.effect() != Effect::AtOnce)
        .collect()
}

/// The settings the client runs with once `saved` applies, at the end of a
/// session or on a save from the picker: `saved`, but with the settings of
/// the next start still at `running`'s.
pub(crate) fn applied(running: &Settings, saved: &Settings) -> Settings {
    // No `..`: a new setting fails to build here until it is placed.
    let Settings {
        input_device,
        decoder: _,
        renderer: _,
        present_mode: _,
        max_resolution,
        scaling_filter,
        view_mode,
        audio_catch_up,
        receive_buffer,
        cloud_region,
        cloud_games,
        store_country,
        recordings_folder,
        keys,
        button_maps,
        session_start: _,
        virtual_pad,
        relay,
        relay_port,
        replay,
        replay_seconds,
        screenshots_folder,
        end_combination,
        end_hold,
        turn_off_after,
        volume,
        mute_unfocused,
        connection_warning_off,
        achievement_notice,
        notify_installs_off,
        notify_friends,
        check_releases,
        language,
        profiles,
    } = saved.clone();
    Settings {
        input_device,
        decoder: running.decoder.clone(),
        renderer: running.renderer.clone(),
        present_mode: running.present_mode,
        max_resolution,
        scaling_filter,
        view_mode,
        audio_catch_up,
        receive_buffer,
        cloud_region,
        cloud_games,
        store_country,
        recordings_folder,
        keys,
        button_maps,
        session_start: running.session_start,
        virtual_pad,
        relay,
        relay_port,
        replay,
        replay_seconds,
        screenshots_folder,
        end_combination,
        end_hold,
        turn_off_after,
        volume,
        mute_unfocused,
        connection_warning_off,
        achievement_notice,
        notify_installs_off,
        notify_friends,
        check_releases,
        language,
        profiles,
    }
}

/// The mappings that differ from the default.
fn changed_maps(maps: &ButtonMaps) -> ButtonMaps {
    maps.iter()
        .filter(|(_, map)| !map.is_default())
        .map(|(name, map)| (name.clone(), *map))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use seriousx_input::{Button, ButtonMap};
    use seriousx_transport::ReceiveBuffer;

    use super::*;
    use crate::{
        config::{
            CatchUpSetting, EndCombination, EndHold, PresentModeSetting, Profile, Profiles,
            RelayPort, ReplaySeconds, ResolutionSetting, ScalingFilterSetting, SessionStart,
            ViewModeSetting, Volume,
        },
        key_bindings::{Binding, ClientAction},
        text::Language,
    };

    /// Each setting, and settings that differ from the default in it alone.
    fn each_changed() -> Vec<(Setting, Settings)> {
        let base = Settings::default();
        let mut keys = base.keys;
        keys.set(
            ClientAction::ShowOverlay,
            Binding::try_from("F4".to_owned()).expect("a key"),
        );
        let mut map = ButtonMap::default();
        map.set(Button::A, Some(Button::B));
        vec![
            (
                Setting::InputDevice,
                Settings {
                    input_device: Some("Pad".to_owned()),
                    ..base.clone()
                },
            ),
            (
                Setting::Decoder,
                Settings {
                    decoder: Some("ffmpeg".to_owned()),
                    ..base.clone()
                },
            ),
            (
                Setting::Renderer,
                Settings {
                    renderer: Some("wgpu".to_owned()),
                    ..base.clone()
                },
            ),
            (
                Setting::PresentMode,
                Settings {
                    present_mode: Some(PresentModeSetting::Immediate),
                    ..base.clone()
                },
            ),
            (
                Setting::MaxResolution,
                Settings {
                    max_resolution: Some(ResolutionSetting::Reduced),
                    ..base.clone()
                },
            ),
            (
                Setting::ScalingFilter,
                Settings {
                    scaling_filter: Some(ScalingFilterSetting::Lanczos3),
                    ..base.clone()
                },
            ),
            (
                Setting::ViewMode,
                Settings {
                    view_mode: Some(ViewModeSetting::Stretch),
                    ..base.clone()
                },
            ),
            (
                Setting::AudioCatchUp,
                Settings {
                    audio_catch_up: Some(CatchUpSetting::SpeedUp),
                    ..base.clone()
                },
            ),
            (
                Setting::ReceiveBuffer,
                Settings {
                    receive_buffer: ReceiveBuffer::from_kib(4096),
                    ..base.clone()
                },
            ),
            (
                Setting::CloudRegion,
                Settings {
                    cloud_region: crate::config::CloudRegion::new("RegionOne").unwrap(),
                    ..base.clone()
                },
            ),
            (
                Setting::CloudGames,
                Settings {
                    cloud_games: crate::config::CloudGames::Hide,
                    ..base.clone()
                },
            ),
            (
                Setting::StoreCountry,
                Settings {
                    store_country: crate::store_country::StoreCountry::of_code("GB"),
                    ..base.clone()
                },
            ),
            (
                Setting::RecordingsFolder,
                Settings {
                    recordings_folder: Some(PathBuf::from("/videos")),
                    ..base.clone()
                },
            ),
            (
                Setting::Keys,
                Settings {
                    keys,
                    ..base.clone()
                },
            ),
            (
                Setting::ButtonMaps,
                Settings {
                    button_maps: [("Pad".to_owned(), map)].into(),
                    ..base.clone()
                },
            ),
            (
                Setting::SessionStart,
                Settings {
                    session_start: Some(SessionStart::LastConsole),
                    ..base.clone()
                },
            ),
            (
                Setting::VirtualPad,
                Settings {
                    virtual_pad: {
                        let mut pad = seriousx_input::PadMap::default();
                        pad.set_sensitivity(2.0);
                        pad
                    },
                    ..base.clone()
                },
            ),
            (
                Setting::Relay,
                Settings {
                    relay: true,
                    ..base.clone()
                },
            ),
            (
                Setting::Replay,
                Settings {
                    replay_seconds: ReplaySeconds::new(60),
                    ..base.clone()
                },
            ),
            (
                Setting::ScreenshotsFolder,
                Settings {
                    screenshots_folder: Some(PathBuf::from("/pictures")),
                    ..base.clone()
                },
            ),
            (
                Setting::EndCombination,
                Settings {
                    end_combination: EndCombination::new(&[Button::A, Button::B]).ok(),
                    ..base.clone()
                },
            ),
            (
                Setting::EndHold,
                Settings {
                    end_hold: EndHold::new(5),
                    ..base.clone()
                },
            ),
            (
                Setting::TurnOffAfter,
                Settings {
                    turn_off_after: true,
                    ..base.clone()
                },
            ),
            (
                Setting::Volume,
                Settings {
                    volume: Volume::new(30),
                    ..base.clone()
                },
            ),
            (
                Setting::MuteUnfocused,
                Settings {
                    mute_unfocused: true,
                    ..base.clone()
                },
            ),
            (
                Setting::ConnectionWarning,
                Settings {
                    connection_warning_off: true,
                    ..base.clone()
                },
            ),
            (
                Setting::AchievementNotice,
                Settings {
                    achievement_notice: true,
                    ..base.clone()
                },
            ),
            (
                Setting::NotifyInstalls,
                Settings {
                    notify_installs_off: true,
                    ..base.clone()
                },
            ),
            (
                Setting::NotifyFriends,
                Settings {
                    notify_friends: true,
                    ..base.clone()
                },
            ),
            (
                Setting::CheckReleases,
                Settings {
                    check_releases: Some(true),
                    ..base.clone()
                },
            ),
            (
                Setting::Language,
                Settings {
                    language: Some(Language::ENGLISH),
                    ..base.clone()
                },
            ),
            (
                Setting::Profiles,
                Settings {
                    profiles: Profiles::from([("66591171".to_owned(), Profile::default())]),
                    ..base
                },
            ),
        ]
    }

    #[test]
    fn each_setting_takes_effect_as_its_kind_says() {
        let effects: Vec<(Setting, Effect)> = each_changed()
            .into_iter()
            .map(|(setting, _)| (setting, setting.effect()))
            .collect();

        assert_eq!(
            effects,
            [
                (Setting::InputDevice, Effect::NextSession),
                (Setting::Decoder, Effect::NextStart),
                (Setting::Renderer, Effect::NextStart),
                (Setting::PresentMode, Effect::NextStart),
                (Setting::MaxResolution, Effect::NextSession),
                (Setting::ScalingFilter, Effect::AtOnce),
                (Setting::ViewMode, Effect::AtOnce),
                (Setting::AudioCatchUp, Effect::AtOnce),
                (Setting::ReceiveBuffer, Effect::NextSession),
                (Setting::CloudRegion, Effect::NextSession),
                (Setting::CloudGames, Effect::AtOnce),
                (Setting::StoreCountry, Effect::AtOnce),
                (Setting::RecordingsFolder, Effect::AtOnce),
                (Setting::Keys, Effect::AtOnce),
                (Setting::ButtonMaps, Effect::NextSession),
                (Setting::SessionStart, Effect::NextStart),
                (Setting::VirtualPad, Effect::NextSession),
                (Setting::Relay, Effect::NextSession),
                (Setting::Replay, Effect::NextSession),
                (Setting::ScreenshotsFolder, Effect::AtOnce),
                (Setting::EndCombination, Effect::NextSession),
                (Setting::EndHold, Effect::NextSession),
                (Setting::TurnOffAfter, Effect::AtOnce),
                (Setting::Volume, Effect::AtOnce),
                (Setting::MuteUnfocused, Effect::AtOnce),
                (Setting::ConnectionWarning, Effect::AtOnce),
                (Setting::AchievementNotice, Effect::AtOnce),
                (Setting::NotifyInstalls, Effect::AtOnce),
                (Setting::NotifyFriends, Effect::AtOnce),
                (Setting::CheckReleases, Effect::AtOnce),
                (Setting::Language, Effect::AtOnce),
                (Setting::Profiles, Effect::AtOnce),
            ]
        );
    }

    #[test]
    fn each_setting_changed_alone_is_found_and_waits_as_its_effect_says() {
        let running = Settings::default();
        for (setting, draft) in each_changed() {
            assert_eq!(changed(&draft, &running), [setting], "{setting:?}");
            let waits = setting.effect() != Effect::AtOnce;
            assert_eq!(
                waiting(&draft, &running),
                if waits { vec![setting] } else { vec![] },
                "{setting:?}"
            );
        }
    }

    #[test]
    fn a_stored_default_is_the_same_as_none() {
        let defaults = Settings {
            present_mode: Some(PresentModeSetting::NoTearing),
            max_resolution: Some(ResolutionSetting::Full),
            scaling_filter: Some(ScalingFilterSetting::default()),
            view_mode: Some(ViewModeSetting::default()),
            audio_catch_up: Some(CatchUpSetting::default()),
            receive_buffer: Some(ReceiveBuffer::default()),
            session_start: Some(SessionStart::default()),
            button_maps: [("Pad".to_owned(), ButtonMap::default())].into(),
            relay_port: Some(RelayPort::default()),
            replay_seconds: Some(ReplaySeconds::default()),
            end_hold: Some(EndHold::default()),
            ..Settings::default()
        };

        assert_eq!(changed(&defaults, &Settings::default()), []);
    }

    #[test]
    fn applying_a_save_keeps_the_settings_of_the_next_start() {
        let running = Settings::default();
        for (setting, saved) in each_changed() {
            let applied = applied(&running, &saved);

            let expected = if setting.effect() == Effect::NextStart {
                running.clone()
            } else {
                saved
            };
            assert_eq!(applied, expected, "{setting:?}");
        }
    }
}
