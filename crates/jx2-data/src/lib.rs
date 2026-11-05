pub mod cache;
pub mod encoding;
pub mod error;
pub mod ini;
pub mod loader;
pub mod tab;
pub mod types;

pub use cache::TableCache;
pub use encoding::{decode_text, tcvn3_byte_to_char, tcvn3_to_utf8};
pub use error::DataError;
pub use ini::{IniDocument, DEFAULT_SECTION};
pub use loader::{load_ini_from_file, load_ini_from_vfs, load_tab_from_file, load_tab_from_vfs};
pub use tab::TabDocument;
pub use types::{Color, Point, Rect};


