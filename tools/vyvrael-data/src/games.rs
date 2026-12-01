// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Reading the games of a PGN file one at a time, and playing them out.
//!
//! A file of millions of games is read as a stream: only the game being
//! read is in memory. A game that cannot be read is skipped with its line
//! number and the reason, and reading goes on at the next game, so one
//! damaged game never costs the rest of the file.

use std::io::{self, BufRead, Read};

use vyvrael::board::{Move, Position};
use vyvrael::movegen::find_san_move;

use crate::pgn::{Movetext, PgnError, parse_movetext, parse_tag};

/// The longest line the reader accepts, in bytes. A longer line is read in
/// pieces of at most one byte more than this (each counted as a line) and
/// its game is skipped.
pub const MAX_LINE: usize = 1 << 20;
/// The most text one game may have, in bytes.
pub const MAX_GAME: usize = 4 << 20;

/// One game of a PGN file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// The tag pairs, in the order written.
    pub tags: Vec<(String, String)>,
    /// The main line and the result.
    pub movetext: Movetext,
    /// The line of the file the game starts on, counting from 1.
    pub line: usize,
}

/// A game that was not read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The line of the file the game starts on, counting from 1.
    pub line: usize,
    /// Why it was skipped.
    pub reason: SkipReason,
}

/// Why a game was skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// Its text is not UTF-8.
    NotText,
    /// A line or the whole game is longer than the reader accepts.
    TooLong,
    /// Its tags or movetext could not be read.
    Pgn(PgnError),
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipReason::NotText => f.write_str("not UTF-8 text"),
            SkipReason::TooLong => f.write_str("a line or the game is too long"),
            SkipReason::Pgn(problem) => write!(f, "{problem}"),
        }
    }
}

/// Why a game could not be played out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    /// Its `FEN` tag is not a position the engine accepts.
    BadFen,
    /// A move is not exactly one legal move of its position.
    IllegalMove {
        /// The ply it was to be played at, counting from 1.
        ply: usize,
        /// The move as written.
        san: String,
    },
}

impl std::fmt::Display for ReplayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplayError::BadFen => f.write_str("its FEN tag is not a position"),
            ReplayError::IllegalMove { ply, san } => {
                write!(f, "{san} at ply {ply} is not one legal move")
            }
        }
    }
}

impl Game {
    /// The value of the first tag with this name, if there is one.
    #[must_use]
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|(tag, _)| tag == name)
            .map(|(_, value)| value.as_str())
    }

    /// Plays the game out for at most `max_plies` plies, from its `FEN` tag
    /// when `SetUp` is `1` and from the start position otherwise, and
    /// returns each position with the move played from it.
    ///
    /// # Errors
    ///
    /// A [`ReplayError`] if the `FEN` tag is not a position or a move within
    /// the plies played is not exactly one legal move. Moves beyond them are
    /// not looked at.
    pub fn replay(&self, max_plies: usize) -> Result<Vec<(Position, Move)>, ReplayError> {
        let mut position = match (self.tag("SetUp"), self.tag("FEN")) {
            (Some("1"), Some(fen)) => Position::from_fen(fen).map_err(|_| ReplayError::BadFen)?,
            _ => Position::startpos(),
        };
        let mut played = Vec::new();
        for (index, san) in self.movetext.moves.iter().take(max_plies).enumerate() {
            let mv = find_san_move(&position, san).ok_or_else(|| ReplayError::IllegalMove {
                ply: index + 1,
                san: san.clone(),
            })?;
            played.push((position.clone(), mv));
            let _undo = position.make_move(mv);
        }
        Ok(played)
    }
}

/// Reads the games of a PGN file one at a time.
pub struct GameReader<R> {
    input: R,
    /// Lines read so far.
    line: usize,
    /// A tag line read ahead: the first line of the next game.
    ahead: Option<Vec<u8>>,
}

impl<R: BufRead> GameReader<R> {
    /// A reader of the games in `input`.
    pub fn new(input: R) -> GameReader<R> {
        GameReader {
            input,
            line: 0,
            ahead: None,
        }
    }

    /// The next line, without its line ending, or `None` at the end.
    fn next_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        if let Some(line) = self.ahead.take() {
            return Ok(Some(line));
        }
        let mut bytes = Vec::new();
        // Read at most one more byte than a line may have, so that a file
        // without line breaks cannot fill memory.
        let read =
            Read::take(&mut self.input, MAX_LINE as u64 + 1).read_until(b'\n', &mut bytes)?;
        if read == 0 {
            return Ok(None);
        }
        self.line += 1;
        while bytes.last().is_some_and(|b| matches!(b, b'\n' | b'\r')) {
            bytes.pop();
        }
        if self.line == 1 && bytes.starts_with(b"\xef\xbb\xbf") {
            bytes.drain(..3);
        }
        Ok(Some(bytes))
    }

    /// The next game, a game skipped with its reason, or `None` at the end
    /// of the input.
    ///
    /// # Errors
    ///
    /// Only an error reading the input.
    pub fn next_game(&mut self) -> io::Result<Option<Result<Game, Skipped>>> {
        // Blank lines before the game.
        let first = loop {
            match self.next_line()? {
                None => return Ok(None),
                Some(line) if line.trim_ascii().is_empty() => continue,
                Some(line) => break line,
            }
        };
        let start = self.line;
        let mut problem = None;
        let mut tag_lines = Vec::new();
        let mut movetext = Vec::new();
        let mut had_movetext = false;
        let mut size = 0;
        // Followed on the raw bytes of every line, readable or not, so that
        // a damaged game still ends where it should.
        let mut scan = Scan::default();
        let mut line = Some(first);
        while let Some(bytes) = line {
            if bytes.len() > MAX_LINE || size > MAX_GAME {
                problem.get_or_insert(SkipReason::TooLong);
            }
            size += bytes.len() + 1;
            let is_tag = !scan.in_comment && bytes.trim_ascii_start().starts_with(b"[");
            if is_tag && had_movetext {
                // The first tag of the next game.
                self.ahead = Some(bytes);
                break;
            }
            let blank = bytes.trim_ascii().is_empty();
            if blank && had_movetext && !scan.in_comment && scan.ended {
                // A blank line after the result: the game is over, tags or
                // no tags.
                break;
            }
            if !is_tag {
                scan.line(&bytes);
                had_movetext |= !blank;
            }
            if problem.is_none() {
                match String::from_utf8(bytes) {
                    Ok(text) if is_tag => tag_lines.push(text),
                    Ok(text) => movetext.push(text),
                    Err(_) => problem = Some(SkipReason::NotText),
                }
            }
            line = self.next_line()?;
        }
        if let Some(reason) = problem {
            return Ok(Some(Err(Skipped {
                line: start,
                reason,
            })));
        }
        let skipped = |problem| Skipped {
            line: start,
            reason: SkipReason::Pgn(problem),
        };
        let mut tags = Vec::new();
        for text in &tag_lines {
            match parse_tag(text) {
                Ok(tag) => tags.push(tag),
                Err(problem) => return Ok(Some(Err(skipped(problem)))),
            }
        }
        Ok(Some(match parse_movetext(&movetext.join("\n")) {
            Ok(movetext) => Ok(Game {
                tags,
                movetext,
                line: start,
            }),
            Err(problem) => Err(skipped(problem)),
        }))
    }
}

/// What the reader follows of a game's movetext as it goes, line by line,
/// on the raw bytes: whether a `{` comment is open, and whether the last
/// token outside comments was a result.
#[derive(Debug, Default)]
struct Scan {
    in_comment: bool,
    ended: bool,
}

impl Scan {
    /// Takes in one line of movetext. `{`, `}` and `;` are ASCII, so bytes
    /// that are not text are passed over like any other.
    fn line(&mut self, bytes: &[u8]) {
        if !self.in_comment && bytes.first() == Some(&b'%') {
            // An escape line is passed over whole.
            return;
        }
        let mut token = Vec::new();
        let finish = |token: &mut Vec<u8>, ended: &mut bool| {
            if !token.is_empty() {
                let text = String::from_utf8_lossy(token);
                *ended = crate::pgn::GameResult::from_token(&text).is_some();
                token.clear();
            }
        };
        for &byte in bytes {
            if self.in_comment {
                self.in_comment = byte != b'}';
                continue;
            }
            match byte {
                b'{' => {
                    finish(&mut token, &mut self.ended);
                    self.in_comment = true;
                }
                // The rest of the line is a comment.
                b';' => break,
                b'(' | b')' => {
                    finish(&mut token, &mut self.ended);
                    self.ended = false;
                }
                _ if byte.is_ascii_whitespace() => finish(&mut token, &mut self.ended),
                _ => token.push(byte),
            }
        }
        finish(&mut token, &mut self.ended);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Opera Game (Morphy against the Duke of Brunswick and Count
    /// Isouard, Paris 1858), as Lichess writes a game.
    const OPERA: &str = "\
[Event \"Casual game\"]
[Site \"Paris\"]
[White \"Paul Morphy\"]
[Black \"Duke Karl / Count Isouard\"]
[Result \"1-0\"]

1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7
8. Nc3 c6 9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7
14. Rd1 Qe6 15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0
";

    fn games(text: &str) -> Vec<Result<Game, Skipped>> {
        let mut reader = GameReader::new(text.as_bytes());
        let mut games = Vec::new();
        while let Some(game) = reader.next_game().unwrap() {
            games.push(game);
        }
        games
    }

    #[test]
    fn a_game_is_read_and_played_out() {
        let read = games(OPERA);
        assert_eq!(read.len(), 1);
        let game = read[0].as_ref().unwrap();
        assert_eq!(game.tag("White"), Some("Paul Morphy"));
        assert_eq!(game.tag("Opening"), None);
        assert_eq!(game.line, 1);
        assert_eq!(game.movetext.moves.len(), 33);
        let played = game.replay(usize::MAX).unwrap();
        assert_eq!(played.len(), 33);
        assert_eq!(played[0].0, Position::startpos());
        assert_eq!(played[32].1.to_string(), "d1d8");
        // Only the plies asked for.
        assert_eq!(game.replay(4).unwrap().len(), 4);
        assert_eq!(game.replay(0).unwrap(), []);
    }

    #[test]
    fn games_follow_one_another_and_bad_ones_are_skipped() {
        let text = format!(
            "\u{feff}\n\n{OPERA}\n[Event \"bad tag]\n\n1. e4 *\n\n\
             [Event \"x\"]\n\n1. e4 {{a comment\n\n[with a bracket]}} e5 *\n\
             [Event \"y\"]\n1. e4 (1. d4\n\n\
             [Event \"z\"]\n\n1. d4 d5 2. c4 *"
        );
        let read = games(&text);
        assert_eq!(read.len(), 5, "{read:?}");
        assert_eq!(read[0].as_ref().unwrap().line, 3);
        assert_eq!(
            read[1],
            Err(Skipped {
                line: 13,
                reason: SkipReason::Pgn(PgnError::BadTag)
            })
        );
        // A comment may hold blank lines and a line that starts with `[`.
        assert_eq!(read[2].as_ref().unwrap().movetext.moves, ["e4", "e5"]);
        // Each game's starting line, counted from the byte-order mark.
        assert_eq!(read[2].as_ref().unwrap().line, 17);
        assert_eq!(read[3].as_ref().unwrap_err().line, 22);
        assert_eq!(read[4].as_ref().unwrap().line, 25);
        assert_eq!(
            read[3].as_ref().unwrap_err().reason,
            SkipReason::Pgn(PgnError::UnbalancedVariation)
        );
        assert_eq!(read[4].as_ref().unwrap().movetext.moves, ["d4", "d5", "c4"]);
        assert_eq!(games(""), []);
        assert_eq!(games("\n \n"), []);
    }

    /// A game damaged inside an open comment, by a line that is not UTF-8
    /// or one too long, is skipped alone: the games after it are read.
    #[test]
    fn damage_inside_a_comment_costs_only_its_game() {
        for damage in [b"\xff}".to_vec(), [b'x'; MAX_LINE + 5].to_vec()] {
            let mut bytes = b"[Event \"a\"]\n\n1. e4 {open\n".to_vec();
            bytes.extend_from_slice(&damage);
            bytes.extend_from_slice(
                b"\n} e5 *\n\n[Event \"b\"]\n\n1. d4 *\n\n[Event \"c\"]\n\n1. c4 *\n",
            );
            let mut reader = GameReader::new(bytes.as_slice());
            assert!(reader.next_game().unwrap().unwrap().is_err());
            let b = reader.next_game().unwrap().unwrap().unwrap();
            assert_eq!(b.tag("Event"), Some("b"));
            let c = reader.next_game().unwrap().unwrap().unwrap();
            assert_eq!(c.movetext.moves, ["c4"]);
            assert!(reader.next_game().unwrap().is_none());
        }
    }

    /// Games without tags are told apart by the blank line after their
    /// result; a blank line before the result, or inside a comment, does
    /// not end a game.
    #[test]
    fn games_without_tags() {
        let read = games("1. e4 e5 1-0\n\n1. d4\n\nd5 0-1\n\n1. c4 {a\n\nb} c5 *\n");
        let moves: Vec<Vec<String>> = read
            .iter()
            .map(|game| game.as_ref().unwrap().movetext.moves.clone())
            .collect();
        assert_eq!(
            moves,
            [vec!["e4", "e5"], vec!["d4", "d5"], vec!["c4", "c5"]]
        );
        assert_eq!(read[1].as_ref().unwrap().line, 3);
        // A tagged game then a tagless one.
        let mixed = games("[Event \"a\"]\n\n1. e4 *\n\n1. d4 *\n");
        assert_eq!(mixed.len(), 2);
    }

    #[test]
    fn what_cannot_be_read_or_played() {
        let mut bytes = b"[Event \"a\"]\n\n1. e4 \xff *\n\n".to_vec();
        bytes.extend_from_slice(b"[Event \"b\"]\n\n1. e4 *\n");
        let mut reader = GameReader::new(bytes.as_slice());
        let first = reader.next_game().unwrap().unwrap();
        assert_eq!(first.unwrap_err().reason, SkipReason::NotText);
        assert!(reader.next_game().unwrap().unwrap().is_ok());
        assert!(reader.next_game().unwrap().is_none());
        // A line too long to read is skipped, and so is its game.
        let long = format!("[Event \"a\"]\n\n1. {} *\n", "e4 ".repeat(MAX_LINE));
        assert_eq!(
            games(&long)[0].as_ref().unwrap_err().reason,
            SkipReason::TooLong
        );
        // A move that is not legal, at its ply; a bad FEN.
        let illegal = &games("1. e4 e5 2. Ke3 *")[0];
        assert_eq!(
            illegal.as_ref().unwrap().replay(10),
            Err(ReplayError::IllegalMove {
                ply: 3,
                san: "Ke3".to_owned()
            })
        );
        assert_eq!(illegal.as_ref().unwrap().replay(2).unwrap().len(), 2);
        let set_up = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/8/4K2R w K - 0 1\"]\n\n1. O-O *";
        let played = games(set_up)[0].as_ref().unwrap().replay(10).unwrap();
        assert_eq!(played[0].1.to_string(), "e1g1");
        let bad_fen = "[SetUp \"1\"]\n[FEN \"8/8 w - - 0 1\"]\n\n1. e4 *";
        assert_eq!(
            games(bad_fen)[0].as_ref().unwrap().replay(1),
            Err(ReplayError::BadFen)
        );
        for reason in [SkipReason::NotText, SkipReason::TooLong] {
            assert!(!reason.to_string().is_empty());
        }
    }
}
