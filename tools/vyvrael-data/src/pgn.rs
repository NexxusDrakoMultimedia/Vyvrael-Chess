// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Reading Portable Game Notation (PGN): tag pairs and movetext.
//!
//! The reader keeps what the tools need, the tags and the moves of the main
//! line in standard algebraic notation, and passes over the rest: comments
//! (`{...}` and `;` to the end of the line, where Lichess keeps `[%eval]`
//! and `[%clk]`), variations (`(...)`, up to [`MAX_VARIATION_DEPTH`] deep), numeric annotation
//! glyphs (`$1`), escape lines (starting with `%`) and move numbers (`12.`,
//! `12...`, also run into the move as `12.e4`). The marks after a move (`!`,
//! `?`, `+`, `#`) stay in the move as written;
//! [`vyvrael::movegen::find_san_move`] reads past them.
//!
//! It is strict where a wrong reading would put a wrong move in a book and
//! forgiving where nothing is lost. Input it cannot read is an error for
//! that game only. Limits on the size of a token, a comment and the depth of
//! variations keep a damaged file from using memory without end.

use std::fmt;

/// The longest token the reader accepts, in bytes. A SAN move is at most
/// seven (`Qa1xb2+` and the like); a result is seven.
pub const MAX_TOKEN: usize = 64;
/// The longest comment it accepts, in bytes. Lichess's longest are a few
/// hundred bytes.
pub const MAX_COMMENT: usize = 64 * 1024;
/// The deepest nesting of variations it accepts.
pub const MAX_VARIATION_DEPTH: usize = 64;

/// How a game ended, as its movetext says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    /// `1-0`.
    WhiteWins,
    /// `0-1`.
    BlackWins,
    /// `1/2-1/2`.
    Draw,
    /// `*`: unfinished or unknown.
    Unknown,
}

impl GameResult {
    /// The result a token stands for, if it is one.
    #[must_use]
    pub fn from_token(token: &str) -> Option<GameResult> {
        match token {
            "1-0" => Some(GameResult::WhiteWins),
            "0-1" => Some(GameResult::BlackWins),
            "1/2-1/2" => Some(GameResult::Draw),
            "*" => Some(GameResult::Unknown),
            _ => None,
        }
    }
}

/// Why a tag pair or movetext could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PgnError {
    /// A tag pair is not `[Name "value"]`.
    BadTag,
    /// A comment `{` is never closed.
    OpenComment,
    /// A `(` is never closed, or a `)` closes nothing.
    UnbalancedVariation,
    /// Variations nest deeper than [`MAX_VARIATION_DEPTH`].
    TooDeep,
    /// A token or a comment is longer than the reader accepts.
    TooLong,
    /// Something after the result.
    AfterResult,
    /// A `}` that closes no comment.
    StrayBrace,
    /// A null move (`--`), which is not a move of the game.
    NullMove,
}

impl fmt::Display for PgnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PgnError::BadTag => "a tag pair is not [Name \"value\"]",
            PgnError::OpenComment => "a comment is not closed",
            PgnError::UnbalancedVariation => "a variation is not balanced",
            PgnError::TooDeep => "variations nest too deep",
            PgnError::TooLong => "a token or comment is too long",
            PgnError::AfterResult => "something follows the result",
            PgnError::StrayBrace => "a comment is closed that was never opened",
            PgnError::NullMove => "a null move (--)",
        })
    }
}

impl std::error::Error for PgnError {}

/// Reads one tag pair line, `[Name "value"]`, into its name and value.
/// Inside the value `\"` stands for a quote and `\\` for a backslash.
///
/// # Errors
///
/// [`PgnError::BadTag`] if the line is not one tag pair.
pub fn parse_tag(line: &str) -> Result<(String, String), PgnError> {
    let inner = line
        .trim()
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or(PgnError::BadTag)?;
    let (name, rest) = inner
        .trim_start()
        .split_once(char::is_whitespace)
        .ok_or(PgnError::BadTag)?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(PgnError::BadTag);
    }
    let quoted = rest.trim().strip_prefix('"').ok_or(PgnError::BadTag)?;
    let mut value = String::new();
    let mut letters = quoted.chars();
    loop {
        match letters.next().ok_or(PgnError::BadTag)? {
            '\\' => value.push(letters.next().ok_or(PgnError::BadTag)?),
            '"' => break,
            letter => value.push(letter),
        }
    }
    if !letters.as_str().trim().is_empty() {
        return Err(PgnError::BadTag);
    }
    Ok((name.to_owned(), value))
}

/// The main line of a game's movetext.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movetext {
    /// The moves, in standard algebraic notation as written, marks included.
    pub moves: Vec<String>,
    /// The result written at the end, if there is one.
    pub result: Option<GameResult>,
}

/// Reads movetext: the moves of the main line and the result.
///
/// # Errors
///
/// A [`PgnError`] for an unclosed comment, unbalanced or too deep
/// variations, a token or comment over the limits, or anything but white
/// space and comments after the result.
pub fn parse_movetext(text: &str) -> Result<Movetext, PgnError> {
    let mut moves = Vec::new();
    let mut result = None;
    let mut depth = 0usize;
    let mut chars = text.char_indices().peekable();
    while let Some((start, letter)) = chars.next() {
        match letter {
            c if c.is_whitespace() => continue,
            '{' => {
                let close = text[start..].find('}').ok_or(PgnError::OpenComment)?;
                if close > MAX_COMMENT {
                    return Err(PgnError::TooLong);
                }
                while chars.peek().is_some_and(|&(at, _)| at <= start + close) {
                    chars.next();
                }
                continue;
            }
            // A `;` comment, or a `%` escape line, runs to the end of the
            // line.
            ';' => {
                while chars.peek().is_some_and(|&(_, c)| c != '\n') {
                    chars.next();
                }
                continue;
            }
            '%' if start == 0 || text[..start].ends_with('\n') => {
                while chars.peek().is_some_and(|&(_, c)| c != '\n') {
                    chars.next();
                }
                continue;
            }
            '}' => return Err(PgnError::StrayBrace),
            _ if result.is_some() => return Err(PgnError::AfterResult),
            '(' => {
                depth += 1;
                if depth > MAX_VARIATION_DEPTH {
                    return Err(PgnError::TooDeep);
                }
            }
            ')' => depth = depth.checked_sub(1).ok_or(PgnError::UnbalancedVariation)?,
            _ => {
                let mut end = start + letter.len_utf8();
                while let Some(&(at, c)) = chars.peek() {
                    if c.is_whitespace() || matches!(c, '{' | '}' | '(' | ')' | ';') {
                        break;
                    }
                    end = at + c.len_utf8();
                    chars.next();
                }
                let token = &text[start..end];
                if token.len() > MAX_TOKEN {
                    return Err(PgnError::TooLong);
                }
                if depth > 0 {
                    continue;
                }
                if token == "--" {
                    return Err(PgnError::NullMove);
                }
                if let Some(ended) = GameResult::from_token(token) {
                    result = Some(ended);
                } else if let Some(mv) = without_move_number(token)
                    && !mv.starts_with('$')
                {
                    // A `$` token is an annotation glyph, not a move.
                    moves.push(mv.to_owned());
                }
            }
        }
    }
    if depth != 0 {
        return Err(PgnError::UnbalancedVariation);
    }
    Ok(Movetext { moves, result })
}

/// A token without a move number in front (`12.`, `12...`, or `12.e4`),
/// or `None` if the number was all of it.
fn without_move_number(token: &str) -> Option<&str> {
    let rest = token.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == token.len() || !rest.starts_with('.') {
        return Some(token);
    }
    let rest = rest.trim_start_matches('.');
    (!rest.is_empty()).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_pairs() {
        assert_eq!(
            parse_tag("[Event \"Rated Blitz game\"]"),
            Ok(("Event".to_owned(), "Rated Blitz game".to_owned()))
        );
        assert_eq!(
            parse_tag(r#"  [White "A \"quoted\" name \\ here"]  "#),
            Ok(("White".to_owned(), r#"A "quoted" name \ here"#.to_owned()))
        );
        assert_eq!(
            parse_tag("[Result \"\"]"),
            Ok(("Result".to_owned(), String::new()))
        );
        for bad in [
            "Event \"x\"",
            "[Event \"x\"",
            "[\"x\"]",
            "[Event x]",
            "[Event \"x]",
            "[Event \"x\" y]",
            "[Ev-ent \"x\"]",
            "[Event \"x\\",
        ] {
            assert_eq!(parse_tag(bad), Err(PgnError::BadTag), "{bad}");
        }
    }

    #[test]
    fn movetext_main_line() {
        let text = "1. e4 {[%eval 0.2] [%clk 0:03:00]} 1... e5 2.Nf3 $1 Nc6!? \
                    (2... d6 (2... f5?! 3. exf5) 3. d4) 3. Bb5 a6; a comment\n\
                    4. Ba4 Nf6 5. O-O 1-0";
        let read = parse_movetext(text).unwrap();
        assert_eq!(
            read.moves,
            ["e4", "e5", "Nf3", "Nc6!?", "Bb5", "a6", "Ba4", "Nf6", "O-O"]
        );
        assert_eq!(read.result, Some(GameResult::WhiteWins));
        // Each result, none at all, and a comment after the result.
        for (text, result) in [
            ("1. d4 0-1", Some(GameResult::BlackWins)),
            ("1. d4 d5 1/2-1/2 {agreed}", Some(GameResult::Draw)),
            ("1. d4 *", Some(GameResult::Unknown)),
            ("1. d4 d5", None),
            ("", None),
        ] {
            assert_eq!(parse_movetext(text).unwrap().result, result, "{text}");
        }
        // An escape line, starting with `%`, is passed over.
        let read = parse_movetext("1. e4\n% an escape { here\ne5 *").unwrap();
        assert_eq!(read.moves, ["e4", "e5"]);
        // A comment may hold anything but its closing brace, lines too.
        let read = parse_movetext("1. e4 {a ( b ; c\n[Event \"x\"]} e5").unwrap();
        assert_eq!(read.moves, ["e4", "e5"]);
    }

    #[test]
    fn movetext_errors() {
        for (text, error) in [
            ("1. e4 {open", PgnError::OpenComment),
            ("1. e4 (1. d4", PgnError::UnbalancedVariation),
            ("1. e4 )", PgnError::UnbalancedVariation),
            ("1. e4 1-0 e5", PgnError::AfterResult),
            ("1. e4 1-0 (1. d4)", PgnError::AfterResult),
            ("1. e4 } e5", PgnError::StrayBrace),
            ("1. e4 -- 2. d4", PgnError::NullMove),
        ] {
            assert_eq!(parse_movetext(text), Err(error), "{text}");
        }
        let deep = "(".repeat(MAX_VARIATION_DEPTH + 1);
        assert_eq!(parse_movetext(&deep), Err(PgnError::TooDeep));
        let long = "e".repeat(MAX_TOKEN + 1);
        assert_eq!(parse_movetext(&long), Err(PgnError::TooLong));
        let comment = format!("{{{}}}", "c".repeat(MAX_COMMENT + 1));
        assert_eq!(parse_movetext(&comment), Err(PgnError::TooLong));
        for error in [PgnError::BadTag, PgnError::TooDeep] {
            assert!(!error.to_string().is_empty());
        }
    }
}
