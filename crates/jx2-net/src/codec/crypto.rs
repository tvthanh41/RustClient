use crate::codec::sbox::{CIPHER_ADD_CONST, SBOX, SBOX_SIZE};

/// LCG multiplier constant used by Kingsoft JX2 cipher (31 / 0x1F).
pub const LCG_MULTIPLIER: u32 = 0x1f;

/// LCG additive constant used by Kingsoft JX2 cipher (134,775,813 / 0x0808_8405).
pub const LCG_ADD_CONST: u32 = 0x0808_8405;

/// Cipher mode selector matching `rainbow.dll` (`0x1000a610`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum CipherMode {
    /// Mode 0: Kingsoft LCG + S-Box 5679 stream cipher (standard gameplay).
    #[default]
    Mode0 = 0,
    /// Mode 1: XOR with a per-packet pad derived from `MD5([first, last, "kvkaz", %x])`
    /// (used with `EASYCRYPT_ACCOUNT_BEGIN`).
    Mode1 = 1,
    /// Mode 2: Static 32-bit word XOR without key evolution.
    Mode2 = 2,
    /// Mode 3: 32-bit word XOR with LCG key evolution per packet.
    Mode3 = 3,
}

/// IdentifyCode mode selector matching `rainbow.dll` (`0x1000a710`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum IdentifyMode {
    /// Mode 0: IdentifyCode disabled on both send and recv.
    #[default]
    None = 0,
    /// Mode 1: IdentifyCode enabled on send only.
    SendOnly = 1,
    /// Mode 2: IdentifyCode enabled on recv only.
    RecvOnly = 2,
    /// Mode 3: IdentifyCode enabled on both send and recv.
    Both = 3,
}

impl IdentifyMode {
    /// Whether outbound packets must carry a generated IdentifyCode (send side).
    #[inline]
    pub const fn generates_identify(self) -> bool {
        matches!(self, Self::SendOnly | Self::Both)
    }

    /// Whether inbound packets must carry a verifiable IdentifyCode (receive side).
    #[inline]
    pub const fn verifies_identify(self) -> bool {
        matches!(self, Self::RecvOnly | Self::Both)
    }
}

/// Kingsoft Stream Cipher engine supporting Modes 0, 1, 2, and 3.
///
/// Reverse-engineered directly from `rainbow.dll` (VAs `0x10008fd0`, `0x10010ac0`, `0x10010e30`,
/// `0x10009140`, `0x1000a610`) and `SO2GameSvrD`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KingsoftCipher {
    mode: CipherMode,
    key: u32,
}

impl Default for KingsoftCipher {
    fn default() -> Self {
        Self::new(0)
    }
}

impl KingsoftCipher {
    /// Creates a new Mode 0 cipher engine initialized with the specified session key.
    #[inline]
    pub const fn new(initial_key: u32) -> Self {
        Self {
            mode: CipherMode::Mode0,
            key: initial_key,
        }
    }

    /// Creates a new cipher engine with an explicit cipher mode.
    #[inline]
    pub const fn with_mode(mode: CipherMode, initial_key: u32) -> Self {
        Self {
            mode,
            key: initial_key,
        }
    }

    /// Returns the active cipher mode.
    #[inline]
    pub const fn mode(&self) -> CipherMode {
        self.mode
    }

    /// Sets the active cipher mode.
    #[inline]
    pub fn set_mode(&mut self, mode: CipherMode) {
        self.mode = mode;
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

    /// Processes data in-place (alias for `encrypt`).
    #[inline]
    pub fn process(&mut self, data: &mut [u8]) {
        self.encrypt(data);
    }

    /// Encrypts a buffer in-place using the configured cipher mode.
    pub fn encrypt(&mut self, data: &mut [u8]) {
        match self.mode {
            CipherMode::Mode0 => self.process_mode0(data),
            CipherMode::Mode1 => encrypt_mode1(data, self.key),
            CipherMode::Mode2 => process_mode2_3(data, &mut self.key, false),
            CipherMode::Mode3 => process_mode2_3(data, &mut self.key, true),
        }
    }

    /// Decrypts a buffer in-place using the configured cipher mode.
    pub fn decrypt(&mut self, data: &mut [u8]) {
        match self.mode {
            CipherMode::Mode0 => self.process_mode0(data),
            CipherMode::Mode1 => decrypt_mode1(data, self.key),
            CipherMode::Mode2 => process_mode2_3(data, &mut self.key, false),
            CipherMode::Mode3 => process_mode2_3(data, &mut self.key, true),
        }
    }

    /// Process in-place using Mode 0 (LCG + SBOX).
    fn process_mode0(&mut self, data: &mut [u8]) {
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
        self.key = initial_key
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_ADD_CONST);
    }
}

/// Salt bytes in the Mode 1 key schedule (`rainbow.dll` data `0x10024ce8` / `0x10024cf4`).
pub const MODE1_KEY_SALT: &[u8; 5] = b"kvkaz";

/// Byte permutation applied to the complemented MD5 digest (`rainbow.dll` @ `0x10010d20`).
///
/// The binary swaps `(i*5 + j, i*5 - j + 4)` for `i in 0..4`, `j in 0..2` while `i != 3`,
/// which expands to the six pairs below.
pub const MODE1_PAD_SWAPS: [(usize, usize); 6] =
    [(0, 4), (1, 3), (5, 9), (6, 8), (10, 14), (11, 13)];

/// Builds the 16-byte Mode 1 XOR pad (`rainbow.dll` @ `0x10010d20`).
///
/// 1. `MD5([first, last, b"kvkaz", format!("{:x}", key)])` — `sprintf("%x", key)`
///    (lowercase hex, no padding, no NUL inside the hashed region).
/// 2. Complement every digest byte.
/// 3. Apply [`MODE1_PAD_SWAPS`].
pub fn mode1_pad(first: u8, last: u8, key: u32) -> [u8; 16] {
    let mut key_buf = Vec::with_capacity(2 + MODE1_KEY_SALT.len() + 8);
    key_buf.push(first);
    key_buf.push(last);
    key_buf.extend_from_slice(MODE1_KEY_SALT);
    key_buf.extend_from_slice(format!("{key:x}").as_bytes());

    let mut pad = md5_digest(&key_buf);
    for byte in pad.iter_mut() {
        *byte = !*byte;
    }
    for (a, b) in MODE1_PAD_SWAPS {
        pad.swap(a, b);
    }
    pad
}

/// Mode 1 Encryption: `rainbow.dll` @ `0x10010ac0`
pub fn encrypt_mode1(data: &mut [u8], key: u32) {
    let len = data.len();
    if len == 0 {
        return;
    }
    if len < 3 {
        for b in data.iter_mut() {
            *b = !*b;
        }
        return;
    }

    // 1. Pad uses the ORIGINAL first/last bytes.
    let pad = mode1_pad(data[0], data[len - 1], key);

    // 2. Complement both edges, then swap them.
    data[0] = !data[0];
    data[len - 1] = !data[len - 1];
    data.swap(0, len - 1);

    // 3. XOR the inner payload with the repeating 16-byte pad.
    for (i, b) in data[1..len - 1].iter_mut().enumerate() {
        *b ^= pad[i % 16];
    }
}

/// Mode 1 Decryption: `rainbow.dll` @ `0x10010e30`
pub fn decrypt_mode1(data: &mut [u8], key: u32) {
    let len = data.len();
    if len == 0 {
        return;
    }
    if len < 3 {
        for b in data.iter_mut() {
            *b = !*b;
        }
        return;
    }

    // 1. Swap the edges back, then complement them to recover the originals.
    data.swap(0, len - 1);
    data[0] = !data[0];
    data[len - 1] = !data[len - 1];

    // 2. Pad is derived from the restored first/last bytes.
    let pad = mode1_pad(data[0], data[len - 1], key);

    // 3. XOR is symmetric.
    for (i, b) in data[1..len - 1].iter_mut().enumerate() {
        *b ^= pad[i % 16];
    }
}

/// Mode 2 & Mode 3 word XOR: `rainbow.dll` @ `0x10009140`
fn process_mode2_3(data: &mut [u8], key: &mut u32, advance: bool) {
    let k = *key;
    let len = data.len();
    let dwords = len / 4;
    let rem = len % 4;

    for i in 0..dwords {
        let chunk = &mut data[i * 4..(i + 1) * 4];
        let val = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        chunk.copy_from_slice(&(val ^ k).to_le_bytes());
    }

    if rem > 0 {
        let offset = dwords * 4;
        let mut rem_k = k;
        for i in 0..rem {
            data[offset + i] ^= (rem_k & 0xff) as u8;
            rem_k >>= 8;
        }
    }

    if advance {
        *key = (*key)
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_ADD_CONST);
    }
}

/// Portable zero-dependency RFC 1321 MD5 message digest matching `rainbow.dll` (`0x10014ca0`).
pub fn md5_digest(input: &[u8]) -> [u8; 16] {
    let mut a: u32 = 0x6745_2301;
    let mut b: u32 = 0xefcd_ab89;
    let mut c: u32 = 0x98ba_dcfe;
    let mut d: u32 = 0x1032_5476;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }

        let mut aa = a;
        let mut bb = b;
        let mut cc = c;
        let mut dd = d;

        // Round 1
        let s1 = [7, 12, 17, 22];
        let k1: [u32; 16] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
            0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
            0xa679438e, 0x49b40821,
        ];
        for i in 0..16 {
            let f = (bb & cc) | (!bb & dd);
            let temp = dd;
            dd = cc;
            cc = bb;
            bb = bb.wrapping_add(
                aa.wrapping_add(f)
                    .wrapping_add(k1[i])
                    .wrapping_add(m[i])
                    .rotate_left(s1[i % 4]),
            );
            aa = temp;
        }

        // Round 2
        let s2 = [5, 9, 14, 20];
        let k2: [u32; 16] = [
            0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681,
            0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8,
            0x676f02d9, 0x8d2a4c8a,
        ];
        for i in 0..16 {
            let g = (bb & dd) | (cc & !dd);
            let idx = (1 + 5 * i) % 16;
            let temp = dd;
            dd = cc;
            cc = bb;
            bb = bb.wrapping_add(
                aa.wrapping_add(g)
                    .wrapping_add(k2[i])
                    .wrapping_add(m[idx])
                    .rotate_left(s2[i % 4]),
            );
            aa = temp;
        }

        // Round 3
        let s3 = [4, 11, 16, 23];
        let k3: [u32; 16] = [
            0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60,
            0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5,
            0x1fa27cf8, 0xc4ac5665,
        ];
        for i in 0..16 {
            let h = bb ^ cc ^ dd;
            let idx = (5 + 3 * i) % 16;
            let temp = dd;
            dd = cc;
            cc = bb;
            bb = bb.wrapping_add(
                aa.wrapping_add(h)
                    .wrapping_add(k3[i])
                    .wrapping_add(m[idx])
                    .rotate_left(s3[i % 4]),
            );
            aa = temp;
        }

        // Round 4
        let s4 = [6, 10, 15, 21];
        let k4: [u32; 16] = [
            0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d,
            0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235,
            0x2ad7d2bb, 0xeb86d391,
        ];
        for i in 0..16 {
            let i_func = cc ^ (bb | !dd);
            let idx = (7 * i) % 16;
            let temp = dd;
            dd = cc;
            cc = bb;
            bb = bb.wrapping_add(
                aa.wrapping_add(i_func)
                    .wrapping_add(k4[i])
                    .wrapping_add(m[idx])
                    .rotate_left(s4[i % 4]),
            );
            aa = temp;
        }

        a = a.wrapping_add(aa);
        b = b.wrapping_add(bb);
        c = c.wrapping_add(cc);
        d = d.wrapping_add(dd);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a.to_le_bytes());
    out[4..8].copy_from_slice(&b.to_le_bytes());
    out[8..12].copy_from_slice(&c.to_le_bytes());
    out[12..16].copy_from_slice(&d.to_le_bytes());
    out
}
