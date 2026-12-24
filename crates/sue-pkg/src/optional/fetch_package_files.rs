//! How a package's bytes are brought. This crate does no networking
//! itself: a [`Fetch`] does (sue-platform's is HTTPS; tests give one that
//! needs no network).

use std::fmt;

/// Why bytes could not be fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// There is no way to the source now: no network, or it did not
    /// answer.
    Offline(String),
    /// The source answered, but not with the file.
    Failed(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline(why) | Self::Failed(why) => f.write_str(why),
        }
    }
}

/// What a [`Fetch`] hands over as it goes.
#[derive(Debug)]
pub enum Chunk<'a> {
    /// The source could not carry on from where it was asked to: what
    /// follows is the file from its first byte.
    Restart,
    /// The next bytes of the file.
    Data(&'a [u8]),
}

/// Brings a file's bytes from a link.
pub trait Fetch: Send + Sync {
    /// Fetches `url` from byte `from` on, handing each piece to `sink`
    /// as it arrives; it stops (with `Ok`) as soon as `sink` answers
    /// `false`.
    ///
    /// # Errors
    ///
    /// [`FetchError`] when the bytes cannot be had.
    fn fetch(
        &self,
        url: &str,
        from: u64,
        sink: &mut dyn FnMut(Chunk<'_>) -> bool,
    ) -> Result<(), FetchError>;
}

/// A [`Fetch`] that refuses every link: for installing from a folder.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoNetwork;

impl Fetch for NoNetwork {
    fn fetch(
        &self,
        url: &str,
        _from: u64,
        _sink: &mut dyn FnMut(Chunk<'_>) -> bool,
    ) -> Result<(), FetchError> {
        Err(FetchError::Offline(format!("{url} needs the network")))
    }
}
