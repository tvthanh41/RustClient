pub mod aes_tab;
pub mod cache;
pub mod encoding;
pub mod error;
pub mod ini;
pub mod loader;
pub mod tab;
pub mod types;

pub use aes_tab::{decode_hex_aes256_cbc, default_client_tab_aes_key, TabAesKey, XxConfig};
pub use cache::TableCache;
pub use encoding::{
    char_to_tcvn3_byte, decode_text, decode_text_with, tcvn3_byte_to_char, tcvn3_to_utf8,
    utf8_to_tcvn3,
};
pub use error::DataError;
pub use ini::{IniDocument, DEFAULT_SECTION};
pub use jx2_text::TextEncoding;
pub use loader::{
    load_ini_from_file, load_ini_from_vfs, load_tab_bytes_from_vfs, load_tab_from_file,
    load_tab_from_vfs,
};
pub use tab::TabDocument;
pub use types::{Color, Point, Rect};
