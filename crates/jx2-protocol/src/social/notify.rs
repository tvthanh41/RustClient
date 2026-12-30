use crate::codec::{DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter};
use crate::error::ProtocolError;
use crate::opcode::{C2sOpcode, S2cOpcode};

/// Classification of a `C2S 0x26` (`C2S_Notify`) sub-opcode in `SO2GameSvrD 0x006648f8` (jump table `0x013ab0c0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum C2sNotifySubKind {
    /// Server default no-op (`0x09, 0x0a, 0x0b, 0x13`).
    ServerNoOp,
    /// Decoded by a dedicated struct (`0x00, 0x02, 0x04, 0x08, 0x0c, 0x10..=0x12`).
    DedicatedStruct,
    /// Named `C2sNotify` constant/builder with live production caller or `TASK-05-14-01` IBShop coverage.
    MappedNotify,
    /// Active server case (`76` slots) whose domain/UI caller belongs to downstream `R-07..R-18B`.
    ActiveUnwired,
}

/// Validated `C2S 0x26` (`C2S_Notify`) sub-opcode (`0x00..=0x6e`, `111` slots; `SO2GameSvrD 0x006648f8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct C2sNotifySubOpcode(u8);

impl C2sNotifySubOpcode {
    pub const COUNT: usize = 111;
    pub const MAX_RAW: u8 = 0x6e;
    #[must_use]
    #[inline]
    pub const fn raw(self) -> u8 {
        self.0
    }
    /// Iterates all `111` valid sub-opcodes (`0x00..=0x6e`) in ascending order.
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..=Self::MAX_RAW).map(Self)
    }
    /// Classifies this sub-opcode (`4` no-ops, `8` dedicated structs, `23` mapped, `76` active unwired).
    #[must_use]
    #[inline]
    pub const fn kind(self) -> C2sNotifySubKind {
        match self.0 {
            0x09 | 0x0a | 0x0b | 0x13 => C2sNotifySubKind::ServerNoOp,
            0x00 | 0x02 | 0x04 | 0x08 | 0x0c | 0x10..=0x12 => C2sNotifySubKind::DedicatedStruct,
            0x03
            | 0x06
            | 0x07
            | 0x0d
            | 0x0e
            | 0x0f
            | 0x14
            | 0x21
            | 0x23
            | 0x2b..=0x2d
            | 0x33
            | 0x3f..=0x42
            | 0x48
            | 0x49
            | 0x4c
            | 0x4d
            | 0x50
            | 0x67 => C2sNotifySubKind::MappedNotify,
            _ => C2sNotifySubKind::ActiveUnwired,
        }
    }
    #[must_use]
    #[inline]
    pub const fn is_active(self) -> bool {
        !matches!(self.kind(), C2sNotifySubKind::ServerNoOp)
    }
    /// Builds a 6-byte `C2sNotify` frame `[0x26, sub_opcode, param_le..]`.
    #[must_use]
    #[inline]
    pub const fn build(self, param: u32) -> C2sNotify {
        C2sNotify::new(self.0, param)
    }
}

impl TryFrom<u8> for C2sNotifySubOpcode {
    type Error = ProtocolError;
    #[inline]
    fn try_from(val: u8) -> Result<Self, Self::Error> {
        if val <= Self::MAX_RAW {
            Ok(Self(val))
        } else {
            Err(ProtocolError::InvalidSubOpcode {
                opcode: C2sNotify::OPCODE,
                sub_opcode: val,
            })
        }
    }
}

/// Gói tin thông báo nhỏ (`C2S_Notify`, Opcode `0x26`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x006648f8`:
/// - Kích thước cố định: đúng **6 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x26`
/// - `+0x01`: `u8 sub_opcode` (0..=0x6e, 111 nhánh xử lý)
/// - `+0x02..+0x06`: `u32 param`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sNotify {
    pub sub_opcode: u8,
    pub param: u32,
}

impl C2sNotify {
    pub const OPCODE: u8 = C2sOpcode::Notify as u8;
    pub const PACKET_SIZE: usize = 6;
    pub const SUB_PICK_OBJ: u8 = 0x03;
    pub const SUB_LEARN_SKILL: u8 = 0x07;
    pub const SUB_SELECT_TITLE: u8 = 0x0d;
    pub const SUB_BOOK_ADD_POINT: u8 = 0x14;
    pub const SUB_CANCEL_GTASK: u8 = 0x33;
    pub const SUB_MASTER_PRENTICE_TASK: u8 = 0x33;
    pub const MP_CREATE_TASK_PARAM: u32 = 1;
    pub const CANCEL_GTASK_FUNC_ID: u32 = 0x002a;
    pub const SUB_PET_DISMISS: u8 = 0x3f;
    pub const SUB_PET_SUMMON_OR_REST: u8 = 0x40;
    pub const SUB_PET_AUXILIARY: u8 = 0x41;
    pub const SUB_PET_CALL: u8 = 0x42;
    pub const SUB_PET_LOCK: u8 = 0x67;
    pub const SUB_IB_SHOP_REQUEST_PAGE: u8 = 0x21;
    pub const SUB_IB_SHOP_REQUEST_SORTS: u8 = 0x23;
    /// Charm UI action (`C2S 0x26` sub `0x33`, `0x0041ba11`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_CHARM_ACTION: u8 = 0x33;
    /// Meridian node action (`C2S 0x26` sub `0x65`, `0x00413350`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_MERIDIAN_NODE_ACTION: u8 = 0x65;

    #[inline]
    pub const fn new(sub_opcode: u8, param: u32) -> Self {
        Self { sub_opcode, param }
    }

    /// Requests picking up a ground `KObj` (`C2S 0x26` sub `0x03`, `0x005900ef..0x0059015b`).
    #[must_use]
    #[inline]
    pub const fn pick_obj(obj_id: u32) -> Self {
        Self::new(Self::SUB_PICK_OBJ, obj_id)
    }

    /// Selects an active player title (`C2S 0x26` sub `0x0d`, `0x0050b5e0`).
    #[must_use]
    #[inline]
    pub const fn select_title(genre: u8, detail: u16) -> Self {
        Self::new(
            Self::SUB_SELECT_TITLE,
            ((detail as u32) << 16) | (genre as u32),
        )
    }

    /// Requests learning or leveling up `skill_id` from the F5 skill tree (`0x0050aab0`, `SO2GameSvrD 0x006650ca`).
    #[must_use]
    #[inline]
    pub const fn learn_skill(skill_id: u16) -> Self {
        Self::new(Self::SUB_LEARN_SKILL, skill_id as u32)
    }

    /// Allocates practice point(s) into an equipped Book (`0x0b`) or Sub-Book (`0x09`)
    /// (`C2S 0x26` sub `0x14`, `0x00508640`).
    #[must_use]
    #[inline]
    pub const fn book_add_point(equip_slot: u8, target_slot: u8, amount: u16) -> Self {
        Self::new(
            Self::SUB_BOOK_ADD_POINT,
            ((equip_slot as u32) << 24) | ((target_slot as u32) << 16) | (amount as u32),
        )
    }

    /// Abandons an active GTask (`KUiTaskCancel`, `0x0073ca30 -> 0x0050bd80`, `SO2GameSvrD 0x0066716c`).
    #[must_use]
    #[inline]
    pub const fn cancel_gtask(task_id: u16) -> Self {
        Self::new(
            Self::SUB_CANCEL_GTASK,
            ((task_id as u32) << 16) | Self::CANCEL_GTASK_FUNC_ID,
        )
    }

    /// Creates a Master/Prentice task (`C2S 0x26` sub `0x33`, param `1`; `docs/evidence/f3-pet-master-marriage-protocols.md` §2.3).
    #[must_use]
    #[inline]
    pub const fn master_prentice_create_task() -> Self {
        Self::new(Self::SUB_MASTER_PRENTICE_TASK, Self::MP_CREATE_TASK_PARAM)
    }

    /// Dismisses a pet in `slot` (`C2S 0x26` sub `0x3f`, `z_unpacked.exe 0x0051c880`).
    #[must_use]
    #[inline]
    pub const fn pet_dismiss(slot: u32) -> Self {
        Self::new(Self::SUB_PET_DISMISS, slot)
    }

    /// Summons a pet in `slot` or rests (`-1`) (`C2S 0x26` sub `0x40`, `z_unpacked.exe 0x0051cb80`).
    #[must_use]
    #[inline]
    pub const fn pet_summon_or_rest(slot_or_neg1: i32) -> Self {
        Self::new(Self::SUB_PET_SUMMON_OR_REST, slot_or_neg1 as u32)
    }

    /// Sends a pet auxiliary action (`C2S 0x26` sub `0x41`, `z_unpacked.exe 0x0051cca0`).
    #[must_use]
    #[inline]
    pub const fn pet_auxiliary(param: u32) -> Self {
        Self::new(Self::SUB_PET_AUXILIARY, param)
    }

    /// Calls / recalls a pet in `slot` (`C2S 0x26` sub `0x42`, `z_unpacked.exe 0x0051ccc0`).
    #[must_use]
    #[inline]
    pub const fn pet_call(slot: u32) -> Self {
        Self::new(Self::SUB_PET_CALL, slot)
    }

    /// Toggles pet lock state for `slot` (`C2S 0x26` sub `0x67`, `z_unpacked.exe 0x0051d4f0`).
    #[must_use]
    #[inline]
    pub const fn pet_lock(slot: u32) -> Self {
        Self::new(Self::SUB_PET_LOCK, slot)
    }

    /// Requests one IBShop catalog page (`C2S 0x26` sub `0x21`, 6 bytes).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.1 (`0x00508440`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_request_page(sort: u8, page: u8) -> Self {
        Self::new(
            Self::SUB_IB_SHOP_REQUEST_PAGE,
            ((page as u32) << 8) | (sort as u32),
        )
    }

    /// Requests the IBShop category/sort list (`C2S 0x26` sub `0x23`, 6 bytes).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.1 (`0x00486ad0`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_request_sorts() -> Self {
        Self::new(Self::SUB_IB_SHOP_REQUEST_SORTS, 0)
    }

    pub const SUB_LEVEL_UP: u8 = 0x06; // z_unpacked.exe 0x0050aa60
    pub const SUB_REQUEST_OBJ_SYNC: u8 = 0x08; // z_unpacked.exe 0x00507d70
    pub const SUB_STAT_RESYNC: u8 = 0x0e; // SO2GameSvrD 0x00664f67
    pub const SUB_ENHANCE_NORMAL: u8 = 0x0f; // z_unpacked.exe 0x005082d0 (mode 0)
    pub const SUB_LIFE_SKILL_OP: u8 = 0x26; // OperationRequest(0x2a, 0, 1)
    pub const SUB_ENHANCE_MODE_1: u8 = 0x2b; // z_unpacked.exe 0x005082d0 (mode 1)
    pub const SUB_ENHANCE_MODE_2: u8 = 0x2c; // z_unpacked.exe 0x005082d0 (mode 2)
    pub const SUB_ENHANCE_NEG_1: u8 = 0x2d; // z_unpacked.exe 0x005082d0 (mode -1)
    pub const SUB_ENHANCE_NEG_3: u8 = 0x48; // z_unpacked.exe 0x005082d0 (mode -3)
    pub const SUB_ENHANCE_NEG_4: u8 = 0x49; // z_unpacked.exe 0x005082d0 (mode -4)
    pub const SUB_ENHANCE_MODE_3: u8 = 0x4c; // z_unpacked.exe 0x005082d0 (mode 3)
    pub const SUB_EQUIP_RECYCLE: u8 = 0x4d; // KUiEquipRecycle confirm
    pub const SUB_BATTLEFIELD_SCORE_REFRESH: u8 = 0x50; // Song-Jin score refresh
    pub const SUB_CHARM_QUERY: u8 = 0x65; // z_unpacked.exe 0x00413350 -> 0x0050bd80
    pub const SUB_FIGHT_TEAM_NOTIFY: u8 = 0x68; // z_unpacked.exe 0x005086c0, SO2GameSvrD 0x0066582b
    pub const SUB_WANTED_BOSS_NOTIFY: u8 = 0x6a; // z_unpacked.exe 0x0050d120, SO2GameSvrD 0x00667e7b

    #[must_use]
    #[inline]
    pub const fn from_sub(sub: C2sNotifySubOpcode, param: u32) -> Self {
        sub.build(param)
    }
    #[inline]
    pub fn sub_opcode_enum(&self) -> Result<C2sNotifySubOpcode, ProtocolError> {
        C2sNotifySubOpcode::try_from(self.sub_opcode)
    }
    #[must_use]
    #[inline]
    pub const fn level_up() -> Self {
        Self::new(Self::SUB_LEVEL_UP, 0)
    }
    #[must_use]
    #[inline]
    pub const fn request_obj_sync(obj_id: u32) -> Self {
        Self::new(Self::SUB_REQUEST_OBJ_SYNC, obj_id)
    }
    #[must_use]
    #[inline]
    pub const fn stat_resync() -> Self {
        Self::new(Self::SUB_STAT_RESYNC, 0)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_normal(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NORMAL, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn life_skill_op(param: u32) -> Self {
        Self::new(Self::SUB_LIFE_SKILL_OP, param)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_1(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_1, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_2(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_2, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_1(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_1, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_3(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_3, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_neg_4(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_NEG_4, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn enhance_mode_3(item_id: u32) -> Self {
        Self::new(Self::SUB_ENHANCE_MODE_3, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn equip_recycle(item_id: u32) -> Self {
        Self::new(Self::SUB_EQUIP_RECYCLE, item_id)
    }
    #[must_use]
    #[inline]
    pub const fn battlefield_score_refresh() -> Self {
        Self::new(Self::SUB_BATTLEFIELD_SCORE_REFRESH, 0)
    }
    #[must_use]
    #[inline]
    pub const fn charm_query(arg1: u16, arg2: u16) -> Self {
        Self::new(Self::SUB_CHARM_QUERY, ((arg1 as u32) << 16) | (arg2 as u32))
    }
    #[must_use]
    #[inline]
    pub const fn fight_team_notify(param: u32) -> Self {
        Self::new(Self::SUB_FIGHT_TEAM_NOTIFY, param)
    }
    #[must_use]
    #[inline]
    pub const fn wanted_boss_notify(param: u32) -> Self {
        Self::new(Self::SUB_WANTED_BOSS_NOTIFY, param)
    }
}

impl GamePacket for C2sNotify {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNotify {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param);
        Ok(())
    }
}

impl DecodePacket for C2sNotify {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let sub_opcode = reader.read_u8()?;
        let param = reader.read_u32_le()?;
        Ok(Self { sub_opcode, param })
    }
}

/// Gói tin thông báo lớn (`C2S_NotifyBig`, Opcode `0x55`).
///
/// Trích xuất từ nhị phân Server 2021 tại `VA 0x00663e8e`:
/// - Kích thước cố định: đúng **10 bytes** (`#pragma pack(1)`).
/// - `+0x00`: `u8 opcode = 0x55`
/// - `+0x01`: `u8 sub_opcode` (0..=9, 10 nhánh xử lý)
/// - `+0x02..+0x06`: `u32 param1`
/// - `+0x06..+0x0a`: `u32 param2`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C2sNotifyBig {
    pub sub_opcode: u8,
    pub param1: u32,
    pub param2: u32,
}

impl C2sNotifyBig {
    pub const OPCODE: u8 = C2sOpcode::NotifyBig as u8;
    pub const PACKET_SIZE: usize = 10;
    /// Fair action (`C2S 0x55` sub `0x06`, `0x0041c836`). See docs/evidence/character-progression-systems-parity.md.
    pub const SUB_FAIR_ACTION: u8 = 0x06;

    #[inline]
    pub const fn new(sub_opcode: u8, param1: u32, param2: u32) -> Self {
        Self {
            sub_opcode,
            param1,
            param2,
        }
    }

    /// Builds a standard NPC `Say` option selection reply (`sub = 0x01`, `10` bytes).
    /// Legacy anchor: `0x004bf259`.
    #[must_use]
    pub const fn say_select(select_index: u32, dialog_param: u32) -> Self {
        Self::new(0x01, select_index, dialog_param)
    }

    /// Maximum 12-bit `shop_id` accepted by `C2S 0x55` sub `0x03` (`SO2GameSvrD 0x00664225`).
    pub const EQUIP_SHOP_MAX_SHOP_ID: u32 = 0x0fff;
    /// Maximum 20-bit `good_id` accepted by `C2S 0x55` sub `0x03` (`SO2GameSvrD 0x00664225`).
    pub const EQUIP_SHOP_MAX_GOOD_ID: u32 = 0x000f_ffff;
    /// Sub-opcode for `KUiEquipShop` token exchange purchase (`C2S 0x55` sub `0x03`).
    pub const SUB_EQUIP_SHOP_EXCHANGE: u8 = 0x03;
    /// Sub-opcode for IBShop single-unit checkout (`C2S 0x55` sub `0x00`).
    pub const SUB_IB_SHOP_BUY: u8 = 0x00;

    /// Builds a validated `KUiEquipShop` exchange request (`C2S 0x55` sub `0x03`, `10` bytes).
    ///
    /// See `docs/evidence/storage-merchant-screen-contract.md` Addenda (2026-12-04):
    /// `0x0050ccf0` / `SO2GameSvrD 0x00664225..0x00664269`.
    pub const fn equip_shop_exchange(
        shop_id: u32,
        good_id: u32,
        exchange_id: u16,
        count: u16,
    ) -> Result<Self, ProtocolError> {
        if shop_id > Self::EQUIP_SHOP_MAX_SHOP_ID {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange shop_id exceeds 12-bit max (0x0fff)",
            ));
        }
        if good_id == 0 || good_id > Self::EQUIP_SHOP_MAX_GOOD_ID {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange good_id must be in 1..=0x000fffff",
            ));
        }
        if exchange_id == 0 {
            return Err(ProtocolError::InvalidField(
                "equip_shop_exchange exchange_id must be non-zero",
            ));
        }
        let param1 = ((shop_id & 0x0fff) << 20) | (good_id & 0x000f_ffff);
        let param2 = ((count as u32) << 16) | (exchange_id as u32);
        Ok(Self::new(Self::SUB_EQUIP_SHOP_EXCHANGE, param1, param2))
    }

    /// Builds one IBShop single-unit buy request (`C2S 0x55` sub `0x00`, 10 bytes).
    /// `expected_price` must match server `WantItem1Count` (not quantity).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.2 (`0x005083d0`).
    #[must_use]
    #[inline]
    pub const fn ib_shop_buy(sort: u8, page: u8, pos: u16, expected_price: u32) -> Self {
        let param1 = ((pos as u32) << 16) | ((page as u32) << 8) | (sort as u32);
        Self::new(Self::SUB_IB_SHOP_BUY, param1, expected_price)
    }

    /// Active server case `C2S 0x55` sub `0x02` (`SO2GameSvrD 0x00664175`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_02: u8 = 0x02;
    /// Active server case `C2S 0x55` sub `0x04` (`SO2GameSvrD 0x006643f1`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_04: u8 = 0x04;
    /// Active server case `C2S 0x55` sub `0x05` (`SO2GameSvrD 0x00664424`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_NOTIFY_05: u8 = 0x05;
    /// Daily registration award (`C2S 0x55` sub `0x06`, `SO2GameSvrD 0x0066458e`, `daliy_reg_award.lua`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_DAILY_REG_AWARD: u8 = 0x06;
    /// Common Enhance (`C2S 0x55` sub `0x07`, `SO2GameSvrD 0x006646ea -> 0x00bb2684`).
    /// See `docs/evidence/enhance-bagua-gem-equipfeed-parity.md`.
    pub const SUB_COMMON_ENHANCE: u8 = 0x07;
    /// Invite code award (`C2S 0x55` sub `0x08`, `SO2GameSvrD 0x00664765`, `ic_head.lua::GetInviteAward`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_GET_INVITE_AWARD: u8 = 0x08;
    /// Monthly goals task award (`C2S 0x55` sub `0x09`, `SO2GameSvrD 0x006647cb`, `mg_head.lua::mg_GetTaskAward`).
    /// See `docs/evidence/c2s-opcode-and-action-subtable-parity.md`.
    pub const SUB_MONTHLY_GOALS_TASK_AWARD: u8 = 0x09;

    #[must_use]
    #[inline]
    pub const fn notify_sub02(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_02, param1, param2)
    }

    #[must_use]
    #[inline]
    pub const fn notify_sub04(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_04, param1, param2)
    }

    #[must_use]
    #[inline]
    pub const fn notify_sub05(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_NOTIFY_05, param1, param2)
    }

    /// Builds a daily registration award request (`C2S 0x55` sub `0x06`, `SO2GameSvrD 0x0066458e`).
    #[must_use]
    #[inline]
    pub const fn daily_reg_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_DAILY_REG_AWARD, param1, param2)
    }

    /// Builds a Common Enhance request (`C2S 0x55` sub `0x07`, `SO2GameSvrD 0x006646ea -> 0x00bb2684`).
    #[must_use]
    #[inline]
    pub const fn common_enhance(enhance_type: u32, param: u32) -> Self {
        Self::new(Self::SUB_COMMON_ENHANCE, enhance_type, param)
    }

    /// Builds an invite-code award request (`C2S 0x55` sub `0x08`, `SO2GameSvrD 0x00664765`).
    #[must_use]
    #[inline]
    pub const fn get_invite_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_GET_INVITE_AWARD, param1, param2)
    }

    /// Builds a monthly-goals task award request (`C2S 0x55` sub `0x09`, `SO2GameSvrD 0x006647cb`).
    #[must_use]
    #[inline]
    pub const fn monthly_goals_task_award(param1: u32, param2: u32) -> Self {
        Self::new(Self::SUB_MONTHLY_GOALS_TASK_AWARD, param1, param2)
    }
}

impl GamePacket for C2sNotifyBig {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sNotifyBig {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param1);
        writer.write_u32_le(self.param2);
        Ok(())
    }
}

impl DecodePacket for C2sNotifyBig {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        let sub_opcode = reader.read_u8()?;
        let param1 = reader.read_u32_le()?;
        let param2 = reader.read_u32_le()?;
        Ok(Self {
            sub_opcode,
            param1,
            param2,
        })
    }
}

/// Enum đại diện cho gói thông báo Client gửi lên Server (`C2S_Notify` hoặc `C2S_NotifyBig`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C2sNotifyEnvelope {
    Standard(C2sNotify),
    Big(C2sNotifyBig),
}

impl C2sNotifyEnvelope {
    #[inline]
    pub const fn standard(sub_opcode: u8, param: u32) -> Self {
        Self::Standard(C2sNotify::new(sub_opcode, param))
    }

    #[inline]
    pub const fn big(sub_opcode: u8, param1: u32, param2: u32) -> Self {
        Self::Big(C2sNotifyBig::new(sub_opcode, param1, param2))
    }

    /// Builds a ground object pickup notification (`C2S 0x26` sub `0x03`).
    #[must_use]
    #[inline]
    pub const fn pick_obj(obj_id: u32) -> Self {
        Self::standard(C2sNotify::SUB_PICK_OBJ, obj_id)
    }

    /// Builds a title-selection notification (`C2S 0x26` sub `0x0d`).
    #[must_use]
    #[inline]
    pub const fn select_title(genre: u8, detail: u16) -> Self {
        Self::Standard(C2sNotify::select_title(genre, detail))
    }

    #[inline]
    pub fn sub_opcode(&self) -> u8 {
        match self {
            Self::Standard(n) => n.sub_opcode,
            Self::Big(n) => n.sub_opcode,
        }
    }
}

impl GamePacket for C2sNotifyEnvelope {
    #[inline]
    fn opcode(&self) -> u8 {
        match self {
            Self::Standard(n) => n.opcode(),
            Self::Big(n) => n.opcode(),
        }
    }
}

impl EncodePacket for C2sNotifyEnvelope {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        match self {
            Self::Standard(n) => n.encode(writer),
            Self::Big(n) => n.encode(writer),
        }
    }
}

impl DecodePacket for C2sNotifyEnvelope {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let saved_pos = reader.position();
        let op = reader.read_u8()?;
        reader.set_position(saved_pos)?;

        if op == C2sOpcode::Notify as u8 {
            C2sNotify::decode(reader).map(Self::Standard)
        } else if op == C2sOpcode::NotifyBig as u8 {
            C2sNotifyBig::decode(reader).map(Self::Big)
        } else {
            Err(ProtocolError::UnknownC2sOpcode(op))
        }
    }
}

/// Fixed 38-byte notify-with-string packet (`C2S_OnNotifyString`, Opcode `0x63`).
///
/// Layout (`z_unpacked.exe VA 0x0051bff0..0x0051c09e`, `#pragma pack(1)`):
/// - `+0x00`: `u8 opcode = 0x63`
/// - `+0x01`: `u8 sub_opcode` (`0x00` = pet rename)
/// - `+0x02..+0x06`: `u32 param` (pet slot)
/// - `+0x06..+0x26`: `char[32]` NUL-terminated TCVN3 string
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2sOnNotifyString {
    pub sub_opcode: u8,
    pub param: u32,
    pub text: String,
}

impl C2sOnNotifyString {
    pub const OPCODE: u8 = C2sOpcode::OnNotifyString as u8;
    pub const PACKET_SIZE: usize = 38;
    pub const TEXT_LEN: usize = 32;
    pub const SUB_PET_RENAME: u8 = 0x00;

    #[inline]
    pub fn new(sub_opcode: u8, param: u32, text: impl Into<String>) -> Self {
        Self {
            sub_opcode,
            param,
            text: text.into(),
        }
    }

    /// Renames a pet in `slot` (`C2S 0x63` sub `0x00`, `z_unpacked.exe 0x0051bff0`).
    #[must_use]
    #[inline]
    pub fn pet_rename(slot: u32, name: impl Into<String>) -> Self {
        Self::new(Self::SUB_PET_RENAME, slot, name)
    }
}

impl GamePacket for C2sOnNotifyString {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for C2sOnNotifyString {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_u8(self.sub_opcode);
        writer.write_u32_le(self.param);
        writer.write_fixed_tcvn3_str(&self.text, Self::TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for C2sOnNotifyString {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let actual = reader.remaining();
        let op = reader.read_u8()?;
        if op != Self::OPCODE {
            return Err(ProtocolError::UnknownC2sOpcode(op));
        }
        if actual != Self::PACKET_SIZE {
            return Err(ProtocolError::LengthMismatch {
                opcode: Self::OPCODE,
                expected: Self::PACKET_SIZE,
                actual,
            });
        }
        let sub_opcode = reader.read_u8()?;
        let param = reader.read_u32_le()?;
        let text = reader.read_fixed_tcvn3_str(Self::TEXT_LEN)?;
        Ok(Self {
            sub_opcode,
            param,
            text,
        })
    }
}

/// Server-to-client extended notification (`S2C 0x55`, Fixed 25 B).
/// Legacy anchor: `z_unpacked.exe 0x004ec6b0 -> 0x00558950 -> 0x00602b50`.
/// Forwards to `PIP_CHILD` anti-cheat IPC (`TODO(FEAT-11-04A)`); see `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct S2cNotifyBig {
    pub data_16: [u8; 16],
    pub param1: u32,
    pub param2: u16,
    pub reserved_17: [u8; 2],
}

impl S2cNotifyBig {
    pub const OPCODE: u8 = S2cOpcode::NotifyBig as u8;
    pub const PACKET_SIZE: usize = 25;
}

impl GamePacket for S2cNotifyBig {
    #[inline]
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cNotifyBig {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_fixed_array(self.data_16);
        writer.write_u32_le(self.param1);
        writer.write_u16_le(self.param2);
        writer.write_fixed_array(self.reserved_17);
        Ok(())
    }
}

impl DecodePacket for S2cNotifyBig {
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
            data_16: reader.read_fixed_array::<16>()?,
            param1: reader.read_u32_le()?,
            param2: reader.read_u16_le()?,
            reserved_17: reader.read_fixed_array::<2>()?,
        })
    }
}
