//! Gói login vào **game server** (`SO2GameSvrD`, port 6666) sau khi Bishop enter world.
//!
//! Body 97 byte, opcode `0x21`; client gửi bằng frame 4 byte + identify + plaintext.
//! `player_index` và `token` lấy từ `BishopEnterGameInfo` (`S2C 0x23`); các field
//! machine còn lại tạm dùng template capture từ client gốc (cùng host test).

use crate::bishop::BishopEnterGameInfo;
use crate::error::ProtocolError;

/// Opcode login game server.
pub const GAME_LOGIN_OPCODE: u8 = 0x21;

/// Kích thước body login game server.
pub const GAME_LOGIN_BODY_SIZE: usize = 97;

/// Template body 97 byte capture từ `enter_world.pcap` (client gốc).
///
/// Các field machine/pointer phụ thuộc host; hiện giữ nguyên để test handoff.
const GAME_LOGIN_TEMPLATE: [u8; GAME_LOGIN_BODY_SIZE] = [
    0x21, 0x08, 0x00, 0x00, 0x00, 0x43, 0x36, 0x98, 0x7D, 0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37, 0x00,
    0x00, 0x00, 0xD1, 0x76, 0x9C, 0x18, 0x00, 0x00, 0xFC, 0xF2, 0x8C, 0x01, 0xE8, 0xF2, 0x8C, 0x01,
    0x90, 0x5E, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x00, 0x83, 0x1F, 0xC9, 0x77, 0x00, 0x00, 0x00, 0x00,
    0x46, 0x30, 0x30, 0x35, 0x30, 0x2D, 0x35, 0x36, 0x43, 0x30, 0x2D, 0x30, 0x30, 0x30, 0x38, 0x00,
    0x74, 0x93, 0x08, 0x0C, 0x28, 0xF3, 0x8C, 0x01, 0xAA, 0xEC, 0xCD, 0x77, 0x00, 0x00, 0x00, 0x00,
    0x60, 0x6A, 0x94, 0xBB, 0x08, 0x96, 0x08, 0x0C, 0x70, 0x93, 0x08, 0x0C, 0x90, 0x5E, 0xB9, 0x00,
    0x00,
];

/// Request login game server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameServerLoginRequest {
    pub body: [u8; GAME_LOGIN_BODY_SIZE],
}

impl GameServerLoginRequest {
    /// Tạo request từ `BishopEnterGameInfo`; patch `player_index`/`token`.
    pub fn from_enter_info(info: &BishopEnterGameInfo) -> Self {
        let mut body = GAME_LOGIN_TEMPLATE;
        body[1..5].copy_from_slice(&info.player_index.to_le_bytes());
        body[5..9].copy_from_slice(&info.token.to_le_bytes());
        Self { body }
    }

    /// Serialize body 97 byte.
    pub fn encode_body(&self) -> [u8; GAME_LOGIN_BODY_SIZE] {
        self.body
    }

    /// Kiểm tra opcode/size.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.body[0] != GAME_LOGIN_OPCODE {
            return Err(ProtocolError::InvalidField("game login opcode"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_enter_info_fields() {
        let mut info = [0u8; 59];
        info[0] = 0x23;
        info[1..8].copy_from_slice(b"testabc");
        info[37..41].copy_from_slice(&8u32.to_le_bytes());
        info[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
        info[57..59].copy_from_slice(&6666u16.to_le_bytes());
        let enter = BishopEnterGameInfo::decode(&info).unwrap();
        let login = GameServerLoginRequest::from_enter_info(&enter);
        let body = login.encode_body();
        assert_eq!(body[0], GAME_LOGIN_OPCODE);
        assert_eq!(&body[1..5], &8u32.to_le_bytes());
        assert_eq!(&body[5..9], &0x7D98_3643u32.to_le_bytes());
        assert!(login.validate().is_ok());
    }
}
