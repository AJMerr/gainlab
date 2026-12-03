//! One error type for every command. The UI receives it as a plain message string.

use serde::Serialize;

#[derive(Debug)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

/// An error with a message meant for the person using the app.
pub fn user(message: impl Into<String>) -> Error {
    Error(message.into())
}

macro_rules! from_error {
    ($($ty:ty),* $(,)?) => {
        $(impl From<$ty> for Error {
            fn from(e: $ty) -> Self {
                Error(e.to_string())
            }
        })*
    };
}

from_error!(
    rusqlite::Error,
    serde_json::Error,
    time::error::Parse,
    time::error::Format,
    time::error::ComponentRange,
    std::io::Error,
    tauri::Error,
);

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}
