// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Choosing games by their tags, as the Lichess database writes them.
//!
//! Every check reads tags only (and the result after the moves), so a game
//! is turned down before any of its moves are played out. A tag a check
//! needs (`Result`, `Termination`, `Event`, `WhiteElo`, `BlackElo`,
//! `TimeControl`) that is missing or cannot be read turns the game down
//! too: a filter never guesses. A game without a `Variant` tag is standard
//! chess, as Lichess writes it.

use std::fmt;

use crate::games::Game;
use crate::pgn::GameResult;

/// A game's speed, as Lichess names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    /// Under 30 seconds of estimated game time.
    UltraBullet,
    /// Under 3 minutes.
    Bullet,
    /// Under 8 minutes.
    Blitz,
    /// Under 25 minutes.
    Rapid,
    /// 25 minutes or more.
    Classical,
    /// No clock (`TimeControl` `-`): days per move.
    Correspondence,
}

impl Speed {
    /// Every speed, fastest first.
    pub const ALL: [Speed; 6] = [
        Speed::UltraBullet,
        Speed::Bullet,
        Speed::Blitz,
        Speed::Rapid,
        Speed::Classical,
        Speed::Correspondence,
    ];

    /// The speed of a `TimeControl` tag, `base+increment` in seconds or `-`,
    /// by Lichess's rule: the estimated time of a game is the base time
    /// plus 40 times the increment.
    #[must_use]
    pub fn of_time_control(tag: &str) -> Option<Speed> {
        if tag == "-" {
            return Some(Speed::Correspondence);
        }
        let (base, increment) = tag.split_once('+')?;
        let seconds = |text: &str| {
            (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
                .then(|| text.parse::<u64>().ok())
                .flatten()
        };
        let estimate = seconds(base)?.checked_add(seconds(increment)?.checked_mul(40)?)?;
        Some(match estimate {
            0..30 => Speed::UltraBullet,
            30..180 => Speed::Bullet,
            180..480 => Speed::Blitz,
            480..1500 => Speed::Rapid,
            _ => Speed::Classical,
        })
    }

    /// The speed's name as written on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Speed::UltraBullet => "ultrabullet",
            Speed::Bullet => "bullet",
            Speed::Blitz => "blitz",
            Speed::Rapid => "rapid",
            Speed::Classical => "classical",
            Speed::Correspondence => "correspondence",
        }
    }

    /// The speed with this name, if there is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Speed> {
        Speed::ALL.into_iter().find(|speed| speed.name() == name)
    }
}

/// Why a game was turned down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rejection {
    /// Not standard chess (a `Variant` other than `Standard`).
    Variant,
    /// From a set-up position (`SetUp` or `FEN`).
    SetUp,
    /// Unfinished (`*`), or no result at all.
    Unfinished,
    /// The result after the moves is not the `Result` tag's.
    ResultMismatch,
    /// Abandoned, a rules infraction, or not ended: anything but a normal
    /// end or a loss on time.
    Termination,
    /// Not rated (its `Event` does not start with `Rated `).
    Unrated,
    /// A player rated below the minimum, or a rating that is missing or
    /// cannot be read.
    Rating,
    /// A speed not asked for, or a time control that cannot be read.
    Speed,
    /// A player with the title `BOT`.
    Bot,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Rejection::Variant => "variant",
            Rejection::SetUp => "set-up position",
            Rejection::Unfinished => "unfinished",
            Rejection::ResultMismatch => "result mismatch",
            Rejection::Termination => "termination",
            Rejection::Unrated => "unrated",
            Rejection::Rating => "rating",
            Rejection::Speed => "speed",
            Rejection::Bot => "bot",
        })
    }
}

/// Which games to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// Both players rated at least this much.
    pub min_elo: u32,
    /// The speeds kept.
    pub speeds: Vec<Speed>,
    /// Keep games with a player titled `BOT`.
    pub include_bots: bool,
}

impl Default for Filter {
    /// The defaults of the opening book (the maintainer's decision for
    /// milestone 8): both players rated 2000 or more, blitz, rapid and
    /// classical, no bots.
    fn default() -> Filter {
        Filter {
            min_elo: 2000,
            speeds: vec![Speed::Blitz, Speed::Rapid, Speed::Classical],
            include_bots: false,
        }
    }
}

impl Filter {
    /// Whether to keep `game`: rated standard chess from the start
    /// position, finished normally or on time, at a speed asked for, both
    /// players rated at least the minimum and, unless asked for, no bot.
    ///
    /// # Errors
    ///
    /// The first [`Rejection`] that applies, in the order of that list.
    pub fn check(&self, game: &Game) -> Result<(), Rejection> {
        if game
            .tag("Variant")
            .is_some_and(|variant| variant != "Standard")
        {
            return Err(Rejection::Variant);
        }
        if game.tag("SetUp").is_some() || game.tag("FEN").is_some() {
            return Err(Rejection::SetUp);
        }
        let result = game.tag("Result").and_then(GameResult::from_token);
        if matches!(result, None | Some(GameResult::Unknown)) {
            return Err(Rejection::Unfinished);
        }
        if game
            .movetext
            .result
            .is_some_and(|written| Some(written) != result)
        {
            return Err(Rejection::ResultMismatch);
        }
        if !matches!(game.tag("Termination"), Some("Normal" | "Time forfeit")) {
            return Err(Rejection::Termination);
        }
        if !game
            .tag("Event")
            .is_some_and(|event| event.starts_with("Rated "))
        {
            return Err(Rejection::Unrated);
        }
        for tag in ["WhiteElo", "BlackElo"] {
            let elo = game.tag(tag).and_then(|elo| elo.parse::<u32>().ok());
            if !elo.is_some_and(|elo| elo >= self.min_elo) {
                return Err(Rejection::Rating);
            }
        }
        let speed = game.tag("TimeControl").and_then(Speed::of_time_control);
        if !speed.is_some_and(|speed| self.speeds.contains(&speed)) {
            return Err(Rejection::Speed);
        }
        let bot = ["WhiteTitle", "BlackTitle"]
            .into_iter()
            .any(|tag| game.tag(tag) == Some("BOT"));
        if bot && !self.include_bots {
            return Err(Rejection::Bot);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pgn::Movetext;

    /// A game with these tags and no moves.
    fn game(tags: &[(&str, &str)]) -> Game {
        Game {
            tags: tags
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            movetext: Movetext {
                moves: Vec::new(),
                result: None,
            },
            line: 1,
        }
    }

    /// The tags of a game the default filter keeps, as Lichess writes them.
    const KEPT: [(&str, &str); 7] = [
        ("Event", "Rated Blitz game"),
        ("Result", "1-0"),
        ("WhiteElo", "2105"),
        ("BlackElo", "2000"),
        ("TimeControl", "180+0"),
        ("Termination", "Normal"),
        ("WhiteTitle", "FM"),
    ];

    /// `KEPT` with one tag changed (or added), or removed with `None`.
    fn changed(name: &str, value: Option<&str>) -> Game {
        let mut tags: Vec<(&str, &str)> =
            KEPT.iter().copied().filter(|(n, _)| *n != name).collect();
        if let Some(value) = value {
            tags.push((name, value));
        }
        game(&tags)
    }

    #[test]
    fn speeds_by_lichess_rule() {
        for (tag, speed) in [
            ("15+0", Speed::UltraBullet),
            ("0+1", Speed::Bullet),
            ("60+0", Speed::Bullet),
            ("120+1", Speed::Bullet),
            ("120+2", Speed::Blitz),
            ("179+0", Speed::Bullet),
            ("180+0", Speed::Blitz),
            ("300+3", Speed::Blitz),
            ("480+0", Speed::Rapid),
            ("600+5", Speed::Rapid),
            ("1500+0", Speed::Classical),
            ("1800+30", Speed::Classical),
            ("-", Speed::Correspondence),
        ] {
            assert_eq!(Speed::of_time_control(tag), Some(speed), "{tag}");
        }
        for bad in [
            "",
            "180",
            "+2",
            "180+",
            "a+2",
            "-1+0",
            "180+2+1",
            "99999999999999999999+0",
        ] {
            assert_eq!(Speed::of_time_control(bad), None, "{bad}");
        }
        for speed in Speed::ALL {
            assert_eq!(Speed::from_name(speed.name()), Some(speed));
        }
        assert_eq!(Speed::from_name("Blitz"), None);
    }

    #[test]
    fn the_default_filter() {
        let filter = Filter::default();
        assert_eq!(filter.check(&game(&KEPT)), Ok(()));
        assert_eq!(filter.check(&changed("Variant", Some("Standard"))), Ok(()));
        assert_eq!(
            filter.check(&changed("Termination", Some("Time forfeit"))),
            Ok(())
        );
        for (name, value, why) in [
            ("Variant", Some("Chess960"), Rejection::Variant),
            ("SetUp", Some("1"), Rejection::SetUp),
            ("FEN", Some("8/8/8/8/8/8/8/8 w - - 0 1"), Rejection::SetUp),
            ("Result", Some("*"), Rejection::Unfinished),
            ("Result", None, Rejection::Unfinished),
            ("Termination", Some("Abandoned"), Rejection::Termination),
            (
                "Termination",
                Some("Rules infraction"),
                Rejection::Termination,
            ),
            ("Termination", None, Rejection::Termination),
            ("Event", Some("Casual Blitz game"), Rejection::Unrated),
            ("Event", None, Rejection::Unrated),
            ("WhiteElo", Some("1999"), Rejection::Rating),
            ("BlackElo", Some("?"), Rejection::Rating),
            ("BlackElo", None, Rejection::Rating),
            ("TimeControl", Some("60+0"), Rejection::Speed),
            ("TimeControl", Some("-"), Rejection::Speed),
            ("TimeControl", Some("x"), Rejection::Speed),
            ("BlackTitle", Some("BOT"), Rejection::Bot),
        ] {
            assert_eq!(
                filter.check(&changed(name, value)),
                Err(why),
                "{name} {value:?}"
            );
        }
        assert_eq!(Rejection::Bot.to_string(), "bot");
        // The result after the moves must be the tag's, when it is written.
        let mut mismatch = game(&KEPT);
        mismatch.movetext.result = Some(GameResult::BlackWins);
        assert_eq!(filter.check(&mismatch), Err(Rejection::ResultMismatch));
        mismatch.movetext.result = Some(GameResult::WhiteWins);
        assert_eq!(filter.check(&mismatch), Ok(()));
    }

    #[test]
    fn a_filter_of_ones_own() {
        let filter = Filter {
            min_elo: 2200,
            speeds: vec![Speed::Bullet],
            include_bots: true,
        };
        assert_eq!(filter.check(&game(&KEPT)), Err(Rejection::Rating));
        let fast = game(&[
            (
                "Event",
                "Rated Bullet tournament https://lichess.org/tournament/x",
            ),
            ("Result", "1/2-1/2"),
            ("WhiteElo", "2400"),
            ("BlackElo", "2200"),
            ("TimeControl", "60+0"),
            ("Termination", "Normal"),
            ("WhiteTitle", "BOT"),
        ]);
        assert_eq!(filter.check(&fast), Ok(()));
    }
}
