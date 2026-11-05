pub mod error;
pub mod ini;
pub mod types;

pub use error::DataError;
pub use ini::{IniDocument, DEFAULT_SECTION};
pub use types::{Color, Point, Rect};
