use crate::codec::sbox::{CIPHER_ADD_CONST, SBOX, SBOX_SIZE};

/// LCG multiplier constant used by Kingsoft JX2 cipher (31 / 0x1F).
pub const LCG_MULTIPLIER: u32 = 0x1f;

/// LCG additive constant used by Kingsoft JX2 cipher (134,775,813 / 0x0808_8405).
pub const LCG_ADD_CONST: u32 = 0x0808_8405;

/// Kingsoft Stream Cipher Mode 0 engine.
///
/// Reverse-engineered directly from `rainbow.dll` (VA `0x10008fd0`) and `SO2GameSvrD` (offset `0xad096`).
///
/// It is an involutory stream cipher: calling `process` once encrypts data in-place,
/// and calling `process` again with the same initial key state restores the original data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KingsoftCipher {
    key: u32,
}

impl Default for KingsoftCipher {
    fn default() -> Self {
        Self::new(0)
    }
}

impl KingsoftCipher {
    /// Creates a new cipher engine initialized with the specified session key.
    #[inline]
    pub const fn new(initial_key: u32) -> Self {
        Self { key: initial_key }
    }

    /// Returns the current key state.
    #[inline]
    pub const fn key(&self) -> u32 {
        self.key
    }

    /// Overwrites the current key state.
    #[inline]
    pub fn set_key(&mut self, key: u32) {
        self.key = key;
    }

    /// Advances the key state using the Kingsoft LCG formula without encrypting data:
    /// `key = key * 31 + 134775813`
    #[inline]
    pub fn advance_key(&mut self) -> u32 {
        let old = self.key;
        self.key = old.wrapping_mul(LCG_MULTIPLIER).wrapping_add(LCG_ADD_CONST);
        self.key
    }

    /// Encrypts or decrypts a buffer in-place and advances the key state for the next packet.
    pub fn process(&mut self, data: &mut [u8]) {
        let length = data.len();
        let initial_key = self.key;
        let mut key = initial_key;

        let rem = length % 4;
        let mut dwords = length / 4;

        let mut offset = 0;

        // Process full 4-byte DWORDs
        while dwords > 0 {
            dwords -= 1;
            let idx = (dwords as u32).wrapping_add(key) as usize % SBOX_SIZE;
            key = SBOX[idx].wrapping_add(CIPHER_ADD_CONST);

            // Read 4 bytes as little-endian u32, XOR with key, write back
            let chunk = &mut data[offset..offset + 4];
            let val = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let encrypted = (val ^ key).to_le_bytes();
            chunk.copy_from_slice(&encrypted);

            offset += 4;
        }

        // Process remaining bytes (0..3 bytes)
        if rem > 0 {
            let idx = rem % SBOX_SIZE;
            key ^= SBOX[idx];

            let mut rem_count = rem;
            while rem_count > 0 {
                rem_count -= 1;
                data[offset] ^= (key & 0xff) as u8;
                offset += 1;
                key >>= 8;
            }
        }

        // Advance key state according to Kingsoft LCG formula
        self.key = initial_key.wrapping_mul(LCG_MULTIPLIER).wrapping_add(LCG_ADD_CONST);
    }

    /// Alias for [`process`] (since Kingsoft Stream Cipher Mode 0 is an involutory cipher).
    #[inline]
    pub fn encrypt(&mut self, data: &mut [u8]) {
        self.process(data);
    }

    /// Alias for [`process`] (since Kingsoft Stream Cipher Mode 0 is an involutory cipher).
    #[inline]
    pub fn decrypt(&mut self, data: &mut [u8]) {
        self.process(data);
    }
}

