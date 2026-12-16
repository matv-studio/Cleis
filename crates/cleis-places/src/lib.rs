//! Places that keep a Cleis vault, shared by the desktop app and the phone (D-104, D-282): the
//! sign-in with Microsoft or Google in the browser (`pkce`), and the vault's file in OneDrive or
//! Google Drive (`cloud`), and a phone added from a computer on the same network (`pair`). The
//! vault stays sealed: only its file goes back and forth.

#![forbid(unsafe_code)]

pub mod cloud;
pub mod pair;
pub mod pkce;

use serde::{Deserialize, Serialize};

/// A folder of OneDrive or Google Drive chosen for the vault (D-110).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveFolder {
    /// OneDrive: the path from the drive's top (`Documents/Admin`); Google Drive: the folder's
    /// id.
    pub id: String,
    /// As shown (`Documents / Admin`).
    pub name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RemoteError {
    /// The file changed since it was read: read, merge and send again.
    Conflict,
    /// SFTP: the server presented another key than the one kept.
    HostKey(String),
    Other(String),
}

impl std::fmt::Display for RemoteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RemoteError::Conflict => f.write_str("the file changed meanwhile"),
            RemoteError::HostKey(k) => write!(f, "the server's key changed ({k})"),
            RemoteError::Other(e) => f.write_str(e),
        }
    }
}

impl From<String> for RemoteError {
    fn from(e: String) -> Self {
        RemoteError::Other(e)
    }
}

/// Version of the file read (GitHub: its blob sha), passed back when sending.
pub type Version = Option<String>;
