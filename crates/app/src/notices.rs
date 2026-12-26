//! What the desktop is told of (#258), as lines for its notifications. They
//! name games and friends, so none is logged.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use crate::{friends::Friend, text};

/// How often the friends are asked for while their tab does not show.
const FRIENDS_EVERY: Duration = Duration::from_secs(120);

/// The line for the install of `game`, which ended with it on the console or
/// not.
pub(crate) fn install_line(game: &str, installed: bool) -> String {
    if installed {
        text::notice_installed(game)
    } else {
        text::notice_not_installed(game)
    }
}

/// Which friends are known to be online.
#[derive(Debug, Default)]
pub(crate) struct FriendsOnline {
    /// None until the friends were had once, and after a time without them.
    online: Option<BTreeSet<String>>,
    /// When they were last asked for.
    asked_at: Option<Instant>,
}

impl FriendsOnline {
    /// Forgets who is online: whoever is when the friends are had next came
    /// at a time that is not known.
    pub(crate) fn forget(&mut self) {
        self.online = None;
    }

    /// The friends were asked for at `now`, for the tab or for this.
    pub(crate) fn asked(&mut self, now: Instant) {
        self.asked_at = Some(now);
    }

    /// When they are to be asked for while their tab does not show.
    pub(crate) fn next_due(&self, now: Instant) -> Instant {
        self.asked_at
            .and_then(|at| at.checked_add(FRIENDS_EVERY))
            .unwrap_or(now)
    }

    /// Takes the `friends`. Gives the line for those who came online since
    /// the last time, if any did.
    pub(crate) fn line(&mut self, friends: &[Friend]) -> Option<String> {
        let online: BTreeSet<String> = friends
            .iter()
            .filter(|friend| friend.online)
            .map(|friend| friend.gamertag.clone())
            .collect();
        let before = self.online.replace(online)?;
        let mut came = self
            .online
            .iter()
            .flatten()
            .filter(|name| !before.contains(*name));
        let first = came.next()?;
        Some(match came.count() {
            0 => text::notice_friend_online(first),
            others => text::notice_friends_online(first, others as u64),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friends(online: &[&str]) -> Vec<Friend> {
        ["Ann", "Bea", "Cid", "Dee"]
            .into_iter()
            .map(|name| Friend {
                gamertag: name.to_owned(),
                picture: None,
                online: online.contains(&name),
                game: None,
                doing: None,
                last_seen: None,
            })
            .collect()
    }

    #[test]
    fn a_friend_is_told_of_once_each_time_they_come_online() {
        let mut known = FriendsOnline::default();
        let mut line = |online: &[&str]| known.line(&friends(online));
        assert_eq!(line(&["Ann"]), None, "online before the client started");
        assert_eq!(line(&["Ann"]), None);
        assert_eq!(line(&["Ann", "Bea"]).as_deref(), Some("Bea is online"));
        assert_eq!(line(&["Ann", "Bea"]), None);
        assert_eq!(line(&["Bea"]), None, "one left");
        assert_eq!(
            line(&["Ann", "Bea", "Cid"]).as_deref(),
            Some("Ann and 1 other friend are online")
        );
        assert_eq!(line(&[]), None);
        assert_eq!(
            line(&["Ann", "Bea", "Cid"]).as_deref(),
            Some("Ann and 2 other friends are online")
        );
        known.forget();
        assert_eq!(known.line(&friends(&["Dee"])), None, "after a session");
    }

    #[test]
    fn the_friends_are_asked_for_every_two_minutes_at_most() {
        let now = Instant::now();
        let mut known = FriendsOnline::default();
        assert_eq!(known.next_due(now), now);
        known.asked(now);
        let next = known.next_due(now + Duration::from_secs(5));
        assert_eq!(next, now + FRIENDS_EVERY);
    }
}
