use crate::codec::{
    read_c2s_variable_u32_header, read_s2c_variable_u32_header, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter,
};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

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

/// Anti-addiction / playtime fatigue block at `S2C 0x23` tail `+0xf0..+0xf9`.
///
/// Verified in `docs/evidence/trade-stall-screen-contract.md` §2.1:
/// - Server packs `[player+0x6838]` (`u8` -> `+0xf0`), `[player+0x683c]` (`u32` -> `+0xf1`),
///   and `[player+0x6840]` (`u32` -> `+0xf5`) (`SO2GameSvrD 0x00649092..0x006490bf`).
/// - Client calls `FUN_005a6d50(player + 0x65f0, kind, value_lo, value_hi)`
///   (`z_unpacked.exe 0x004e2df9..0x004e2e21`), comparing `value_lo` (online seconds)
///   against 3h (`0x2a30`) and 5h (`0x4650`) fatigue thresholds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AntiAddictionState {
    /// `+0xf0` anti-addiction status/kind byte (`[player+0x6838]`).
    pub kind: u8,
    /// `+0xf1` accumulated online time in seconds (`[player+0x683c]`).
    pub value_lo: u32,
    /// `+0xf5` auxiliary anti-addiction dword (`[player+0x6840]`).
    pub value_hi: u32,
}

impl AntiAddictionState {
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
/// three `u16` fields, the map block, `+0x3f` Bag Silver / `+0x43` Storage Silver
/// (`docs/evidence/trade-stall-screen-contract.md` §2.2), the string blocks (stall name /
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
    /// `+0x0a` player `route` (`0..=32`, `KNpc+0xaa`), from which `KNpc+0xab` faction
    /// (`0..=10`) and `KNpc+0xac` branched camp (`0` = novice, `1..=3` = branched) are derived.
    /// See `docs/evidence/character-equip-and-stat-actions.md` §1.3.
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
    /// Five `u16` stats at `+0x15..+0x1f` in wire order `[Str, Dex, Eng, Vit, Ins]`
    /// (docs/evidence/character-equip-and-stat-actions.md Addendum 2026-12-08).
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
    /// `+0x3f..+0x43` authoritative initial bag silver (`i32` LE, Room `2`).
    /// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`SO2GameSvrD 0x00648e26`,
    /// `z_unpacked.exe 0x004e2e3f`).
    pub bag_silver: i32,
    /// `+0x43..+0x47` authoritative initial storage silver (`i32` LE, Room `3`).
    /// See `docs/evidence/trade-stall-screen-contract.md` §2.2 (`SO2GameSvrD 0x00648e44`,
    /// `z_unpacked.exe 0x004e2e57`).
    pub storage_silver: i32,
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
    /// `+0xf0..+0xf9` anti-addiction / playtime fatigue block (`player+0x65f0`).
    /// See `docs/evidence/trade-stall-screen-contract.md` §2.1.
    pub anti_addiction: AntiAddictionState,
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

impl S2cPlayerNormalSync {
    /// Fixed wire size of `S2C 0x23` (`PLAYER_NORMAL_SYNC`, `z_unpacked.exe 0x008f758c`).
    pub const PACKET_SIZE: usize = 273;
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

        // Authoritative bag silver (+0x3f) and storage silver (+0x43).
        writer.write_i32_le(self.bag_silver);
        writer.write_i32_le(self.storage_silver);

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
        self.anti_addiction.encode(writer);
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
        let total = reader.remaining();
        if total < Self::PACKET_SIZE {
            return Err(ProtocolError::UnexpectedEof {
                expected: Self::PACKET_SIZE,
                actual: total,
            });
        }
        if total > Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: 0x23,
                expected: Self::PACKET_SIZE,
                actual: total,
            });
        }
        let opcode = reader.read_u8()?;
        if opcode != 0x23 {
            return Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 0x23,
                actual: opcode as usize,
            });
        }
        // Live SO2GameSvrD sends 0 or non-272; fixed 273B packet (docs/evidence/gameserver-s2c-demux-and-handshake.md §3).
        let _w_len = reader.read_u16_le()?;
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

        // Authoritative bag silver (+0x3f) and storage silver (+0x43).
        let bag_silver = reader.read_i32_le()?;
        let storage_silver = reader.read_i32_le()?;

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
        let anti_addiction = AntiAddictionState::decode(reader)?;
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
            bag_silver,
            storage_silver,
            tong_name,
            tong_title,
            tong_field,
            tong_flag,
            stall_name,
            name,
            secondary_name,
            feature_flags,
            player_word_ee,
            anti_addiction,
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
    pub const SUB_ADD_TITLE: u8 = 0x0f;
    pub const SUB_REMOVE_TITLE: u8 = 0x10;
    /// Subtype for local Momentum (`Sát khí`) sync (`0x004e78d6 -> 0x004e965c -> 0x004e7cf6`).
    /// See docs/evidence/character-progression-systems-parity.md (Addendum 2026-12-17).
    pub const SUB_MOMENTUM: u8 = 0x32;

    /// Returns the local Momentum value when `attr_id == SUB_MOMENTUM` (`S2C 0x32` sub `0x32`),
    /// clamping negative values to `0` (`SetMomentum` `0x005aa633..0x005aa640`).
    #[must_use]
    pub const fn momentum_value(&self) -> Option<u32> {
        if self.attr_id == Self::SUB_MOMENTUM {
            Some(if self.value <= 0 {
                0
            } else {
                self.value as u32
            })
        } else {
            None
        }
    }

    /// Builds `S2C 0x32` sub `0x0f` (add owned title `(genre, detail)`).
    #[must_use]
    pub const fn add_title(genre: u8, detail: u16) -> Self {
        let d = detail.to_le_bytes();
        Self {
            attr_id: Self::SUB_ADD_TITLE,
            value: i32::from_le_bytes([genre, 0, d[0], d[1]]),
        }
    }

    /// Builds `S2C 0x32` sub `0x10` (remove owned title `(genre, detail)`).
    #[must_use]
    pub const fn remove_title(genre: u8, detail: u16) -> Self {
        let d = detail.to_le_bytes();
        Self {
            attr_id: Self::SUB_REMOVE_TITLE,
            value: i32::from_le_bytes([genre, 0, d[0], d[1]]),
        }
    }

    /// Decodes `S2C 0x32` sub `0x0f` (`is_add = true`) or `0x10` (`is_add = false`).
    /// See docs/evidence/f3-attribute-pad-and-hud-zorder.md (Addendum 5 §1).
    #[must_use]
    pub const fn title_delta(&self) -> Option<(bool, u8, u16)> {
        let is_add = match self.attr_id {
            Self::SUB_ADD_TITLE => true,
            Self::SUB_REMOVE_TITLE => false,
            _ => return None,
        };
        let b = self.value.to_le_bytes();
        Some((is_add, b[0], u16::from_le_bytes([b[2], b[3]])))
    }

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

impl S2cPlayerAttr2Sync {
    pub const SUB_ACTIVE_TITLE: u8 = 0x00;

    /// Builds `S2C 0x33` sub `0x00` (active title sync for `npc_dw_id`).
    #[must_use]
    pub const fn active_title(npc_dw_id: u32, genre: u8, detail: u16) -> Self {
        let d = detail.to_le_bytes();
        Self {
            sub_type: Self::SUB_ACTIVE_TITLE,
            val1: npc_dw_id as i32,
            val2: i32::from_le_bytes([genre, 0, d[0], d[1]]),
        }
    }

    /// Decodes `S2C 0x33` sub `0x00` into `(npc_dw_id, genre, detail)`.
    /// See docs/evidence/f3-attribute-pad-and-hud-zorder.md (Addendum 5 §1).
    #[must_use]
    pub const fn active_title_sync(&self) -> Option<(u32, u8, u16)> {
        if self.sub_type != Self::SUB_ACTIVE_TITLE {
            return None;
        }
        let b = self.val2.to_le_bytes();
        Some((self.val1 as u32, b[0], u16::from_le_bytes([b[2], b[3]])))
    }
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

/// `C2S_PlayerAddProperty` (`0x28`, 11 bytes): potential points added per slot `[Str, Dex, Eng, Vit, Ins]`
/// (docs/evidence/character-equip-and-stat-actions.md Addendum 2026-12-08).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sPlayerAddProperty {
    pub add_strength: i16,
    pub add_dexterity: i16,
    pub add_energy: i16,
    pub add_vitality: i16,
    pub add_insight: i16,
}

impl C2sPlayerAddProperty {
    /// Builds `C2S_PlayerAddProperty` (`0x28`, 11 bytes) in order `[Str, Dex, Eng, Vit, Ins]`.
    /// Rejects negative deltas (`z_unpacked.exe 0x00734400`; server `0x006681d8` has no `< 1000` cap).
    pub fn new(
        add_strength: i16,
        add_dexterity: i16,
        add_energy: i16,
        add_vitality: i16,
        add_insight: i16,
    ) -> Result<Self, ProtocolError> {
        if [
            add_strength,
            add_dexterity,
            add_energy,
            add_vitality,
            add_insight,
        ]
        .iter()
        .any(|&v| v < 0)
        {
            return Err(ProtocolError::InvalidField(
                "add property value must be non-negative",
            ));
        }
        Ok(Self {
            add_strength,
            add_dexterity,
            add_energy,
            add_vitality,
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
        writer.write_i16_le(self.add_dexterity);
        writer.write_i16_le(self.add_energy);
        writer.write_i16_le(self.add_vitality);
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
        let add_dexterity = reader.read_i16_le()?;
        let add_energy = reader.read_i16_le()?;
        let add_vitality = reader.read_i16_le()?;
        let add_insight = reader.read_i16_le()?;
        Ok(Self {
            add_strength,
            add_dexterity,
            add_energy,
            add_vitality,
            add_insight,
        })
    }
}

/// `C2S_SetMoodPhrase` (`0x46`, variable 6..=37 bytes, `u32 wLength = n + 4` at `+0x01`).
/// See docs/evidence/f3-attribute-pad-and-hud-zorder.md (Addendum 5 §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sSetMoodPhrase {
    pub nickname: String,
}

impl C2sSetMoodPhrase {
    pub const OPCODE: u8 = C2sOpcode::SetMoodPhrase as u8;
    pub const HEADER_SIZE: usize = 5;
    pub const MIN_PACKET_SIZE: usize = 6;
    pub const MAX_PACKET_SIZE: usize = 37;
    pub const MAX_NICK_BYTES: usize = 31;

    #[must_use]
    pub fn new(nickname: impl Into<String>) -> Self {
        Self {
            nickname: nickname.into(),
        }
    }
}

impl GamePacket for C2sSetMoodPhrase {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sSetMoodPhrase {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut bytes = jx2_data::utf8_to_tcvn3(&self.nickname);
        if bytes.len() > Self::MAX_NICK_BYTES {
            return Err(ProtocolError::PacketTooLarge {
                actual: Self::HEADER_SIZE + bytes.len() + 1,
                max: Self::MAX_PACKET_SIZE,
            });
        }
        bytes.push(0);
        let total_len = Self::HEADER_SIZE + bytes.len();
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le((total_len - 1) as u32);
        writer.write_bytes(&bytes);
        Ok(())
    }
}

impl DecodePacket for C2sSetMoodPhrase {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_c2s_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Self::MAX_PACKET_SIZE,
        )?;
        let str_len = total_len - Self::HEADER_SIZE;
        let nickname = reader.read_fixed_tcvn3_str(str_len)?;
        Ok(Self { nickname })
    }
}

/// `S2C_NpcNicknameSync` (`0x5e`, variable 10..=41 bytes, `u32 wLength = n + 8` at `+0x01`).
/// See docs/evidence/f3-attribute-pad-and-hud-zorder.md (Addendum 5 §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cNpcNicknameSync {
    pub npc_dw_id: u32,
    pub nickname: String,
}

impl S2cNpcNicknameSync {
    pub const OPCODE: u8 = S2cOpcode::NpcNicknameSync as u8;
    pub const HEADER_SIZE: usize = 9;
    pub const MIN_PACKET_SIZE: usize = 10;
    pub const MAX_PACKET_SIZE: usize = 41;
    pub const MAX_NICK_BYTES: usize = 31;

    #[must_use]
    pub fn new(npc_dw_id: u32, nickname: impl Into<String>) -> Self {
        Self {
            npc_dw_id,
            nickname: nickname.into(),
        }
    }
}

impl GamePacket for S2cNpcNicknameSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNpcNicknameSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        let mut bytes = jx2_data::utf8_to_tcvn3(&self.nickname);
        if bytes.len() > Self::MAX_NICK_BYTES {
            return Err(ProtocolError::PacketTooLarge {
                actual: Self::HEADER_SIZE + bytes.len() + 1,
                max: Self::MAX_PACKET_SIZE,
            });
        }
        bytes.push(0);
        let total_len = Self::HEADER_SIZE + bytes.len();
        writer.write_s2c_variable_u32_header(
            Self::OPCODE,
            total_len,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        writer.write_u32_le(self.npc_dw_id);
        writer.write_bytes(&bytes);
        Ok(())
    }
}

impl DecodePacket for S2cNpcNicknameSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let total_len = read_s2c_variable_u32_header(
            reader,
            Self::OPCODE,
            Self::MIN_PACKET_SIZE,
            Some(Self::MAX_PACKET_SIZE),
        )?;
        let npc_dw_id = reader.read_u32_le()?;
        let nickname = reader.read_fixed_tcvn3_str(total_len - Self::HEADER_SIZE)?;
        Ok(Self {
            npc_dw_id,
            nickname,
        })
    }
}

/// `S2C_PlayerRebornSync` (`0x87`, fixed 65 bytes): `reborn_hi = pkt[1]`, `cultural_hi = pkt[2]`.
/// `z_unpacked.exe 0x004ed440` intentionally ignores the 62-byte `tail`.
/// See `docs/evidence/f3-attribute-pad-and-hud-zorder.md` (Addendum 5 §1) and `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cPlayerRebornSync {
    pub reborn_hi: u8,
    pub cultural_hi: u8,
    pub tail: [u8; 62],
}

impl S2cPlayerRebornSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerRebornSync as u8;
    pub const PACKET_SIZE: usize = 65;

    #[must_use]
    pub const fn new(reborn_hi: u8, cultural_hi: u8) -> Self {
        Self {
            reborn_hi,
            cultural_hi,
            tail: [0u8; 62],
        }
    }
}

impl GamePacket for S2cPlayerRebornSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerRebornSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.reborn_hi);
        writer.write_u8(self.cultural_hi);
        writer.write_fixed_array(self.tail);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerRebornSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if opcode != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        let reborn_hi = reader.read_u8()?;
        let cultural_hi = reader.read_u8()?;
        let tail = reader.read_fixed_array::<62>()?;
        Ok(Self {
            reborn_hi,
            cultural_hi,
            tail,
        })
    }
}

/// `S2C_PlayerCharmSync` (`0xa4`, fixed 29 B): `z_unpacked.exe 0x004ee390 -> 0x0053d2d0`.
/// See `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5 and Addendum (2026-12-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cPlayerCharmSync {
    /// Three live values (`+0x01`, `+0x05`, `+0x09` -> `0x53cf60`).
    pub values: [i32; 3],
    /// Wire padding (`+0x0d..+0x15`) skipped by `0x0053d2d0`.
    pub reserved: [u8; 8],
    /// Total charm (`+0x15..+0x19` -> `0x53d060`).
    pub charm: i32,
    /// Charm rank/level (`+0x19..+0x1d` -> `0x53d120`).
    pub tail_value: i32,
}

impl S2cPlayerCharmSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerCharmSync as u8;
    pub const PACKET_SIZE: usize = 29;
    /// Maximum clamped score for category and total charm (`0x05f5_e0ff`).
    /// See docs/evidence/character-progression-systems-parity.md.
    pub const MAX_CHARM_SCORE: u32 = 0x05f5_e0ff;
    /// Maximum clamped charm rank/level (`9_999`).
    pub const MAX_CHARM_RANK: u32 = 9_999;

    #[must_use]
    pub const fn new(charm: i32) -> Self {
        Self {
            values: [0; 3],
            reserved: [0; 8],
            charm,
            tail_value: 0,
        }
    }

    /// Three live 3-value slots clamped to `0..=99_999_999`, padded to 5 elements (`[3..5] == 0`) for `CharmState` compatibility.
    #[must_use]
    pub fn categories(&self) -> [u32; 5] {
        let mut out = [0u32; 5];
        for (i, v) in self.values.iter().enumerate() {
            out[i] = (*v).clamp(0, Self::MAX_CHARM_SCORE as i32) as u32;
        }
        out
    }

    /// Total charm (`+0x15`, signed `i32_le`), clamped to `0..=99_999_999`.
    #[must_use]
    pub const fn total(&self) -> u32 {
        if self.charm <= 0 {
            0
        } else if (self.charm as u32) > Self::MAX_CHARM_SCORE {
            Self::MAX_CHARM_SCORE
        } else {
            self.charm as u32
        }
    }

    /// Charm rank/level (`+0x19` `tail_value`, signed `i32_le`), clamped to `0..=9_999`.
    #[must_use]
    pub fn rank(&self) -> u32 {
        self.tail_value.clamp(0, Self::MAX_CHARM_RANK as i32) as u32
    }
}

impl GamePacket for S2cPlayerCharmSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerCharmSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        for v in self.values {
            writer.write_i32_le(v);
        }
        writer.write_fixed_array(self.reserved);
        writer.write_i32_le(self.charm);
        writer.write_i32_le(self.tail_value);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerCharmSync {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let opcode = reader.read_u8()?;
        if opcode != Self::OPCODE {
            return Err(ProtocolError::UnknownS2cOpcode(opcode));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            values: [
                reader.read_i32_le()?,
                reader.read_i32_le()?,
                reader.read_i32_le()?,
            ],
            reserved: reader.read_fixed_array::<8>()?,
            charm: reader.read_i32_le()?,
            tail_value: reader.read_i32_le()?,
        })
    }
}

/// Player faction sync (`S2C 0x41`, Fixed 2 B). Legacy anchor: `z_unpacked.exe 0x004eb3c0 -> 0x004abf00`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cPlayerFactionSync {
    pub faction: u8,
}

impl S2cPlayerFactionSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerFactionSync as u8;
    pub const PACKET_SIZE: usize = 2;

    #[inline]
    pub const fn new(faction: u8) -> Self {
        Self { faction }
    }
}

impl GamePacket for S2cPlayerFactionSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerFactionSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.faction);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerFactionSync {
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
            faction: reader.read_u8()?,
        })
    }
}

/// NPC/Player attribute table setter (`S2C 0x70`, Fixed 13 B).
/// Legacy anchor: `z_unpacked.exe 0x004eab70 -> KAttrTable::Set(attr_id, value, 0)` on `npc+0x2f4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cAttributeSetSync {
    pub npc_id: u32,
    pub attr_id: u32,
    pub value: i32,
}

impl S2cAttributeSetSync {
    pub const OPCODE: u8 = S2cOpcode::AttributeSetSync as u8;
    pub const PACKET_SIZE: usize = 13;

    #[inline]
    pub const fn new(npc_id: u32, attr_id: u32, value: i32) -> Self {
        Self {
            npc_id,
            attr_id,
            value,
        }
    }
}

impl GamePacket for S2cAttributeSetSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cAttributeSetSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.npc_id);
        writer.write_u32_le(self.attr_id);
        writer.write_i32_le(self.value);
        Ok(())
    }
}

impl DecodePacket for S2cAttributeSetSync {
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
            npc_id: reader.read_u32_le()?,
            attr_id: reader.read_u32_le()?,
            value: reader.read_i32_le()?,
        })
    }
}

/// Anti-addiction / fatigue playtime sync (`S2C 0x8d`, Fixed 13 B).
/// Legacy anchor: `z_unpacked.exe 0x004ed6d0 -> 0x005a6d50` (`player+0x65f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cAntiAddictionSync {
    pub kind: u32,
    pub value_lo: u32,
    pub value_hi: u32,
}

impl S2cAntiAddictionSync {
    pub const OPCODE: u8 = S2cOpcode::AntiAddictionSync as u8;
    pub const PACKET_SIZE: usize = 13;

    #[inline]
    pub const fn new(kind: u32, value_lo: u32, value_hi: u32) -> Self {
        Self {
            kind,
            value_lo,
            value_hi,
        }
    }
}

impl GamePacket for S2cAntiAddictionSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cAntiAddictionSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.kind);
        writer.write_u32_le(self.value_lo);
        writer.write_u32_le(self.value_hi);
        Ok(())
    }
}

impl DecodePacket for S2cAntiAddictionSync {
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
            kind: reader.read_u32_le()?,
            value_lo: reader.read_u32_le()?,
            value_hi: reader.read_u32_le()?,
        })
    }
}

/// Player persistent save-blob slice (`S2C 0x92`, Fixed 1028 B).
/// Legacy anchor: `z_unpacked.exe 0x004ed8e0 -> 0x005cb900` (`player+0x13658 + cat*0x400`).
/// `0x005cb900` intentionally treats the 1024 B block as opaque; see `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cPlayerSaveBlobSync {
    pub category: u8,
    pub data_len: i16,
    /// Full 1024-byte wire buffer (live servers emit stack padding past `data_len`).
    pub data: [u8; 1024],
}

impl S2cPlayerSaveBlobSync {
    pub const OPCODE: u8 = S2cOpcode::PlayerSaveBlobSync as u8;
    pub const PACKET_SIZE: usize = 1028;

    #[inline]
    pub const fn new(category: u8, data_len: i16, data: [u8; 1024]) -> Self {
        Self {
            category,
            data_len,
            data,
        }
    }

    /// Returns the valid slice `[..data_len.clamp(0, 1024)]` matching client bounds clamping.
    #[inline]
    pub fn active_slice(&self) -> &[u8] {
        let len = self.data_len.clamp(0, 1024) as usize;
        &self.data[..len]
    }
}

impl GamePacket for S2cPlayerSaveBlobSync {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cPlayerSaveBlobSync {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.category);
        writer.write_i16_le(self.data_len);
        writer.write_fixed_array(self.data);
        Ok(())
    }
}

impl DecodePacket for S2cPlayerSaveBlobSync {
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
        let category = reader.read_u8()?;
        let data_len = reader.read_i16_le()?;
        let data = reader.read_fixed_array::<1024>()?;
        Ok(Self {
            category,
            data_len,
            data,
        })
    }
}

/// View another player's equipment (`C2S 0x3a`, Fixed 5 B).
/// Legacy anchor: `z_unpacked.exe 0x0051f440`, `SO2GameSvrD 0x00669ca4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sViewEquip {
    pub target_npc_id: u32,
}

impl C2sViewEquip {
    pub const OPCODE: u8 = C2sOpcode::ViewEquip as u8;
    pub const PACKET_SIZE: usize = 5;
}

impl GamePacket for C2sViewEquip {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sViewEquip {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u32_le(self.target_npc_id);
        Ok(())
    }
}

impl DecodePacket for C2sViewEquip {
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
            target_npc_id: reader.read_u32_le()?,
        })
    }
}

/// Gest convention operation (`C2S 0x5b`, Fixed 6 B). Legacy anchor: `z_unpacked.exe 0x0050c030`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sGestConventionOperation {
    pub op: u8,
    pub param: u32,
}

impl C2sGestConventionOperation {
    pub const OPCODE: u8 = C2sOpcode::GestConventionOperation as u8;
    pub const PACKET_SIZE: usize = 6;
}

impl GamePacket for C2sGestConventionOperation {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sGestConventionOperation {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.op);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sGestConventionOperation {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op_byte = reader.read_u8()?;
        if op_byte != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op_byte));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            op: reader.read_u8()?,
            param: reader.read_u32_le()?,
        })
    }
}

/// Gest convention rank operation (`C2S 0x5c`, Fixed 10 B). Legacy anchor: `z_unpacked.exe 0x005234b2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sGestConventionRankOp {
    pub op: u8,
    pub param1: u16,
    pub param2: u16,
    pub param3: u32,
}

impl C2sGestConventionRankOp {
    pub const OPCODE: u8 = C2sOpcode::GestConventionRankOp as u8;
    pub const PACKET_SIZE: usize = 10;
}

impl GamePacket for C2sGestConventionRankOp {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sGestConventionRankOp {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.op);
        writer.write_u16_le(self.param1);
        writer.write_u16_le(self.param2);
        writer.write_u32_le(self.param3);
        Ok(())
    }
}

impl DecodePacket for C2sGestConventionRankOp {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual_len = reader.remaining();
        let op_byte = reader.read_u8()?;
        if op_byte != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op_byte));
        }
        if actual_len != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual: actual_len,
            });
        }
        Ok(Self {
            op: reader.read_u8()?,
            param1: reader.read_u16_le()?,
            param2: reader.read_u16_le()?,
            param3: reader.read_u32_le()?,
        })
    }
}
