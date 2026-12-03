// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Nexxus Drako Multimedia

//! Reading a net from a file on disk.

use std::fmt;
use std::path::Path;

use super::format::{HEADER_LEN, NetError, payload_len};
use super::network::{MAX_HIDDEN, Network};

/// The length of the largest net file there can be, in bytes: one with
/// [`MAX_HIDDEN`] hidden units. A longer file is not read at all.
pub const MAX_FILE_LEN: u64 = (HEADER_LEN + payload_len(MAX_HIDDEN)) as u64;

/// Why a net file could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The file could not be read: the operating system's reason.
    Unreadable(String),
    /// The file is longer than any net file can be, and was not read.
    TooLong(u64),
    /// The file was read and is not a net this build accepts.
    Refused(NetError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(problem) => write!(f, "cannot read the file ({problem})"),
            Self::TooLong(found) => write!(
                f,
                "{found} bytes is too long for a net file (at most {MAX_FILE_LEN})"
            ),
            Self::Refused(problem) => write!(f, "{problem}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl Network {
    /// Reads the net file at `path` and checks it as
    /// [`Network::from_bytes`] does.
    ///
    /// # Errors
    ///
    /// [`LoadError::Unreadable`] if the file cannot be opened or read, or
    /// is a folder,
    /// [`LoadError::TooLong`] if it is longer than [`MAX_FILE_LEN`] (it is
    /// then not read), [`LoadError::Refused`] if its contents are refused.
    pub fn from_file(path: &Path) -> Result<Self, LoadError> {
        let unreadable = |problem: std::io::Error| LoadError::Unreadable(problem.to_string());
        let metadata = std::fs::metadata(path).map_err(unreadable)?;
        // A folder has a length too, and what it is differs by system.
        if !metadata.is_file() {
            return Err(LoadError::Unreadable("it is not a file".to_string()));
        }
        let length = metadata.len();
        if length > MAX_FILE_LEN {
            return Err(LoadError::TooLong(length));
        }
        let bytes = std::fs::read(path).map_err(unreadable)?;
        Self::from_bytes(&bytes).map_err(LoadError::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::nnue::testing::NetFile;
    use crate::rng::test_stream;

    #[test]
    fn a_written_net_is_read_back() {
        let net = Network::random(8, &mut test_stream(0));
        let file = NetFile::new("read-back", &net.to_bytes());
        assert_eq!(Network::from_file(file.path()), Ok(net));
    }

    #[test]
    fn a_missing_file_a_folder_and_a_damaged_file_are_refused() {
        let missing = std::env::temp_dir().join("vyvrael-no-such-net.nnue");
        let error = Network::from_file(&missing).unwrap_err();
        assert!(matches!(error, LoadError::Unreadable(_)), "{error}");
        assert!(
            error.to_string().starts_with("cannot read the file ("),
            "{error}"
        );
        let folder = Network::from_file(&std::env::temp_dir()).unwrap_err();
        assert_eq!(
            folder.to_string(),
            "cannot read the file (it is not a file)"
        );

        let mut bytes = Network::random(8, &mut test_stream(0)).to_bytes();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        let damaged = NetFile::new("damaged", &bytes);
        let error = Network::from_file(damaged.path()).unwrap_err();
        assert!(
            matches!(error, LoadError::Refused(NetError::ChecksumMismatch { .. })),
            "{error}"
        );
        let text = NetFile::new("text", b"not a net");
        assert_eq!(
            Network::from_file(text.path()),
            Err(LoadError::Refused(NetError::TooShort(9)))
        );
    }

    #[test]
    fn a_file_too_long_to_be_a_net_is_not_read() {
        // 44 + 2 * (771 * 2,048 + 1).
        assert_eq!(MAX_FILE_LEN, 3_158_062);
        let long = NetFile::new("long", &vec![0; MAX_FILE_LEN as usize + 1]);
        let error = Network::from_file(long.path()).unwrap_err();
        assert_eq!(error, LoadError::TooLong(MAX_FILE_LEN + 1));
        assert_eq!(
            error.to_string(),
            "3158063 bytes is too long for a net file (at most 3158062)"
        );
    }
}
