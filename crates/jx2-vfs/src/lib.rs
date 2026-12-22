//! # jx2-vfs
//!
//! Hệ thống tệp ảo (Virtual File System - VFS) và bộ quản lý tệp lưu trữ nén `.pak`
//! cho dự án tái xây dựng client Võ Lâm Truyền Kỳ 2 bằng 100% Rust hiện đại.
//!
//! Phân hệ này tái tạo hoàn chỉnh các hàm cốt lõi từ `Engine.dll` và `Shiina.dll`:
//! - Thuật toán băm `g_FileNameHash` (`hash_file_name`)
//! - Bộ giải nén bitstream UCL NRV2B-8 / aPLib & container đa khung `TYPE_FRAME`
//! - Trình đọc cấu trúc Header và Bảng chỉ mục sắp xếp của tệp PAK
//! - Tầng facade VFS đa luồng kết hợp bộ nhớ ảo `memmap2`

pub mod decompress;
pub mod error;
pub mod hash;
pub mod pak;
pub mod vfs;

pub use decompress::{
    decompress_entry, decompress_frame, decompress_nrv2b, CompressionMethod, COMPRESSED_SIZE_MASK,
    COMPRESSION_FLAG_MASK, FLAG_TYPE_FRAME, FLAG_TYPE_NONE, FLAG_TYPE_UCL,
};
pub use error::VfsError;
pub use hash::{
    hash_bytes, hash_file_name, hash_virtual_path, normalize_virtual_path, HASH_MODULO,
    HASH_XOR_KEY,
};
pub use pak::{
    PakArchive, PakEntry, PakHeader, PakStorage, MAGIC_EOPI, MAGIC_KAPK, MAGIC_PACK,
    PAK_HEADER_SIZE, PAK_INDEX_ENTRY_SIZE,
};
pub use vfs::{
    parse_package_ini_content, resolve_case_insensitive_child, resolve_case_insensitive_rel_path,
    resolve_or_default_child, resolve_package_ini, resolve_pak_paths_from_ini, FindFileMode,
    VfsConfig, VirtualFileSystem, PACKAGE_INI_CANDIDATES,
};
pub type Vfs = VirtualFileSystem;
