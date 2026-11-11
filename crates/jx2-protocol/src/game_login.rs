//! Gói login vào **game server** (`SO2GameSvrD`, port 6666) sau khi Bishop enter world.
//!
//! Body **97 byte** (`g_nProtocolSize[0x21 - 0x1F] = 97`), opcode `0x21`, gửi bằng
//! frame 4 byte + identify + plaintext payload.
//!
//! ## Layout (đã kiểm chứng bằng differential probe trên server thật)
//!
//! | Offset | Kiểu | Field | Nguồn |
//! | :---: | :--- | :--- | :--- |
//! | `+0x00` | `u8` | `0x21` | hằng số |
//! | `+0x01` | `u32` | `player_index` | `BishopEnterGameInfo::player_index` |
//! | `+0x05` | `u32` | `token` | `BishopEnterGameInfo::token` |
//! | `+0x09` | `u8[6]` | `mac` | `BishopEnterGameInfo::mac` |
//! | `+0x0F` | `u8[82]` | padding | **zero** — server bỏ qua |
//!
//! Bằng chứng (probe trên `thanh1/rustabc1`, mỗi variant một phiên Bishop mới):
//!
//! | Variant | Kết quả |
//! | :--- | :--- |
//! | baseline | accepted (0x22, 3825B) |
//! | zero `0x0F..0x61` | **accepted** |
//! | zero 6 byte MAC | rejected |
//! | MAC khác (`02:11:22:33:44:55`) | rejected |
//! | dựng lại từ `enter_info` (zero toàn bộ + MAC từ S2C 0x23) | **accepted** |
//!
//! Kết luận: chỉ `player_index`, `token` và `mac` được server kiểm tra; toàn bộ
//! phần còn lại (machine id, pointer, tail) là rác phía client và có thể để 0.
//! Nhờ vậy body **portable**, không cần template capture từ máy khác.

use crate::bishop::BishopEnterGameInfo;
use crate::error::ProtocolError;

/// Opcode login game server.
pub const GAME_LOGIN_OPCODE: u8 = 0x21;

/// Kích thước body login game server.
pub const GAME_LOGIN_BODY_SIZE: usize = 97;

/// Offset `player_index`.
pub const GAME_LOGIN_OFFSET_PLAYER_INDEX: usize = 0x01;

/// Offset `token`.
pub const GAME_LOGIN_OFFSET_TOKEN: usize = 0x05;

/// Offset MAC address.
pub const GAME_LOGIN_OFFSET_MAC: usize = 0x09;

/// Số byte MAC.
pub const GAME_LOGIN_MAC_SIZE: usize = 6;

/// Request login game server (body 97 byte).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameServerLoginRequest {
    pub body: [u8; GAME_LOGIN_BODY_SIZE],
}

impl GameServerLoginRequest {
    /// Dựng body từ `BishopEnterGameInfo`; mọi field khác để 0.
    pub fn from_enter_info(info: &BishopEnterGameInfo) -> Self {
        let mut body = [0u8; GAME_LOGIN_BODY_SIZE];
        body[0] = GAME_LOGIN_OPCODE;
        body[GAME_LOGIN_OFFSET_PLAYER_INDEX..GAME_LOGIN_OFFSET_PLAYER_INDEX + 4]
            .copy_from_slice(&info.player_index.to_le_bytes());
        body[GAME_LOGIN_OFFSET_TOKEN..GAME_LOGIN_OFFSET_TOKEN + 4]
            .copy_from_slice(&info.token.to_le_bytes());
        body[GAME_LOGIN_OFFSET_MAC..GAME_LOGIN_OFFSET_MAC + GAME_LOGIN_MAC_SIZE]
            .copy_from_slice(&info.mac);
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

    fn enter_info() -> BishopEnterGameInfo {
        let mut raw = [0u8; 59];
        raw[0] = 0x23;
        raw[1..8].copy_from_slice(b"testabc");
        raw[33..37].copy_from_slice(&1u32.to_le_bytes());
        raw[37..41].copy_from_slice(&8u32.to_le_bytes());
        raw[41..45].copy_from_slice(&0x7D98_3643u32.to_le_bytes());
        raw[45..51].copy_from_slice(&[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
        raw[53..57].copy_from_slice(&[192, 168, 45, 130]);
        raw[57..59].copy_from_slice(&6666u16.to_le_bytes());
        BishopEnterGameInfo::decode(&raw).unwrap()
    }

    #[test]
    fn body_layout_matches_proven_wire_format() {
        let body = GameServerLoginRequest::from_enter_info(&enter_info()).encode_body();
        assert_eq!(body.len(), GAME_LOGIN_BODY_SIZE);
        assert_eq!(body[0], GAME_LOGIN_OPCODE);
        assert_eq!(&body[1..5], &8u32.to_le_bytes());
        assert_eq!(&body[5..9], &0x7D98_3643u32.to_le_bytes());
        assert_eq!(&body[9..15], &[0x00, 0x0C, 0x29, 0x35, 0xD5, 0x37]);
        assert!(
            body[0x0F..].iter().all(|&b| b == 0),
            "padding phải bằng 0 vì server bỏ qua"
        );
        assert!(GameServerLoginRequest::from_enter_info(&enter_info())
            .validate()
            .is_ok());
    }
}
