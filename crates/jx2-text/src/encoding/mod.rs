//! Chuyển đổi bảng mã văn bản của JX2.
//!
//! - [`tcvn3`] — bảng mã TCVN3 (Task-08-01).
//! - [`gbk`] — GBK/CP936 (Task-08-02).
//! - [`detect`] — nhận diện UTF-8/GBK/TCVN3 bằng heuristic đã kiểm chứng (Task-08-02).
//! - [`mixed`] — giải mã tệp trộn GBK + TCVN3 theo từng dòng (Task-08-02).

pub mod detect;
pub mod gbk;
pub mod mixed;
pub mod tcvn3;

pub use detect::{
    decode_auto, decode_gbk_lossy, decode_with, detect_encoding, is_cjk, looks_like_gbk_text,
    Detection, TextEncoding,
};
pub use gbk::{gbk_to_utf8, is_valid_gbk, utf8_to_gbk};
pub use mixed::{decode_mixed, MixedPolicy, MixedText, TextSegment};
