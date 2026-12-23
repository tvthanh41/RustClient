use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};
use crate::social::S2cPlayerShowChat;

/// Structured NPC dialogue view extracted from `S2C 0x28` (`S2cPlayerShowChat`).
/// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §2 & Addendum (2026-12-17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerShowChatDialogView {
    /// `msg_type == 0`: sequential `Talk` pages (`KUiInformation2`, `0x004be830`).
    Talk {
        pages: Vec<String>,
        str_ids: Vec<u32>,
        dw_param: u32,
        b_str_id: u8,
        b_callback: u8,
    },
    /// `msg_type == 1`: branching `Say` dialogue (`KUiMsgSel`, `0x004bebe0`).
    Say {
        dialog_param: u32,
        str_id: u32,
        question: String,
        options: Vec<String>,
    },
}

impl S2cPlayerShowChat {
    /// Interprets `S2C 0x28` as an NPC `Talk` (`msg_type == 0`) or `Say` (`msg_type == 1`) dialogue.
    #[must_use]
    pub fn as_dialog_view(&self) -> Option<PlayerShowChatDialogView> {
        match self.msg_type {
            0 => {
                let mut pages: Vec<String> = if self.msg.is_empty() && self.flag2 == 0 {
                    Vec::new()
                } else {
                    self.msg.split('|').map(str::to_owned).collect()
                };
                if self.flag2 > 0 && pages.len() > self.flag2 as usize {
                    pages.truncate(self.flag2 as usize);
                }
                // Legacy `0x004be98c` parses each `b_str_id != 0` page token via `atoi` -> `0x00457b40`.
                let str_ids = if self.flag1 != 0 {
                    pages
                        .iter()
                        .map(|p| p.trim().parse::<i32>().unwrap_or(0) as u32)
                        .collect()
                } else {
                    Vec::new()
                };
                Some(PlayerShowChatDialogView::Talk {
                    pages,
                    str_ids,
                    dw_param: self.color,
                    b_str_id: self.flag1,
                    b_callback: (self.reserved & 0x00ff) as u8,
                })
            }
            1 => {
                if self.flag1 != 0 {
                    // Legacy `0x004bed63`: LE `u32 str_id` at `+0x0e..+0x12`, pipe-separated options at `+0x12..`.
                    let str_id = if self.raw_msg_bytes.len() >= 4 {
                        u32::from_le_bytes([
                            self.raw_msg_bytes[0],
                            self.raw_msg_bytes[1],
                            self.raw_msg_bytes[2],
                            self.raw_msg_bytes[3],
                        ])
                    } else {
                        0
                    };
                    let tail = &self.raw_msg_bytes[4.min(self.raw_msg_bytes.len())..];
                    let trimmed = tail.strip_suffix(&[0]).unwrap_or(tail);
                    let decoded_tail = jx2_data::tcvn3_to_utf8(trimmed);
                    let options: Vec<String> = if decoded_tail.is_empty() {
                        Vec::new()
                    } else if self.flag2 > 0 {
                        decoded_tail
                            .split('|')
                            .take(self.flag2 as usize)
                            .map(str::to_owned)
                            .collect()
                    } else {
                        decoded_tail.split('|').map(str::to_owned).collect()
                    };
                    Some(PlayerShowChatDialogView::Say {
                        dialog_param: self.color,
                        str_id,
                        question: String::new(),
                        options,
                    })
                } else {
                    let mut parts = self.msg.split('|');
                    let question = parts.next().unwrap_or_default().to_owned();
                    let options: Vec<String> = if self.flag2 > 0 {
                        parts.take(self.flag2 as usize).map(str::to_owned).collect()
                    } else {
                        parts.map(str::to_owned).collect()
                    };
                    Some(PlayerShowChatDialogView::Say {
                        dialog_param: self.color,
                        str_id: 0,
                        question,
                        options,
                    })
                }
            }
            _ => None,
        }
    }
}

/// Countdown choice dialogue (`S2C_CountDownDialog`, Opcode `0x7c`, `CDC 0x7e KUiCountDown`).
///
/// Verified in `z_unpacked.exe` (`0x004e4090 -> 0x004bef70`, Addendum 2026-12-04):
/// - `+0x00`: `u8 opcode = 0x7c`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`)
/// - `+0x05..+0x07`: `u16 duration_or_flag`
/// - `+0x07..+0x0b`: `u32 callback_id`
/// - `+0x0b..`: `question|opt0|opt1|opt2` (up to 3 options, NUL-terminated TCVN3)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cCountDownDialog {
    pub duration_or_flag: u16,
    pub callback_id: u32,
    pub question: String,
    pub options: Vec<String>,
}

impl S2cCountDownDialog {
    pub const OPCODE: u8 = S2cOpcode::CountDownDialog as u8;
    pub const HEADER_SIZE: usize = 11;
    pub const MIN_PACKET_SIZE: usize = 12;
    pub const MAX_PACKET_SIZE: usize = 4096;
    pub const MAX_OPTIONS: usize = 3;

    #[must_use]
    pub fn new(
        duration_or_flag: u16,
        callback_id: u32,
        question: impl Into<String>,
        options: Vec<String>,
    ) -> Self {
        Self {
            duration_or_flag,
            callback_id,
            question: question.into(),
            options,
        }
    }
}

impl GamePacket for S2cCountDownDialog {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cCountDownDialog {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut combined = self.question.clone();
        for opt in self.options.iter().take(Self::MAX_OPTIONS) {
            combined.push('|');
            combined.push_str(opt);
        }
        let mut msg_bytes = jx2_data::utf8_to_tcvn3(&combined);
        msg_bytes.push(0);

        let total_len = Self::HEADER_SIZE + msg_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u16_le(self.duration_or_flag);
        writer.write_u32_le(self.callback_id);
        writer.write_bytes(&msg_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cCountDownDialog {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let duration_or_flag = reader.read_u16_le()?;
        let callback_id = reader.read_u32_le()?;
        let text_len = total_len - Self::HEADER_SIZE;
        let text = reader.read_fixed_tcvn3_str(text_len)?;

        let mut parts = text.split('|');
        let question = parts.next().unwrap_or_default().to_owned();
        let options = parts.take(Self::MAX_OPTIONS).map(str::to_owned).collect();

        Ok(Self {
            duration_or_flag,
            callback_id,
            question,
            options,
        })
    }
}

/// String/number input prompt (`S2C_CommonInputPrompt`, Opcode `0x6c`, 78 B, `KUiGetString`).
///
/// Verified in `z_unpacked.exe` (`0x004ed070`):
/// - `+0x00`: `u8 opcode = 0x6c`
/// - `+0x01`: `u8 input_kind` (`0` = string, `!= 0` = number)
/// - `+0x02..+0x06`: `u32 callback_id`
/// - `+0x06..+0x26`: `[u8; 32]` `title` (TCVN3 NUL-padded)
/// - `+0x26..+0x2a`: `i32 min_len_or_val`
/// - `+0x2a..+0x2e`: `i32 max_len_or_val`
/// - `+0x2e..+0x4e`: `[u8; 32]` `extra_reserved`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cCommonInputPrompt {
    pub input_kind: u8,
    pub callback_id: u32,
    pub title: String,
    pub min_len_or_val: i32,
    pub max_len_or_val: i32,
    pub extra_reserved: [u8; 32],
}

impl S2cCommonInputPrompt {
    pub const OPCODE: u8 = S2cOpcode::CommonInputPrompt as u8;
    pub const PACKET_SIZE: usize = 78;
    pub const TITLE_LEN: usize = 32;

    #[must_use]
    pub fn new(
        input_kind: u8,
        callback_id: u32,
        title: impl Into<String>,
        min_len_or_val: i32,
        max_len_or_val: i32,
    ) -> Self {
        Self {
            input_kind,
            callback_id,
            title: title.into(),
            min_len_or_val,
            max_len_or_val,
            extra_reserved: [0u8; 32],
        }
    }

    #[inline]
    pub const fn is_number(&self) -> bool {
        self.input_kind != 0
    }
}

impl GamePacket for S2cCommonInputPrompt {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cCommonInputPrompt {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.input_kind);
        writer.write_u32_le(self.callback_id);
        writer.write_fixed_tcvn3_str(&self.title, Self::TITLE_LEN);
        writer.write_i32_le(self.min_len_or_val);
        writer.write_i32_le(self.max_len_or_val);
        writer.write_fixed_array(self.extra_reserved);
        Ok(())
    }
}

impl DecodePacket for S2cCommonInputPrompt {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        let input_kind = reader.read_u8()?;
        let callback_id = reader.read_u32_le()?;
        let title = reader.read_fixed_tcvn3_str(Self::TITLE_LEN)?;
        let min_len_or_val = reader.read_i32_le()?;
        let max_len_or_val = reader.read_i32_le()?;
        let extra_reserved = reader.read_fixed_array::<32>()?;
        Ok(Self {
            input_kind,
            callback_id,
            title,
            min_len_or_val,
            max_len_or_val,
            extra_reserved,
        })
    }
}

/// String input submission (`C2S_CommonInputString`, Opcode `0x4c`).
///
/// Verified in `z_unpacked.exe` (`0x0050ba50`) and `SO2GameSvrD` (`0x0066a4b0`):
/// - `+0x00`: `u8 opcode = 0x4c`
/// - `+0x01..+0x05`: `u32 wLength` (`10 + bytes_with_nul.len()`)
/// - `+0x05..+0x09`: `u32 callback_id`
/// - `+0x09..+0x0b`: `u16 len_with_nul` (`1..=256`)
/// - `+0x0b..`: `tcvn3_bytes_with_nul`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sCommonInputString {
    pub callback_id: u32,
    pub text: String,
}

impl C2sCommonInputString {
    pub const OPCODE: u8 = C2sOpcode::CommonInputString as u8;
    pub const HEADER_SIZE: usize = 11;
    pub const MIN_PACKET_SIZE: usize = 12;
    pub const MAX_PACKET_SIZE: usize = 267;
    pub const MAX_TEXT_BYTES: usize = 255;

    #[must_use]
    pub fn new(callback_id: u32, text: impl Into<String>) -> Self {
        Self {
            callback_id,
            text: text.into(),
        }
    }
}

impl GamePacket for C2sCommonInputString {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCommonInputString {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut bytes_with_nul = jx2_data::utf8_to_tcvn3(&self.text);
        if bytes_with_nul.len() > Self::MAX_TEXT_BYTES {
            return Err(ProtocolError::PacketTooLarge {
                actual: Self::HEADER_SIZE + bytes_with_nul.len() + 1,
                max: Self::MAX_PACKET_SIZE,
            });
        }
        bytes_with_nul.push(0);

        let len_with_nul = bytes_with_nul.len();
        let total_len = Self::HEADER_SIZE + len_with_nul;
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u32_le(self.callback_id);
        writer.write_u16_le(len_with_nul as u16);
        writer.write_bytes(&bytes_with_nul);
        Ok(())
    }
}

impl DecodePacket for C2sCommonInputString {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Self::MAX_PACKET_SIZE,
        )?;
        let callback_id = reader.read_u32_le()?;
        let len_with_nul = reader.read_u16_le()? as usize;
        let expected_len = Self::HEADER_SIZE + len_with_nul;
        if expected_len != total_len {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: total_len,
                actual: expected_len,
            });
        }
        let text = reader.read_fixed_tcvn3_str(len_with_nul)?;
        Ok(Self { callback_id, text })
    }
}

/// Number input submission (`C2S_CommonInputNumber`, Opcode `0x4d`, 9 B).
///
/// Verified in `z_unpacked.exe` (`0x0050bb10`) and `SO2GameSvrD` (`0x0066a552`):
/// - `+0x00`: `u8 opcode = 0x4d`
/// - `+0x01..+0x05`: `u32 callback_id`
/// - `+0x05..+0x09`: `i32 value`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sCommonInputNumber {
    pub callback_id: u32,
    pub value: i32,
}

impl C2sCommonInputNumber {
    pub const OPCODE: u8 = C2sOpcode::CommonInputNumber as u8;
    pub const PACKET_SIZE: usize = 9;

    #[must_use]
    pub const fn new(callback_id: u32, value: i32) -> Self {
        Self { callback_id, value }
    }
}

impl GamePacket for C2sCommonInputNumber {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCommonInputNumber {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.callback_id);
        writer.write_i32_le(self.value);
        Ok(())
    }
}

impl DecodePacket for C2sCommonInputNumber {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        let callback_id = reader.read_u32_le()?;
        let value = reader.read_i32_le()?;
        Ok(Self { callback_id, value })
    }
}

/// Server-to-client script command (`S2C_DoScript`, Opcode `0x7a`).
///
/// Verified in `z_unpacked.exe` (`0x008f7774` / `0x004e3fa0`) and `SO2GameSvrD` (`0x006505a6`):
/// - `+0x00`: `u8 opcode = 0x7a`
/// - `+0x01..+0x05`: `u32 wLength` (`total_len - 1`, i.e. `script_bytes_with_nul.len() + 4`)
/// - `+0x05..`: NUL-terminated TCVN3 script string
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cDoScript {
    pub script: String,
}

impl S2cDoScript {
    pub const OPCODE: u8 = S2cOpcode::DoScript as u8;
    pub const HEADER_SIZE: usize = 5;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;

    #[must_use]
    pub fn new(script: impl Into<String>) -> Self {
        Self {
            script: script.into(),
        }
    }
}

impl GamePacket for S2cDoScript {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cDoScript {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut script_bytes = jx2_data::utf8_to_tcvn3(&self.script);
        script_bytes.push(0);

        let total_len = Self::HEADER_SIZE + script_bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_bytes(&script_bytes);
        Ok(())
    }
}

impl DecodePacket for S2cDoScript {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let script_len = total_len - Self::HEADER_SIZE;
        let script = reader.read_fixed_tcvn3_str(script_len)?;
        Ok(Self { script })
    }
}

/// Battlefield rank/report binary sync (`S2C 0x7a`, `z_unpacked.exe 0x004e3fa0 -> CDC 0x7c -> KUiBattle`).
/// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cBattleReportSync {
    pub payload: Vec<u8>,
}

impl S2cBattleReportSync {
    pub const OPCODE: u8 = S2cOpcode::DoScript as u8;
    pub const HEADER_SIZE: usize = 5;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 4096;

    #[must_use]
    pub fn new(payload: Vec<u8>) -> Self {
        Self { payload }
    }
}

impl GamePacket for S2cBattleReportSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cBattleReportSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let total_len = Self::HEADER_SIZE + self.payload.len();
        if total_len < Self::MIN_PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::MIN_PACKET_SIZE,
                actual: total_len,
            });
        }
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_bytes(&self.payload);
        Ok(())
    }
}

impl DecodePacket for S2cBattleReportSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let payload = reader.read_bytes(total_len - Self::HEADER_SIZE)?.to_vec();
        Ok(Self { payload })
    }
}

/// UI notice / banner sync (`S2C 0x9d`, Fixed 41 B).
/// Legacy anchor: `z_unpacked.exe 0x004ee0c0` (`char[32]` text + `param1` + `param2` -> `CDC 0xae`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cUiNoticeSync {
    pub text: String,
    pub param1: u32,
    pub param2: u32,
}

impl S2cUiNoticeSync {
    pub const OPCODE: u8 = S2cOpcode::UiNoticeSync as u8;
    pub const PACKET_SIZE: usize = 41;
}

impl GamePacket for S2cUiNoticeSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cUiNoticeSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_tcvn3_str(&self.text, 32);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        Ok(())
    }
}

impl DecodePacket for S2cUiNoticeSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            text: reader.read_fixed_tcvn3_str(32)?,
            param1: reader.read_u32_le()?,
            param2: reader.read_u32_le()?,
        })
    }
}

/// Countdown dialog choice (`C2S 0x53`, Fixed 6 B). Legacy anchor: `z_unpacked.exe 0x0041b164`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sCountDownChoice {
    pub choice: u8,
    pub param: u32,
}

impl C2sCountDownChoice {
    pub const OPCODE: u8 = C2sOpcode::CountDownChoice as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sCountDownChoice {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sCountDownChoice {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.choice);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sCountDownChoice {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            choice: reader.read_u8()?,
            param: reader.read_u32_le()?,
        })
    }
}
