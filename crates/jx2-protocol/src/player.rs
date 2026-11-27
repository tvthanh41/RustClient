use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;

/// Sex of a `0x23` `S2C_PlayerNormalSync` identity byte (`KNpc+0xa9`).
///
/// Wire values are `1 = male`, `2 = female`: `FUN_004e2a90` copies `packet+0x07` to
/// `npc+0xa9` (`0x004e2bde..0x004e2be1`), the name builder treats `npc+0xa9 == 1` as male
/// (`0x0049aab3..0x0049aabd`), and the `FUN_00495660` four-way body-template factory stamps
/// `npc+0xa9 = 1` for the `STR_G_MAN_*` templates and `2` for the `STR_G_WOMAN_*` ones.
/// The packet field itself stays a raw `u8` so an anomalous legacy value never rejects
/// the whole spawn packet; interpret it through [`RoleSex::from_wire`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleSex {
    Male = 1,
    Female = 2,
}

impl RoleSex {
    /// Interprets the raw `0x23` `+0x07` sex byte.
    ///
    /// Returns `None` for `0` and every other non-wire value; the consumer decides the
    /// fallback. This is a pure interpretation helper — the packet field keeps the raw
    /// byte and no value is ever fabricated from it.
    #[inline]
    #[must_use]
    pub const fn from_wire(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Male),
            2 => Some(Self::Female),
            _ => None,
        }
    }
}

impl From<RoleSex> for u8 {
    #[inline]
    fn from(s: RoleSex) -> Self {
        s as u8
    }
}

/// Candidate currency/container block at the `0x23` tail `+0xf0..+0xf9` (Task-11-05-02).
///
/// The client applies it to `player+0x65f0` through `FUN_005a6d50`
/// (`z_unpacked.exe` `VA 0x004e2df9..0x004e2e21`: `kind = packet+0xf0`,
/// `value_lo = packet+0xf1`, `value_hi = packet+0xf5`), but no money-specific
/// reader has been proven yet. Do **not** expose this as authoritative currency
/// until unknown **U-6** closes (`REVIEW-Task-11-05.md` §4); the next probe is to
/// disassemble `FUN_005a6d50` and the `player+0x65f0` container and cross-check the
/// `SO2GameSvrD` packer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoneyCandidate {
    /// `+0xf0` candidate kind/tag byte (raw, semantics **U-6**).
    pub kind: u8,
    /// `+0xf1` candidate low dword (raw, semantics **U-6**).
    pub value_lo: u32,
    /// `+0xf5` candidate high dword (raw, semantics **U-6**).
    pub value_hi: u32,
}

impl MoneyCandidate {
    /// Writes the 9-byte block (`u8`, `u32`, `u32`, little-endian) at `+0xf0..+0xf9`.
    pub fn encode(&self, writer: &mut PacketWriter) {
        writer.write_u8(self.kind);
        writer.write_u32_le(self.value_lo);
        writer.write_u32_le(self.value_hi);
    }

    /// Reads the 9-byte block (`u8`, `u32`, `u32`, little-endian) at `+0xf0..+0xf9`.
    pub fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let kind = reader.read_u8()?;
        let value_lo = reader.read_u32_le()?;
        let value_hi = reader.read_u32_le()?;
        Ok(Self {
            kind,
            value_lo,
            value_hi,
        })
    }
}

/// Gói tin `S2C_PlayerNormalSync` (`0x23`, 273 bytes chuẩn 2021)
///
/// Identity header (`+0x07..+0x0c`) carries **three distinct bytes** per `FUN_004e2a90`
/// (`z_unpacked.exe`): `+0x07` sex (`KNpc+0xa9`), `+0x08` body-figure selector
/// (`KNpc+0xa8`), `+0x09` level (`KNpc+0xae`). **No five-element series is transmitted
/// by `0x23`** — the handler never reads one, so the old packed
/// `(sex & 0x0F) | (series << 4)` layout was wrong (review HIGH-1, `Task-11-05-01`).
///
/// The rest of the layout was re-derived from `FUN_004e2a90`: the client reads a
/// 5 x `u16` stat block at `+0x15..+0x1f`, then four 32-bit fields (`+0x1f`, `+0x23` =
/// current life via attribute 2, `+0x27`, `+0x2b` = current mana via attribute `0xf`),
/// three `u16` fields, the map block, the `+0x3f/+0x43` attribute-payload dwords
/// (**U-1**, review HIGH-2 — they are *not* money), the string blocks (stall name /
/// name / secondary name — **no title slot exists in `0x23`**, review MEDIUM-2), and
/// the named `+0xec..+0x110` tail. The previous `remain_point + 10 x u16 stats + PK` split
/// misaligned everything from `+0x15` onward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerNormalSync {
    pub player_id: u32,
    /// `+0x07` raw sex byte (`KNpc+0xa9`): wire `1 = male`, `2 = female`; other values
    /// are preserved verbatim (see [`RoleSex::from_wire`]).
    pub sex: u8,
    /// `+0x08` body-figure selector (`KNpc+0xa8`, `0..3`). The client's `FUN_00495660`
    /// template factory defaults out-of-range values to figure `0`; the decoder keeps
    /// the raw byte and the consumer clamps (`Task-11-06`).
    pub figure: u8,
    /// `+0x09` level byte (`KNpc+0xae`). The client sign-extends the byte into a
    /// word (`movsx cx, BYTE PTR [eax+0x9]`, `VA 0x004e2bea`) and indexes a
    /// 200-byte (100 x `u16`) per-camp row (`VA 0x004aa1ef/0x004aa1ff`), so the
    /// effective client type is signed and the supported range is `0..=99`.
    /// Rust keeps the raw `u8` unsigned (`u16::from`): identical for `0..=127`,
    /// deliberately different for `128..=255` (a range the client cannot index).
    /// The `Task-11-06` consumer decides the fallback for out-of-range bytes.
    pub level: u8,
    /// `m_Camp` (`+0x0a`).
    pub camp: u8,
    /// `+0x0b` raw byte. Never read by `FUN_004e2a90`
    /// (`z_unpacked.exe` `VA 0x004e2a90..0x004e3046`); kept for byte-exact framing.
    pub raw_0b: u8,
    /// `+0x0c` — forwarded to `FUN_0053cdc0(player+0x5da0, +0x0c)` and stored at
    /// `KNpc+0x210` (`z_unpacked.exe` `VA 0x004e2dc4..0x004e2de0`). Semantics
    /// unresolved; kept raw and never interpreted as gameplay state
    /// (review LOW-1, `Task-11-05-07`).
    pub aux_0c: u8,
    /// `+0x0d` low 32-bit experience dword (`-> KNpc+0x38a0`,
    /// `VA 0x004e2c5e`; review LOW-2, `Task-11-05-07`).
    pub exp_low: u32,
    /// `+0x11` high 32-bit experience dword (`-> KNpc+0x38a4`,
    /// `VA 0x004e2c67`). Two independent 32-bit fields, never one `i64`.
    pub exp_high: u32,
    /// Five `u16` stats at `+0x15..+0x1f` (semantics not individually confirmed).
    pub stat_15: u16,
    pub stat_17: u16,
    pub stat_19: u16,
    pub stat_1b: u16,
    pub stat_1d: u16,
    pub field_1f: u32,
    /// Current life (`+0x23`, applied as attribute 2 by the client).
    pub life: u32,
    pub field_27: u32,
    /// Current mana (`+0x2b`, applied as attribute `0xf` by the client).
    pub mana: u32,
    pub field_2f: u16,
    /// `+0x31` — applied as attribute `0x11` on the player-template container
    /// (`movsx ecx, WORD PTR [eax+0x31]` then `push 0x11`, `VA 0x004e2d8f..0x004e2d99`).
    /// Stored raw; never interpreted as gameplay state
    /// (review LOW-1, `Task-11-05-07`).
    pub attr_11_raw: u16,
    pub field_33: u16,
    // Vị trí không gian
    pub map_x: i32,
    pub map_y: i32,
    /// `+0x3d` one-hot player **state-flags word** (`z_unpacked.exe`
    /// `VA 0x004e2daa..0x004e2dbc` → `FUN_0050ab70`, `VA 0x0050ab70..0x0050adb3`;
    /// produced by `FUN_0064e624`, `SO2GameSvrD_unpacked.bin` `VA 0x0064907a`).
    /// **Not** a subworld selector — `0x22` `S2cSyncWorld::subworld_id` keeps that
    /// role (review M-1, `Task-11-05-13`). The client expands every wire bit into
    /// `KNpc+0x3598` entity flags (13 masks), the `KNpc+0xa9` sex byte (bit `0x1`,
    /// last write wins over `+0x07`) and the `KNpc+0x3a18` render bit (bit `0x1000`).
    /// See `jx2_world::sync::apply_player_state_flags` for the single shared mapping.
    pub state_flags: u16,
    /// `+0x3f` raw attribute-2 payload dword: the client pushes it as attribute `2` on
    /// the player-template container (`FUN_00500da0(player+0x200, 2, …)` at
    /// `VA 0x004e2e3f..0x004e2e4b`). Stored raw — the semantics are unresolved (**U-1**),
    /// so this is **not** money and must never be applied as life/mana/currency
    /// (review HIGH-2, `Task-11-05-02`). `TODO(FEAT-14-ATTRS)`: attribute-container consumer.
    pub attr_2_payload: u32,
    /// `+0x43` raw attribute-3 payload dword: the client pushes it as attribute `3` on the
    /// same container (`VA 0x004e2e59..0x004e2e68`). Raw semantics unresolved (**U-1**).
    /// `TODO(FEAT-14-ATTRS)`: attribute-container consumer.
    pub attr_3_payload: u32,
    // Chuỗi thông tin TCVN3 (tự động chuyển sang UTF-8)
    pub tong_name: String,
    pub tong_title: String,
    /// `+0x87` dword (guild figure/emblem word).
    pub tong_field: u32,
    /// `+0x8b` byte (guild flag).
    pub tong_flag: u8,
    /// `+0x8c..+0xac` **stall name**: the client `strcpy`s this into `KNpc+0x1ec`
    /// (`m_szStallName`, copied length at `npc+0x20c`) — the same buffer `0x24`
    /// `+0xeb` fills (`VA 0x004e2eb9..0x004e2ee6`). **`0x23` carries no title**: a
    /// player title arrives only through `0x24` `+0x10b` (`KNpc+0x33f4`), so this
    /// field must never be presented as one (review MEDIUM-2, `Task-11-05-03`).
    pub stall_name: String,
    /// `+0xac..+0xcc` display name: the client `strcpy`s it into `KNpc+0x84`
    /// (`m_szName`, copied length at `npc+0xa4`) — the same buffer `0x24` `+0x12b`
    /// fills (`VA 0x004e2b8f..0x004e2bc3`).
    pub name: String,
    /// `+0xcc..+0xec` **secondary name**: the client copies it into `KNpc+0x2ac`
    /// through `FUN_004abc00` (`VA 0x004e2eec..0x004e2ef8`, body
    /// `VA 0x004abc07..0x004abc2b`: NULL-source early return, `strncpy(32)` +
    /// forced `+0x2cb` NUL ⇒ ≤31 encoded bytes) — the same slot as `0x24` `+0xcb`
    /// (`VA 0x004e3a15`). Not a "nickname": it shares the dedicated
    /// secondary-name buffer and carries no title semantics (the `0x24` title
    /// uses the same idiom with `npc[0x3413] = 0` at `VA 0x004e323b`).
    /// Rust decodes all 32 wire bytes up to the first NUL; its encoder reserves
    /// the last byte for NUL. A received non-terminated field is preserved in
    /// the decoded String, whereas the client truncates it to 31 bytes.
    /// **U-7 resolved** (`docs/evidence/overhead-nameplate-and-stall-draw.md` claim 11):
    /// overhead stall banner text read by `0x004abba0` and drawn by `KNpcRes::PaintStall`
    /// (`0x004f98d0`) via `jx2-world::nameplate::build_overhead` when `stall_state > 0`.
    pub secondary_name: String,
    /// `+0xec` feature-flag word: seven **global** booleans the client reads at
    /// `ds:0x9be5f9/fa/fb/fd/60a/610/614` (bits 0,1,2,4,5,6,7). These are global
    /// feature flags, **not** `WorldEntity.entity_flags`; the raw word is stored and
    /// never OR-ed into the entity flag set (`Task-11-05-02` §4.6).
    /// `SO2GameSvrD` packs **eight** bits (`0x1..0x80`,
    /// `VA 0x006490e4..0x006491cd`) while the `0x23` handler latches the seven
    /// above; the raw word keeps the packed bit 3 (`0x08`) intact.
    /// `TODO(FEAT-13-COMBAT)`: global feature-flag consumer (`ds:0x9be5f9..0x9be614`).
    pub feature_flags: u16,
    /// `+0xee` player state word (`[player+0x6660]`, `VA 0x004e2de9..0x004e2df3`).
    /// The client widens the wire word with `movsx` into a signed dword, so a
    /// future consumer must reinterpret the stored raw `u16` as `i16 as i32`
    /// (values `>= 0x8000` are negative in `[player+0x6660]`). The raw `u16`
    /// store is deliberate for byte-exact round-tripping.
    /// `TODO(FEAT-13-COMBAT)`: player state-word consumer (`[player+0x6660]`).
    pub player_word_ee: u16,
    /// `+0xf0..+0xf9` candidate currency/container block applied to `player+0x65f0`
    /// through `FUN_005a6d50` (`VA 0x004e2df9..0x004e2e21`). **Candidate only (U-6)** —
    /// no money-specific reader has been proven, so this is not authoritative money.
    pub money_candidate: MoneyCandidate,
    /// `+0xf9` stat dword -> `KNpc+0x38cc` (`VA 0x004e2d04`).
    /// `TODO(FEAT-14-ATTRS)`: FEAT-14 stat panel.
    pub stat_f9: u32,
    /// `+0xfd` stat dword -> `KNpc+0x38d4` (`VA 0x004e2d16`). The client writes the same
    /// slot again with `+0x101` (`VA 0x004e2d28`), so only the **last** write is
    /// observable; this raw field survives for byte-exact round-tripping and the
    /// entity mirror keeps the net value (`stat_d4`).
    pub stat_fd: u32,
    /// `+0x101` stat dword -> `KNpc+0x38d4` (second write to the same slot; last write wins).
    pub stat_101: u32,
    /// `+0x105` stat dword -> `KNpc+0x38d8` (`VA 0x004e2d3a`); the client overwrites the
    /// slot again with `+0x109` (`VA 0x004e2d4c`).
    pub stat_105: u32,
    /// `+0x109` stat dword -> `KNpc+0x38d8` (second write to the same slot; last write wins).
    pub stat_109: u32,
    /// `+0x10d` dword -> `KNpc+0x264` (`VA 0x004e2f00`); the same slot `0x24` `+0x7a`
    /// fills. Consumed by `jx2-world::relation` rows 10–12 (`WorldEntity::tong_name_id`).
    pub tong_name_id: u32,
}

impl GamePacket for S2cPlayerNormalSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x23
    }
}

impl EncodePacket for S2cPlayerNormalSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        // wLength tại +0x01: 272 (0x0110)
        writer.write_u16_le(272);
        writer.write_u32_le(self.player_id);
        // Identity header: sex +0x07, figure +0x08, level +0x09 (distinct bytes).
        writer.write_u8(self.sex);
        writer.write_u8(self.figure);
        writer.write_u8(self.level);
        writer.write_u8(self.camp);
        writer.write_u8(self.raw_0b);
        writer.write_u8(self.aux_0c);
        writer.write_u32_le(self.exp_low);
        writer.write_u32_le(self.exp_high);

        writer.write_u16_le(self.stat_15);
        writer.write_u16_le(self.stat_17);
        writer.write_u16_le(self.stat_19);
        writer.write_u16_le(self.stat_1b);
        writer.write_u16_le(self.stat_1d);

        writer.write_u32_le(self.field_1f);
        writer.write_u32_le(self.life);
        writer.write_u32_le(self.field_27);
        writer.write_u32_le(self.mana);
        writer.write_u16_le(self.field_2f);
        writer.write_u16_le(self.attr_11_raw);
        writer.write_u16_le(self.field_33);

        // Map block
        writer.write_i32_le(self.map_x);
        writer.write_i32_le(self.map_y);
        // `+0x3d` state-flags word (one-hot player state, not a subworld id).
        writer.write_u16_le(self.state_flags);

        // Raw attribute payload dwords at +0x3f/+0x43 (U-1; not money).
        writer.write_u32_le(self.attr_2_payload);
        writer.write_u32_le(self.attr_3_payload);

        // Fixed char[32] strings
        writer.write_fixed_tcvn3_str(&self.tong_name, 32);
        writer.write_fixed_tcvn3_str(&self.tong_title, 32);
        writer.write_u32_le(self.tong_field);
        writer.write_u8(self.tong_flag);
        writer.write_fixed_tcvn3_str(&self.stall_name, 32); // +0x8c..+0xac
        writer.write_fixed_tcvn3_str(&self.name, 32); // +0xac..+0xcc
        writer.write_fixed_tcvn3_str(&self.secondary_name, 32); // +0xcc..+0xec

        // Named tail +0xec..+0x110 (37 bytes; was the opaque extended_fields blob).
        writer.write_u16_le(self.feature_flags);
        writer.write_u16_le(self.player_word_ee);
        self.money_candidate.encode(writer);
        writer.write_u32_le(self.stat_f9);
        writer.write_u32_le(self.stat_fd);
        writer.write_u32_le(self.stat_101);
        writer.write_u32_le(self.stat_105);
        writer.write_u32_le(self.stat_109);
        writer.write_u32_le(self.tong_name_id);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerNormalSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x23 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x23,
                actual: opcode as usize,
            });
        }
        let w_len = reader.read_u16_le()?;
        if w_len != 272 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 272,
                actual: w_len as usize,
            });
        }
        let player_id = reader.read_u32_le()?;
        // Identity header: three distinct bytes; no series byte exists on the wire.
        let sex = reader.read_u8()?;
        let figure = reader.read_u8()?;
        let level = reader.read_u8()?;
        let camp = reader.read_u8()?;
        let raw_0b = reader.read_u8()?;
        let aux_0c = reader.read_u8()?;
        let exp_low = reader.read_u32_le()?;
        let exp_high = reader.read_u32_le()?;

        let stat_15 = reader.read_u16_le()?;
        let stat_17 = reader.read_u16_le()?;
        let stat_19 = reader.read_u16_le()?;
        let stat_1b = reader.read_u16_le()?;
        let stat_1d = reader.read_u16_le()?;

        let field_1f = reader.read_u32_le()?;
        let life = reader.read_u32_le()?;
        let field_27 = reader.read_u32_le()?;
        let mana = reader.read_u32_le()?;
        let field_2f = reader.read_u16_le()?;
        let attr_11_raw = reader.read_u16_le()?;
        let field_33 = reader.read_u16_le()?;

        let map_x = reader.read_i32_le()?;
        let map_y = reader.read_i32_le()?;
        let state_flags = reader.read_u16_le()?;

        // Raw attribute payload dwords at +0x3f/+0x43 (U-1; not money).
        let attr_2_payload = reader.read_u32_le()?;
        let attr_3_payload = reader.read_u32_le()?;

        let tong_name = reader.read_fixed_tcvn3_str(32)?;
        let tong_title = reader.read_fixed_tcvn3_str(32)?;
        let tong_field = reader.read_u32_le()?;
        let tong_flag = reader.read_u8()?;
        let stall_name = reader.read_fixed_tcvn3_str(32)?;
        let name = reader.read_fixed_tcvn3_str(32)?;
        let secondary_name = reader.read_fixed_tcvn3_str(32)?;

        // Named tail +0xec..+0x110 (37 bytes; was the opaque extended_fields blob).
        let feature_flags = reader.read_u16_le()?;
        let player_word_ee = reader.read_u16_le()?;
        let money_candidate = MoneyCandidate::decode(reader)?;
        let stat_f9 = reader.read_u32_le()?;
        let stat_fd = reader.read_u32_le()?;
        let stat_101 = reader.read_u32_le()?;
        let stat_105 = reader.read_u32_le()?;
        let stat_109 = reader.read_u32_le()?;
        let tong_name_id = reader.read_u32_le()?;

        Ok(Self {
            player_id,
            sex,
            figure,
            level,
            camp,
            raw_0b,
            aux_0c,
            exp_low,
            exp_high,
            stat_15,
            stat_17,
            stat_19,
            stat_1b,
            stat_1d,
            field_1f,
            life,
            field_27,
            mana,
            field_2f,
            attr_11_raw,
            field_33,
            map_x,
            map_y,
            state_flags,
            attr_2_payload,
            attr_3_payload,
            tong_name,
            tong_title,
            tong_field,
            tong_flag,
            stall_name,
            name,
            secondary_name,
            feature_flags,
            player_word_ee,
            money_candidate,
            stat_f9,
            stat_fd,
            stat_101,
            stat_105,
            stat_109,
            tong_name_id,
        })
    }
}

/// Gói tin `S2C_PlayerAttrSync` (`0x32`, 6 bytes)
///
/// Đồng bộ giá trị 1 thuộc tính đơn lẻ của người chơi (Sinh lực, Nội lực, Thể lực, v.v.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerAttrSync {
    pub attr_id: u8,
    pub value: i32,
}

impl S2cPlayerAttrSync {
    /// Exposes the learned-skill subtype of the short player attribute sync. Legacy anchor: 0x004e7c16.
    #[must_use]
    pub fn learned_skill_delta(&self) -> Option<(u16, u16)> {
        if self.attr_id != 3 {
            return None;
        }
        let b = self.value.to_le_bytes();
        Some((
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
        ))
    }
}

impl GamePacket for S2cPlayerAttrSync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x32
    }
}

impl EncodePacket for S2cPlayerAttrSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.attr_id);
        writer.write_i32_le(self.value);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerAttrSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x32 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x32,
                actual: opcode as usize,
            });
        }
        let attr_id = reader.read_u8()?;
        let value = reader.read_i32_le()?;
        Ok(Self { attr_id, value })
    }
}

/// Gói tin `S2C_PlayerAttr2Sync` (`0x33`, 10 bytes)
///
/// Đồng bộ cặp 2 giá trị thuộc tính (ví dụ: `(CurrentLife, MaxLife)` hoặc `(CurrentMana, MaxMana)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerAttr2Sync {
    pub sub_type: u8,
    pub val1: i32,
    pub val2: i32,
}

impl GamePacket for S2cPlayerAttr2Sync {
    #[inline]
    fn opcode(&self) -> u8 {
        0x33
    }
}

impl EncodePacket for S2cPlayerAttr2Sync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u8(self.sub_type);
        writer.write_i32_le(self.val1);
        writer.write_i32_le(self.val2);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerAttr2Sync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x33 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x33,
                actual: opcode as usize,
            });
        }
        let sub_type = reader.read_u8()?;
        let val1 = reader.read_i32_le()?;
        let val2 = reader.read_i32_le()?;
        Ok(Self {
            sub_type,
            val1,
            val2,
        })
    }
}

/// Gói tin `C2S_PlayerAddProperty` (`0x28`, 11 bytes)
///
/// Client gửi lệnh phân bổ điểm tiềm năng vào 5 thuộc tính:
/// Sức mạnh, Thân pháp, Gân cốt, Nội công, Linh hoạt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerAddProperty {
    pub add_strength: i16,
    pub add_vitality: i16,
    pub add_dexterity: i16,
    pub add_energy: i16,
    pub add_insight: i16,
}

impl C2sPlayerAddProperty {
    /// Khởi tạo gói tin cộng điểm tiềm năng kèm kiểm tra điều kiện an toàn
    /// theo GameServer (mỗi giá trị cộng thêm phải >= 0 và < 1000 như tại VA 0x006681fa).
    /// Thứ tự thuộc tính trong SO2GameSvrD @ 0x006681d8:
    /// 0: Sức mạnh (Strength, +0x01), 1: Gân cốt (Vitality, +0x03),
    /// 2: Thân pháp (Dexterity, +0x05), 3: Nội công (Energy, +0x07), 4: Linh hoạt (Insight, +0x09).
    pub fn new(
        add_strength: i16,
        add_vitality: i16,
        add_dexterity: i16,
        add_energy: i16,
        add_insight: i16,
    ) -> Result<Self, ProtocolError> {
        let vals = [
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        ];
        for &v in &vals {
            if !(0..1000).contains(&v) {
                return Err(ProtocolError::InvalidField(
                    "add property value must be in range 0..1000",
                ));
            }
        }
        Ok(Self {
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        })
    }
}

impl GamePacket for C2sPlayerAddProperty {
    #[inline]
    fn opcode(&self) -> u8 {
        0x28
    }
}

impl EncodePacket for C2sPlayerAddProperty {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_i16_le(self.add_strength);
        writer.write_i16_le(self.add_vitality);
        writer.write_i16_le(self.add_dexterity);
        writer.write_i16_le(self.add_energy);
        writer.write_i16_le(self.add_insight);
        Ok(())
    }
}

impl DecodePacket for C2sPlayerAddProperty {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let opcode = reader.read_u8()?;
        if opcode != 0x28 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x28,
                actual: opcode as usize,
            });
        }
        let add_strength = reader.read_i16_le()?;
        let add_vitality = reader.read_i16_le()?;
        let add_dexterity = reader.read_i16_le()?;
        let add_energy = reader.read_i16_le()?;
        let add_insight = reader.read_i16_le()?;
        Ok(Self {
            add_strength,
            add_vitality,
            add_dexterity,
            add_energy,
            add_insight,
        })
    }
}
