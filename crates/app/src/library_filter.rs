//! Which games "My library" shows and in what order (#247).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game_details::{GameDetails, Genre, Players};

/// The order of the games.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Order {
    /// The installed games, last played first, then the cloud's.
    #[default]
    Default,
    AToZ,
    ZToA,
}

impl Order {
    /// Every value, in the order the list shows them.
    pub(crate) const ALL: [Self; 3] = [Self::Default, Self::AToZ, Self::ZToA];

    /// Puts `games`, each with the name that `name` gives, in this order;
    /// they come in the default one.
    pub(crate) fn sort<T>(self, games: &mut [T], name: impl Fn(&T) -> &str) {
        if self == Self::Default {
            return;
        }
        games.sort_by_cached_key(|game| sort_key(name(game)));
        if self == Self::ZToA {
            games.reverse();
        }
    }
}

/// `name` as it is compared: small letters without accents, digits and
/// spaces.
pub(crate) fn sort_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .filter(|letter| letter.is_alphanumeric() || *letter == ' ')
        .map(without_accent)
        .collect::<String>()
        .trim_start()
        .to_owned()
}

/// The plain letter of `letter`, a small one of the languages of western
/// Europe; any other letter as it is.
fn without_accent(letter: char) -> char {
    match letter {
        'à'..='å' | 'ā' => 'a',
        'ç' | 'č' => 'c',
        'è'..='ë' | 'ē' => 'e',
        'ì'..='ï' | 'ī' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ø' | 'ō' => 'o',
        'š' => 's',
        'ù'..='ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' => 'z',
        letter => letter,
    }
}

/// What a game has to be to show. An empty filter shows every game.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Filter {
    /// Only the installed games, or only the others.
    pub(crate) installed: Option<bool>,
    /// Only the games that can be played in the cloud, or only the others.
    pub(crate) cloud: Option<bool>,
    /// Only the games made for the Xbox Series X and S.
    pub(crate) optimised: bool,
    /// Only the games that play on an Xbox One.
    pub(crate) xbox_one: bool,
    /// Only the games of any of these genres, when there are any.
    pub(crate) genres: BTreeSet<Genre>,
    /// Only the games played in any of these ways, when there are any.
    pub(crate) players: BTreeSet<Players>,
}

impl Filter {
    /// How many of the filter's parts are on.
    pub(crate) fn count(&self) -> usize {
        [
            self.installed.is_some(),
            self.cloud.is_some(),
            self.optimised,
            self.xbox_one,
            !self.genres.is_empty(),
            !self.players.is_empty(),
        ]
        .into_iter()
        .filter(|on| *on)
        .count()
    }

    /// Whether a game shows. `details` is none for a game that the
    /// catalogue does not know, which a filter on a detail leaves out.
    pub(crate) fn matches(
        &self,
        installed: bool,
        cloud: bool,
        details: Option<&GameDetails>,
    ) -> bool {
        let has = |test: &dyn Fn(&GameDetails) -> bool| details.is_some_and(test);
        self.installed.is_none_or(|wanted| wanted == installed)
            && self.cloud.is_none_or(|wanted| wanted == cloud)
            && (!self.optimised || has(&|details| details.optimised))
            && (!self.xbox_one || has(&|details| details.xbox_one))
            && (self.genres.is_empty()
                || has(&|details| {
                    details
                        .genres
                        .iter()
                        .any(|genre| self.genres.contains(genre))
                }))
            && (self.players.is_empty()
                || has(&|details| details.players.iter().any(|way| self.players.contains(way))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_ordered_without_case_accents_and_signs() {
        let order = |order: Order| {
            let mut names = vec![
                "zebra",
                "Éclair",
                "\u{2018}Apple\u{2019} Farm",
                "Echo",
                "7 Days",
            ];
            order.sort(&mut names, |name| name);
            names
        };
        assert_eq!(order(Order::Default)[0], "zebra");
        let sorted = [
            "7 Days",
            "\u{2018}Apple\u{2019} Farm",
            "Echo",
            "Éclair",
            "zebra",
        ];
        assert_eq!(order(Order::AToZ), sorted);
        assert_eq!(
            order(Order::ZToA),
            sorted.into_iter().rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_game_has_to_match_every_part_and_any_choice_within_one() {
        let details = GameDetails {
            genres: vec![Genre::Shooter, Genre::Classics],
            players: vec![Players::OnlineCoop],
            optimised: true,
            xbox_one: false,
            title_id: None,
        };
        let matches = |filter: &Filter| filter.matches(true, false, Some(&details));
        let mut filter = Filter::default();
        assert_eq!(filter.count(), 0);
        assert!(matches(&filter));

        filter.genres = [Genre::Sports, Genre::Shooter].into();
        assert!(matches(&filter), "any genre");
        filter.players = [Players::Single, Players::OnlineCoop].into();
        filter.optimised = true;
        filter.installed = Some(true);
        filter.cloud = Some(false);
        assert_eq!(filter.count(), 5);
        assert!(matches(&filter), "and all together");
        for other in [
            Filter {
                genres: [Genre::Sports].into(),
                ..filter.clone()
            },
            Filter {
                players: [Players::Single].into(),
                ..filter.clone()
            },
            Filter {
                xbox_one: true,
                ..filter.clone()
            },
            Filter {
                installed: Some(false),
                ..filter.clone()
            },
            Filter {
                cloud: Some(true),
                ..filter.clone()
            },
        ] {
            assert!(!matches(&other), "{other:?}");
        }
    }

    #[test]
    fn a_game_without_details_is_left_out_only_by_a_filter_on_them() {
        let unknown = |filter: Filter| filter.matches(true, true, None);
        assert!(unknown(Filter {
            installed: Some(true),
            cloud: Some(true),
            ..Filter::default()
        }));
        assert!(!unknown(Filter {
            xbox_one: true,
            ..Filter::default()
        }));
        assert!(!unknown(Filter {
            genres: [Genre::Other].into(),
            ..Filter::default()
        }));
    }
}
