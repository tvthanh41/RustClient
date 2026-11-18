/// First transformation multiplier constant (0x0054_0C35 / 5,508,149).
pub const IDENTIFY_MUL_1: u32 = 0x0054_0c35;

/// First transformation additive constant (0x0808_8405 / 134,775,813).
pub const IDENTIFY_ADD_1: u32 = 0x0808_8405;

/// Second transformation multiplier constant (0x0063_EDFD / 6,548,989).
pub const IDENTIFY_MUL_2: u32 = 0x0063_edfd;

/// Second transformation additive constant (0x0032_D79D / 3,332,001).
pub const IDENTIFY_ADD_2: u32 = 0x0032_d79d;

/// Key evolution multiplier constant (0x0098_920D / 9,998,861).
pub const IDENTIFY_KEY_MUL: u32 = 0x0098_920d;

/// Key evolution additive constant (0x0808_8405 / 134,775,813).
pub const IDENTIFY_KEY_ADD: u32 = 0x0808_8405;

/// Generates the next 1-byte IdentifyCode and advances the key state.
///
/// Direct 1-to-1 reimplementation of `KSG_GenIdentifyCode` from `rainbow.dll` (VA `0x10009280`)
/// and `SO2GameSvrD` (`_Z19KSG_GenIdentifyCodePhPj`).
#[inline]
pub fn ksg_gen_identify_code(key: &mut u32) -> u8 {
    let k = *key;
    let c1 = (k.wrapping_mul(IDENTIFY_MUL_1).wrapping_add(IDENTIFY_ADD_1) & 0xff) as u8;
    let c2 = (((c1 as u32)
        .wrapping_mul(IDENTIFY_MUL_2)
        .wrapping_add(IDENTIFY_ADD_2))
        & 0xff) as u8;
    let code = c1 ^ c2;

    *key = k
        .wrapping_mul(IDENTIFY_KEY_MUL)
        .wrapping_add(IDENTIFY_KEY_ADD);
    code
}

/// Peeks what the next IdentifyCode will be without advancing the key state.
#[inline]
pub fn ksg_peek_identify_code(key: u32) -> u8 {
    let c1 = (key
        .wrapping_mul(IDENTIFY_MUL_1)
        .wrapping_add(IDENTIFY_ADD_1)
        & 0xff) as u8;
    let c2 = (((c1 as u32)
        .wrapping_mul(IDENTIFY_MUL_2)
        .wrapping_add(IDENTIFY_ADD_2))
        & 0xff) as u8;
    c1 ^ c2
}

/// Verifies whether the incoming IdentifyCode matches the expected value.
///
/// If valid, updates `key` to the next state and returns `true`.
/// If invalid, leaves `key` unchanged and returns `false`.
///
/// Direct 1-to-1 reimplementation of `KSG_VerifyIdentifyCode` from `rainbow.dll` (VA `0x10009320`)
/// and `SO2GameSvrD` (`_Z22KSG_VerifyIdentifyCodePhPj`).
#[inline]
pub fn ksg_verify_identify_code(code: u8, key: &mut u32) -> bool {
    let expected = ksg_peek_identify_code(*key);
    if expected == code {
        *key = (*key)
            .wrapping_mul(IDENTIFY_KEY_MUL)
            .wrapping_add(IDENTIFY_KEY_ADD);
        true
    } else {
        false
    }
}

/// Context state tracker for managing outgoing or incoming IdentifyCode sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentifyContext {
    key: u32,
}

impl Default for IdentifyContext {
    fn default() -> Self {
        Self::new(0)
    }
}

impl IdentifyContext {
    /// Creates a new IdentifyContext with initial key.
    #[inline]
    pub const fn new(initial_key: u32) -> Self {
        Self { key: initial_key }
    }

    /// Returns the current key.
    #[inline]
    pub const fn key(&self) -> u32 {
        self.key
    }

    /// Sets the current key.
    #[inline]
    pub fn set_key(&mut self, key: u32) {
        self.key = key;
    }

    /// Generates the next IdentifyCode byte and advances the internal key.
    #[inline]
    pub fn generate(&mut self) -> u8 {
        ksg_gen_identify_code(&mut self.key)
    }

    /// Verifies the received IdentifyCode against expected value.
    /// Advances key if valid; leaves key unchanged if invalid.
    #[inline]
    pub fn verify(&mut self, code: u8) -> bool {
        ksg_verify_identify_code(code, &mut self.key)
    }

    /// Computes the expected IdentifyCode without advancing the key.
    #[inline]
    pub fn peek(&self) -> u8 {
        ksg_peek_identify_code(self.key)
    }
}
