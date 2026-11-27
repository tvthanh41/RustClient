//! Pure-Rust FIPS-197 AES-256-CBC + PKCS#7 + ASCII-hex tab decoder and `\settings\xx_config.ini` parser.
//!
//! Legacy anchors in `Shiina.dll`:
//! - `0x100be360`: `KAes::Init` (parses `\settings\xx_config.ini` `[Main] Switch` and `[FilePath_X]`)
//! - `0x100be5a0`: `KAes::CheckNeedBeDecoded`
//! - `0x100c1cf0`: `KAes::CBC_AESDecryptStr` (32-byte `'0'`-padded key, 16-byte IV, ASCII-hex AES-256-CBC)
//! - `0x100c8b9f..0x100c8cba`: embedded client tab key and IV constants

use crate::encoding::decode_text;
use crate::error::DataError;
use crate::ini::IniDocument;
use jx2_vfs::{normalize_virtual_path, Vfs, VfsError};
use std::collections::HashSet;

const AES_BLOCK_SIZE: usize = 16;
const AES256_KEY_SIZE: usize = 32;
const AES256_ROUNDS: usize = 14;
const AES256_WORD_COUNT: usize = 4 * (AES256_ROUNDS + 1);

/// Virtual path to the client's encrypted-tab configuration file.
pub const XX_CONFIG_VIRTUAL_PATH: &str = r"\settings\xx_config.ini";

/// AES-256-CBC key and IV used to decrypt protected tab files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabAesKey {
    /// 16-byte ASCII key right-padded with `b'0'` to 32 bytes (`Shiina.dll` `0x100c1d50`).
    pub key: [u8; AES256_KEY_SIZE],
    /// 16-byte CBC initialization vector.
    pub iv: [u8; AES_BLOCK_SIZE],
}

/// Returns the default client tab AES-256-CBC key and IV embedded in `Shiina.dll` (`0x100c8b9f..0x100c8cba`).
#[must_use]
pub const fn default_client_tab_aes_key() -> TabAesKey {
    TabAesKey {
        key: *b"pz$f&qliovm[qkfh0000000000000000",
        iv: *b"igjFoaO@xs7Tlq3j",
    }
}

/// Parsed `\settings\xx_config.ini` configuration controlling which tab files require AES-256-CBC decoding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XxConfig {
    /// `true` when `[Main] Switch=1`.
    pub enabled: bool,
    /// Normalized lowercase backslash virtual paths listed under `[FilePath_X]`.
    pub paths: HashSet<String>,
}

impl XxConfig {
    /// Parses `\settings\xx_config.ini` bytes (`[Main] Switch=1`, `[FilePath_X] X_*`).
    pub fn parse(bytes: &[u8]) -> Result<Self, DataError> {
        let text = decode_text(bytes);
        let ini = IniDocument::parse(&text)?;
        let enabled = ini.get_int("Main", "Switch") == Some(1);

        let mut paths = HashSet::new();
        if let Some(section) = ini.section("FilePath_X") {
            if let Some(count) = ini.get_int("FilePath_X", "Count") {
                for idx in 1..=count.max(0) {
                    let key = format!("X_{idx}");
                    if let Some(raw_path) = section.get(&key) {
                        let trimmed = raw_path.trim();
                        if !trimmed.is_empty() {
                            paths.insert(normalize_virtual_path(trimmed));
                        }
                    }
                }
            } else {
                for (key, raw_path) in section {
                    if let Some(suffix) = key.strip_prefix("X_") {
                        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
                            let trimmed = raw_path.trim();
                            if !trimmed.is_empty() {
                                paths.insert(normalize_virtual_path(trimmed));
                            }
                        }
                    }
                }
            }
        }

        Ok(Self { enabled, paths })
    }

    /// Loads `\settings\xx_config.ini` from `vfs`.
    ///
    /// Returns `Ok(None)` when `\settings\xx_config.ini` is absent in the VFS.
    pub fn load_from_vfs(vfs: &Vfs) -> Result<Option<Self>, DataError> {
        match vfs.read(XX_CONFIG_VIRTUAL_PATH) {
            Ok(bytes) => Self::parse(&bytes).map(Some),
            Err(VfsError::FileNotFound(_)) => Ok(None),
            Err(VfsError::Io(err)) => Err(DataError::Io(err)),
            Err(err) => Err(DataError::FileNotFound(format!(
                "{XX_CONFIG_VIRTUAL_PATH}: {err}"
            ))),
        }
    }

    /// Returns `true` if `Switch=1` and `virtual_path` is listed in `[FilePath_X]`.
    #[must_use]
    pub fn requires_decode(&self, virtual_path: &str) -> bool {
        if !self.enabled {
            return false;
        }
        let normalized = normalize_virtual_path(virtual_path);
        self.paths.contains(&normalized)
    }
}

/// Decodes an ASCII-hex AES-256-CBC + PKCS#7 padded payload (`Shiina.dll` `0x100c1cf0`).
///
/// Rejects empty payloads, odd hex lengths, non-hex bytes, non-block-aligned ciphertexts,
/// and invalid PKCS#7 padding with `DataError::DecryptionFailed` without fallback.
pub fn decode_hex_aes256_cbc(hex_ascii: &[u8], key: &TabAesKey) -> Result<Vec<u8>, DataError> {
    let ciphertext = decode_ascii_hex(hex_ascii)?;
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(DataError::DecryptionFailed(format!(
            "ciphertext byte length {} is not a non-zero multiple of {AES_BLOCK_SIZE}",
            ciphertext.len()
        )));
    }

    let round_keys = key_expansion(&key.key);
    let mut plaintext = Vec::with_capacity(ciphertext.len());
    let mut prev_block = key.iv;

    for &ct_block in ciphertext.as_chunks::<AES_BLOCK_SIZE>().0 {
        let mut pt_block = decrypt_block(ct_block, &round_keys);
        for (dst, &prev) in pt_block.iter_mut().zip(prev_block.iter()) {
            *dst ^= prev;
        }
        plaintext.extend_from_slice(&pt_block);
        prev_block = ct_block;
    }

    unpad_pkcs7(&mut plaintext)?;
    Ok(plaintext)
}

/// Encodes plaintext as PKCS#7-padded AES-256-CBC uppercase ASCII-hex.
///
/// Primarily used by tests and round-trip verification.
#[must_use]
pub fn encode_hex_aes256_cbc(plaintext: &[u8], key: &TabAesKey) -> Vec<u8> {
    let pad_len = AES_BLOCK_SIZE - (plaintext.len() % AES_BLOCK_SIZE);
    let mut padded = Vec::with_capacity(plaintext.len() + pad_len);
    padded.extend_from_slice(plaintext);
    padded.resize(plaintext.len() + pad_len, pad_len as u8);

    let round_keys = key_expansion(&key.key);
    let mut hex_out = Vec::with_capacity(padded.len() * 2);
    let mut prev_block = key.iv;

    for chunk in padded.as_chunks::<AES_BLOCK_SIZE>().0 {
        let mut block = [0u8; AES_BLOCK_SIZE];
        for (idx, (&pt, &prev)) in chunk.iter().zip(prev_block.iter()).enumerate() {
            block[idx] = pt ^ prev;
        }
        let encrypted = encrypt_block(block, &round_keys);
        prev_block = encrypted;

        for byte in encrypted {
            hex_out.push(HEX_UPPER[(byte >> 4) as usize]);
            hex_out.push(HEX_UPPER[(byte & 0x0F) as usize]);
        }
    }

    hex_out
}

/// Encrypts a single 16-byte block using FIPS-197 AES-256.
#[must_use]
pub fn aes256_encrypt_block(block: [u8; AES_BLOCK_SIZE], key: &[u8; AES256_KEY_SIZE]) -> [u8; 16] {
    let round_keys = key_expansion(key);
    encrypt_block(block, &round_keys)
}

/// Decrypts a single 16-byte block using FIPS-197 AES-256.
#[must_use]
pub fn aes256_decrypt_block(block: [u8; AES_BLOCK_SIZE], key: &[u8; AES256_KEY_SIZE]) -> [u8; 16] {
    let round_keys = key_expansion(key);
    decrypt_block(block, &round_keys)
}

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

fn decode_ascii_hex(hex_ascii: &[u8]) -> Result<Vec<u8>, DataError> {
    if hex_ascii.is_empty() {
        return Err(DataError::DecryptionFailed(
            "empty ciphertext payload".to_string(),
        ));
    }
    if !hex_ascii.len().is_multiple_of(2) {
        return Err(DataError::DecryptionFailed(format!(
            "odd ASCII-hex length {}",
            hex_ascii.len()
        )));
    }

    let mut out = Vec::with_capacity(hex_ascii.len() / 2);
    for (idx, pair) in hex_ascii.as_chunks::<2>().0.iter().enumerate() {
        let hi = hex_nibble(pair[0]).ok_or_else(|| {
            DataError::DecryptionFailed(format!(
                "invalid hex byte 0x{:02X} at offset {}",
                pair[0],
                idx * 2
            ))
        })?;
        let lo = hex_nibble(pair[1]).ok_or_else(|| {
            DataError::DecryptionFailed(format!(
                "invalid hex byte 0x{:02X} at offset {}",
                pair[1],
                idx * 2 + 1
            ))
        })?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[inline]
const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn unpad_pkcs7(buf: &mut Vec<u8>) -> Result<(), DataError> {
    let Some(&pad_byte) = buf.last() else {
        return Err(DataError::DecryptionFailed(
            "empty plaintext before PKCS#7 unpadding".to_string(),
        ));
    };
    let pad_len = usize::from(pad_byte);
    if pad_len == 0 || pad_len > AES_BLOCK_SIZE || pad_len > buf.len() {
        return Err(DataError::DecryptionFailed(format!(
            "invalid PKCS#7 padding byte 0x{pad_byte:02X}"
        )));
    }

    let start = buf.len() - pad_len;
    if !buf[start..].iter().all(|&b| b == pad_byte) {
        return Err(DataError::DecryptionFailed(
            "corrupt PKCS#7 padding sequence".to_string(),
        ));
    }

    buf.truncate(start);
    Ok(())
}

// --- FIPS-197 AES-256 core ---

const RCON: [u32; 8] = [
    0x0000_0000,
    0x0100_0000,
    0x0200_0000,
    0x0400_0000,
    0x0800_0000,
    0x1000_0000,
    0x2000_0000,
    0x4000_0000,
];

#[rustfmt::skip]
const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

#[rustfmt::skip]
const INV_SBOX: [u8; 256] = [
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38, 0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87, 0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d, 0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2, 0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16, 0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda, 0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a, 0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02, 0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea, 0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85, 0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89, 0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20, 0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31, 0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d, 0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0, 0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26, 0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
];

#[inline]
const fn sub_word(word: u32) -> u32 {
    let bytes = word.to_be_bytes();
    u32::from_be_bytes([
        SBOX[bytes[0] as usize],
        SBOX[bytes[1] as usize],
        SBOX[bytes[2] as usize],
        SBOX[bytes[3] as usize],
    ])
}

fn key_expansion(key: &[u8; AES256_KEY_SIZE]) -> [[u8; AES_BLOCK_SIZE]; AES256_ROUNDS + 1] {
    let mut words = [0u32; AES256_WORD_COUNT];
    for (i, word) in words.iter_mut().take(8).enumerate() {
        *word = u32::from_be_bytes([key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]]);
    }

    for i in 8..AES256_WORD_COUNT {
        let mut temp = words[i - 1];
        if i % 8 == 0 {
            temp = sub_word(temp.rotate_left(8)) ^ RCON[i / 8];
        } else if i % 8 == 4 {
            temp = sub_word(temp);
        }
        words[i] = words[i - 8] ^ temp;
    }

    let mut round_keys = [[0u8; AES_BLOCK_SIZE]; AES256_ROUNDS + 1];
    for (round, rk) in round_keys.iter_mut().enumerate() {
        for col in 0..4 {
            let bytes = words[round * 4 + col].to_be_bytes();
            rk[col * 4..col * 4 + 4].copy_from_slice(&bytes);
        }
    }
    round_keys
}

#[inline]
fn add_round_key(state: &mut [u8; AES_BLOCK_SIZE], round_key: &[u8; AES_BLOCK_SIZE]) {
    for (s, &k) in state.iter_mut().zip(round_key.iter()) {
        *s ^= k;
    }
}

#[inline]
fn sub_bytes(state: &mut [u8; AES_BLOCK_SIZE]) {
    for s in state.iter_mut() {
        *s = SBOX[*s as usize];
    }
}

#[inline]
fn inv_sub_bytes(state: &mut [u8; AES_BLOCK_SIZE]) {
    for s in state.iter_mut() {
        *s = INV_SBOX[*s as usize];
    }
}

#[inline]
fn shift_rows(state: &mut [u8; AES_BLOCK_SIZE]) {
    let t = *state;
    // Row 1: shift left by 1
    state[1] = t[5];
    state[5] = t[9];
    state[9] = t[13];
    state[13] = t[1];
    // Row 2: shift left by 2
    state[2] = t[10];
    state[6] = t[14];
    state[10] = t[2];
    state[14] = t[6];
    // Row 3: shift left by 3
    state[3] = t[15];
    state[7] = t[3];
    state[11] = t[7];
    state[15] = t[11];
}

#[inline]
fn inv_shift_rows(state: &mut [u8; AES_BLOCK_SIZE]) {
    let t = *state;
    // Row 1: shift right by 1
    state[1] = t[13];
    state[5] = t[1];
    state[9] = t[5];
    state[13] = t[9];
    // Row 2: shift right by 2
    state[2] = t[10];
    state[6] = t[14];
    state[10] = t[2];
    state[14] = t[6];
    // Row 3: shift right by 3
    state[3] = t[7];
    state[7] = t[11];
    state[11] = t[15];
    state[15] = t[3];
}

#[inline]
const fn xtime(x: u8) -> u8 {
    (x << 1) ^ if (x & 0x80) != 0 { 0x1b } else { 0 }
}

#[inline]
const fn mul2(x: u8) -> u8 {
    xtime(x)
}

#[inline]
const fn mul3(x: u8) -> u8 {
    mul2(x) ^ x
}

#[inline]
const fn mul9(x: u8) -> u8 {
    let x2 = xtime(x);
    let x4 = xtime(x2);
    let x8 = xtime(x4);
    x8 ^ x
}

#[inline]
const fn mul11(x: u8) -> u8 {
    let x2 = xtime(x);
    let x4 = xtime(x2);
    let x8 = xtime(x4);
    x8 ^ x2 ^ x
}

#[inline]
const fn mul13(x: u8) -> u8 {
    let x2 = xtime(x);
    let x4 = xtime(x2);
    let x8 = xtime(x4);
    x8 ^ x4 ^ x
}

#[inline]
const fn mul14(x: u8) -> u8 {
    let x2 = xtime(x);
    let x4 = xtime(x2);
    let x8 = xtime(x4);
    x8 ^ x4 ^ x2
}

fn mix_columns(state: &mut [u8; AES_BLOCK_SIZE]) {
    for col in state.as_chunks_mut::<4>().0 {
        let [s0, s1, s2, s3] = *col;
        col[0] = mul2(s0) ^ mul3(s1) ^ s2 ^ s3;
        col[1] = s0 ^ mul2(s1) ^ mul3(s2) ^ s3;
        col[2] = s0 ^ s1 ^ mul2(s2) ^ mul3(s3);
        col[3] = mul3(s0) ^ s1 ^ s2 ^ mul2(s3);
    }
}

fn inv_mix_columns(state: &mut [u8; AES_BLOCK_SIZE]) {
    for col in state.as_chunks_mut::<4>().0 {
        let [s0, s1, s2, s3] = *col;
        col[0] = mul14(s0) ^ mul11(s1) ^ mul13(s2) ^ mul9(s3);
        col[1] = mul9(s0) ^ mul14(s1) ^ mul11(s2) ^ mul13(s3);
        col[2] = mul13(s0) ^ mul9(s1) ^ mul14(s2) ^ mul11(s3);
        col[3] = mul11(s0) ^ mul13(s1) ^ mul9(s2) ^ mul14(s3);
    }
}

fn encrypt_block(
    mut state: [u8; AES_BLOCK_SIZE],
    round_keys: &[[u8; AES_BLOCK_SIZE]; AES256_ROUNDS + 1],
) -> [u8; AES_BLOCK_SIZE] {
    add_round_key(&mut state, &round_keys[0]);
    for rk in &round_keys[1..AES256_ROUNDS] {
        sub_bytes(&mut state);
        shift_rows(&mut state);
        mix_columns(&mut state);
        add_round_key(&mut state, rk);
    }
    sub_bytes(&mut state);
    shift_rows(&mut state);
    add_round_key(&mut state, &round_keys[AES256_ROUNDS]);
    state
}

fn decrypt_block(
    mut state: [u8; AES_BLOCK_SIZE],
    round_keys: &[[u8; AES_BLOCK_SIZE]; AES256_ROUNDS + 1],
) -> [u8; AES_BLOCK_SIZE] {
    add_round_key(&mut state, &round_keys[AES256_ROUNDS]);
    for rk in round_keys[1..AES256_ROUNDS].iter().rev() {
        inv_shift_rows(&mut state);
        inv_sub_bytes(&mut state);
        add_round_key(&mut state, rk);
        inv_mix_columns(&mut state);
    }
    inv_shift_rows(&mut state);
    inv_sub_bytes(&mut state);
    add_round_key(&mut state, &round_keys[0]);
    state
}
