use crate::error::ProtocolError;

/// Đặc tả quy tắc xác định độ dài gói tin
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketLengthSpec {
    /// Gói tin có kích thước cố định (tính cả byte opcode đầu tiên)
    Fixed(usize),
    /// Gói tin có phạm vi kích thước hợp lệ [min, max] (ví dụ: `C2S_PK` 7..=14)
    Range { min: usize, max: usize },
    /// Gói tin có độ dài biến thiên theo chuẩn Kingsoft 2021:
    /// Offset 1..=2 lưu trường `wLength` (u16 little-endian).
    /// Tổng kích thước gói tin = wLength + 1 (khớp với kiểm tra nhị phân tại VA 0x0067b834).
    VariableU16AtOffset1 { min_size: usize, max_size: usize },
    /// Gói tin có độ dài biến thiên theo trường `u32` ở offset 1:
    /// Offset 1..=4 lưu trường `wLength` (u32 little-endian) (ví dụ: `S2C_NpcCommandSync` 0x26, `C2S_PlayerSelectResult` 0x65).
    /// Tổng kích thước gói tin = wLength + 1.
    VariableU32AtOffset1 { min_size: usize, max_size: usize },
    /// Gói tin đa hợp dựa trên sub-opcode (ví dụ: `C2S_Notify`)
    VariableSubOpcode { min_size: usize },
    /// Gói tin chưa xác định kích thước cố định
    Unknown { min_size: usize },
}

/// Bảng toàn bộ 71 mã Opcode Client-To-Server (C2S) của phiên bản Võ Lâm Truyền Kỳ 2 (2021)
/// Trích xuất từ `KProtocolProcess::KProtocolProcess()` (`VA 0x00663124`) trong `SO2GameSvrD_unpacked.bin`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum C2sOpcode {
    NpcCommandSync = 0x23,
    NpcImmedCommandSync = 0x24,
    PlayerMoveItem = 0x25,
    Notify = 0x26,
    PlayerBuyCmd = 0x27,
    PlayerAddProperty = 0x28,
    SetQuickBar = 0x29,
    Team = 0x2a,
    Pk = 0x2b,
    ItemBeset = 0x2c,
    IdentifyItem = 0x2d,
    ItemCompose = 0x2e,
    ItemEnhance2 = 0x30,
    CleanEnhance2Room = 0x31,
    StoneEpurate = 0x32,
    StuffEpurate = 0x33,
    TradeApplyStart = 0x34,
    TradeReplyStart = 0x35,
    TradePutItem = 0x36,
    TradeGetItem = 0x37,
    TradeMonySync = 0x38,
    TradeStateChange = 0x39,
    ViewEquip = 0x3a,
    ExchangeMoney = 0x3b,
    BoxOperation = 0x3c,
    InteractiveApply = 0x3d,
    InteractiveReply = 0x3e,
    InteractiveClean = 0x3f,
    SeparateItem = 0x40,
    StallApplyStart = 0x41,
    StallReplyStart = 0x42,
    StallPutItem = 0x43,
    StallGetItem = 0x44,
    StallStateChange = 0x45,
    SetMoodPhrase = 0x46,
    SyncCompList = 0x47,
    NewTongHandler = 0x48,
    GamePlugAnti = 0x49,
    RandomTaskCallBack = 0x4a,
    DynChannelMsg = 0x4b,
    CommonInputString = 0x4c,
    CommonInputNumber = 0x4d,
    LingShiCompose = 0x50,
    CatchLifeSkill = 0x51,
    RollAItem = 0x52,
    CountDownChoice = 0x53,
    ItemLockOp = 0x54,
    NotifyBig = 0x55,
    MasterPrentice = 0x57,
    BaGuaSuit = 0x58,
    SwordCollectorUpgrade = 0x59,
    SwordCollectorClean = 0x5a,
    GestConventionOperation = 0x5b,
    GestConventionRankOp = 0x5c,
    QueryPlayerPos = 0x5f,
    GetNewbieGift = 0x60,
    ComposeSilingMountBegin = 0x61,
    ComposeSilingMountCancel = 0x62,
    OnNotifyString = 0x63,
    CollectionOper = 0x64,
    PlayerSelectResult = 0x65,
    SyncRequire = 0x66,
    AgentRequire = 0x67,
    FightTeamNotify = 0x68,
    MailOperation = 0x69,
    WantedBossHandler = 0x6a,
    IdentifyLeftPearl = 0x6b,
    QuenchLeftPearl = 0x6c,
    DisassembleLeftPearl = 0x6d,
    ActCdkGetAward = 0x6e,
    ActiveCode = 0x6f,
}

impl C2sOpcode {
    /// Lấy đặc tả độ dài gói tin C2S
    pub const fn length_spec(self) -> PacketLengthSpec {
        match self {
            Self::NpcCommandSync => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 18,
                max_size: 26,
            },
            Self::NpcImmedCommandSync => PacketLengthSpec::Fixed(18),
            Self::PlayerMoveItem => PacketLengthSpec::Fixed(7),
            Self::Notify => PacketLengthSpec::Fixed(6),
            Self::PlayerBuyCmd => PacketLengthSpec::Fixed(7),
            Self::PlayerAddProperty => PacketLengthSpec::Fixed(11),
            Self::SetQuickBar => PacketLengthSpec::Fixed(9),
            Self::Team => PacketLengthSpec::Fixed(10),
            Self::Pk => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 7,
                max_size: 14,
            },
            Self::ItemBeset => PacketLengthSpec::Fixed(17),
            Self::IdentifyItem => PacketLengthSpec::Fixed(5),
            Self::ItemCompose => PacketLengthSpec::Fixed(5),
            Self::ItemEnhance2 => PacketLengthSpec::Fixed(2),
            Self::CleanEnhance2Room => PacketLengthSpec::Fixed(4),
            Self::StoneEpurate => PacketLengthSpec::Fixed(13),
            Self::StuffEpurate => PacketLengthSpec::Fixed(4),
            Self::TradeApplyStart => PacketLengthSpec::Fixed(5),
            Self::TradeReplyStart => PacketLengthSpec::Fixed(6),
            Self::TradePutItem => PacketLengthSpec::Fixed(6),
            Self::TradeGetItem => PacketLengthSpec::Fixed(3),
            Self::TradeMonySync => PacketLengthSpec::Fixed(5),
            Self::TradeStateChange => PacketLengthSpec::Fixed(2),
            Self::ViewEquip => PacketLengthSpec::Fixed(5),
            Self::ExchangeMoney => PacketLengthSpec::Fixed(7),
            Self::BoxOperation => PacketLengthSpec::Fixed(130),
            Self::InteractiveApply => PacketLengthSpec::Fixed(6),
            Self::InteractiveReply => PacketLengthSpec::Fixed(6),
            Self::InteractiveClean => PacketLengthSpec::Fixed(1),
            Self::SeparateItem => PacketLengthSpec::Fixed(6),
            Self::StallApplyStart => PacketLengthSpec::Fixed(33),
            Self::StallReplyStart => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::StallPutItem => PacketLengthSpec::Fixed(5),
            Self::StallGetItem => PacketLengthSpec::Fixed(5),
            Self::StallStateChange => PacketLengthSpec::Fixed(13),
            Self::SetMoodPhrase => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 128 },
            Self::SyncCompList => PacketLengthSpec::Fixed(6),
            Self::NewTongHandler => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 512 },
            Self::GamePlugAnti => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 256 },
            Self::RandomTaskCallBack => PacketLengthSpec::Fixed(9),
            Self::DynChannelMsg => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 512 },
            Self::CommonInputString => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 256 },
            Self::CommonInputNumber => PacketLengthSpec::Fixed(9),
            Self::LingShiCompose => PacketLengthSpec::Fixed(41),
            Self::CatchLifeSkill => PacketLengthSpec::Fixed(9),
            Self::RollAItem => PacketLengthSpec::Fixed(10),
            Self::CountDownChoice => PacketLengthSpec::Fixed(6),
            Self::ItemLockOp => PacketLengthSpec::Fixed(130),
            Self::NotifyBig => PacketLengthSpec::Fixed(10),
            Self::MasterPrentice => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::BaGuaSuit => PacketLengthSpec::Fixed(66),
            Self::SwordCollectorUpgrade => PacketLengthSpec::Fixed(1),
            Self::SwordCollectorClean => PacketLengthSpec::Fixed(1),
            Self::GestConventionOperation => PacketLengthSpec::Fixed(6),
            Self::GestConventionRankOp => PacketLengthSpec::Fixed(10),
            Self::QueryPlayerPos => PacketLengthSpec::Fixed(33),
            Self::GetNewbieGift => PacketLengthSpec::Fixed(5),
            Self::ComposeSilingMountBegin => PacketLengthSpec::Fixed(1),
            Self::ComposeSilingMountCancel => PacketLengthSpec::Fixed(1),
            Self::OnNotifyString => PacketLengthSpec::Fixed(38),
            Self::CollectionOper => PacketLengthSpec::Fixed(40),
            Self::PlayerSelectResult => PacketLengthSpec::VariableU32AtOffset1 { min_size: 18, max_size: 4096 },
            Self::SyncRequire => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::AgentRequire => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::FightTeamNotify => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::MailOperation => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 4096 },
            Self::WantedBossHandler => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::IdentifyLeftPearl => PacketLengthSpec::Fixed(5),
            Self::QuenchLeftPearl => PacketLengthSpec::Fixed(5),
            Self::DisassembleLeftPearl => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::ActCdkGetAward => PacketLengthSpec::Fixed(5),
            Self::ActiveCode => PacketLengthSpec::Fixed(33),
        }
    }

    /// Tên đại diện của Opcode C2S
    pub const fn name(self) -> &'static str {
        match self {
            Self::NpcCommandSync => "C2S_NpcCommandSync",
            Self::NpcImmedCommandSync => "C2S_NpcImmedCommandSync",
            Self::PlayerMoveItem => "C2S_PlayerMoveItem",
            Self::Notify => "C2S_Notify",
            Self::PlayerBuyCmd => "C2S_PlayerBuyCmd",
            Self::PlayerAddProperty => "C2S_PlayerAddProperty",
            Self::SetQuickBar => "C2S_SetQuickBar",
            Self::Team => "C2S_Team",
            Self::Pk => "C2S_PK",
            Self::ItemBeset => "C2S_ItemBeset",
            Self::IdentifyItem => "C2S_IdentifyItem",
            Self::ItemCompose => "C2S_ItemCompose",
            Self::ItemEnhance2 => "C2S_ItemEnhance2",
            Self::CleanEnhance2Room => "C2S_CleanEnhance2Room",
            Self::StoneEpurate => "C2S_StoneEpurate",
            Self::StuffEpurate => "C2S_StuffEpurate",
            Self::TradeApplyStart => "C2S_TradeApplyStart",
            Self::TradeReplyStart => "C2S_TradeReplyStart",
            Self::TradePutItem => "C2S_TradePutItem",
            Self::TradeGetItem => "C2S_TradeGetItem",
            Self::TradeMonySync => "C2S_TradeMonySync",
            Self::TradeStateChange => "C2S_TradeStateChange",
            Self::ViewEquip => "C2S_ViewEquip",
            Self::ExchangeMoney => "C2S_ExchangeMoney",
            Self::BoxOperation => "C2S_BoxOperation",
            Self::InteractiveApply => "C2S_InteractiveApply",
            Self::InteractiveReply => "C2S_InteractiveReply",
            Self::InteractiveClean => "C2S_InteractiveClean",
            Self::SeparateItem => "C2S_SeparateItem",
            Self::StallApplyStart => "C2S_StallApplyStart",
            Self::StallReplyStart => "C2S_StallReplyStart",
            Self::StallPutItem => "C2S_StallPutItem",
            Self::StallGetItem => "C2S_StallGetItem",
            Self::StallStateChange => "C2S_StallStateChange",
            Self::SetMoodPhrase => "C2S_SetMoodPhrase",
            Self::SyncCompList => "C2S_SyncCompList",
            Self::NewTongHandler => "C2S_NewTongHandler",
            Self::GamePlugAnti => "C2S_GamePlugAnti",
            Self::RandomTaskCallBack => "C2S_RandomTaskCallBack",
            Self::DynChannelMsg => "C2S_DynChannelMsg",
            Self::CommonInputString => "C2S_CommonInputString",
            Self::CommonInputNumber => "C2S_CommonInputNumber",
            Self::LingShiCompose => "C2S_LingShiCompose",
            Self::CatchLifeSkill => "C2S_CatchLifeSkill",
            Self::RollAItem => "C2S_RollAItem",
            Self::CountDownChoice => "C2S_CountDownChoice",
            Self::ItemLockOp => "C2S_ItemLockOp",
            Self::NotifyBig => "C2S_NotifyBig",
            Self::MasterPrentice => "C2S_MasterPrentice",
            Self::BaGuaSuit => "C2S_BaGuaSuit",
            Self::SwordCollectorUpgrade => "C2S_SwordCollectorUpgrade",
            Self::SwordCollectorClean => "C2S_SwordCollectorClean",
            Self::GestConventionOperation => "C2S_GestConventionOperation",
            Self::GestConventionRankOp => "C2S_GestConventionRankOp",
            Self::QueryPlayerPos => "C2S_QueryPlayerPos",
            Self::GetNewbieGift => "C2S_GetNewbieGift",
            Self::ComposeSilingMountBegin => "C2S_ComposeSilingMountBegin",
            Self::ComposeSilingMountCancel => "C2S_ComposeSilingMountCancel",
            Self::OnNotifyString => "C2S_OnNotifyString",
            Self::CollectionOper => "C2S_CollectionOper",
            Self::PlayerSelectResult => "C2S_PlayerSelectResult",
            Self::SyncRequire => "C2S_SyncRequire",
            Self::AgentRequire => "C2S_AgentRequire",
            Self::FightTeamNotify => "C2S_FightTeamNotify",
            Self::MailOperation => "C2S_MailOperation",
            Self::WantedBossHandler => "C2S_WantedBossHandler",
            Self::IdentifyLeftPearl => "C2S_IdentifyLeftPearl",
            Self::QuenchLeftPearl => "C2S_QuenchLeftPearl",
            Self::DisassembleLeftPearl => "C2S_DisassembleLeftPearl",
            Self::ActCdkGetAward => "C2S_ActCDKGetAward",
            Self::ActiveCode => "C2S_ActiveCode",
        }
    }
}

impl TryFrom<u8> for C2sOpcode {
    type Error = ProtocolError;

    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0x23 => Ok(Self::NpcCommandSync),
            0x24 => Ok(Self::NpcImmedCommandSync),
            0x25 => Ok(Self::PlayerMoveItem),
            0x26 => Ok(Self::Notify),
            0x27 => Ok(Self::PlayerBuyCmd),
            0x28 => Ok(Self::PlayerAddProperty),
            0x29 => Ok(Self::SetQuickBar),
            0x2a => Ok(Self::Team),
            0x2b => Ok(Self::Pk),
            0x2c => Ok(Self::ItemBeset),
            0x2d => Ok(Self::IdentifyItem),
            0x2e => Ok(Self::ItemCompose),
            0x30 => Ok(Self::ItemEnhance2),
            0x31 => Ok(Self::CleanEnhance2Room),
            0x32 => Ok(Self::StoneEpurate),
            0x33 => Ok(Self::StuffEpurate),
            0x34 => Ok(Self::TradeApplyStart),
            0x35 => Ok(Self::TradeReplyStart),
            0x36 => Ok(Self::TradePutItem),
            0x37 => Ok(Self::TradeGetItem),
            0x38 => Ok(Self::TradeMonySync),
            0x39 => Ok(Self::TradeStateChange),
            0x3a => Ok(Self::ViewEquip),
            0x3b => Ok(Self::ExchangeMoney),
            0x3c => Ok(Self::BoxOperation),
            0x3d => Ok(Self::InteractiveApply),
            0x3e => Ok(Self::InteractiveReply),
            0x3f => Ok(Self::InteractiveClean),
            0x40 => Ok(Self::SeparateItem),
            0x41 => Ok(Self::StallApplyStart),
            0x42 => Ok(Self::StallReplyStart),
            0x43 => Ok(Self::StallPutItem),
            0x44 => Ok(Self::StallGetItem),
            0x45 => Ok(Self::StallStateChange),
            0x46 => Ok(Self::SetMoodPhrase),
            0x47 => Ok(Self::SyncCompList),
            0x48 => Ok(Self::NewTongHandler),
            0x49 => Ok(Self::GamePlugAnti),
            0x4a => Ok(Self::RandomTaskCallBack),
            0x4b => Ok(Self::DynChannelMsg),
            0x4c => Ok(Self::CommonInputString),
            0x4d => Ok(Self::CommonInputNumber),
            0x50 => Ok(Self::LingShiCompose),
            0x51 => Ok(Self::CatchLifeSkill),
            0x52 => Ok(Self::RollAItem),
            0x53 => Ok(Self::CountDownChoice),
            0x54 => Ok(Self::ItemLockOp),
            0x55 => Ok(Self::NotifyBig),
            0x57 => Ok(Self::MasterPrentice),
            0x58 => Ok(Self::BaGuaSuit),
            0x59 => Ok(Self::SwordCollectorUpgrade),
            0x5a => Ok(Self::SwordCollectorClean),
            0x5b => Ok(Self::GestConventionOperation),
            0x5c => Ok(Self::GestConventionRankOp),
            0x5f => Ok(Self::QueryPlayerPos),
            0x60 => Ok(Self::GetNewbieGift),
            0x61 => Ok(Self::ComposeSilingMountBegin),
            0x62 => Ok(Self::ComposeSilingMountCancel),
            0x63 => Ok(Self::OnNotifyString),
            0x64 => Ok(Self::CollectionOper),
            0x65 => Ok(Self::PlayerSelectResult),
            0x66 => Ok(Self::SyncRequire),
            0x67 => Ok(Self::AgentRequire),
            0x68 => Ok(Self::FightTeamNotify),
            0x69 => Ok(Self::MailOperation),
            0x6a => Ok(Self::WantedBossHandler),
            0x6b => Ok(Self::IdentifyLeftPearl),
            0x6c => Ok(Self::QuenchLeftPearl),
            0x6d => Ok(Self::DisassembleLeftPearl),
            0x6e => Ok(Self::ActCdkGetAward),
            0x6f => Ok(Self::ActiveCode),
            other => Err(ProtocolError::UnknownC2sOpcode(other)),
        }
    }
}

impl From<C2sOpcode> for u8 {
    #[inline]
    fn from(op: C2sOpcode) -> Self {
        op as u8
    }
}

/// Bảng các mã Opcode Server-To-Client (S2C) cốt lõi của phiên bản 2021
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum S2cOpcode {
    SyncTime = 0x20,
    PlayerStateSync = 0x21,
    CurPlayerSync = 0x22,
    PlayerNormalSync = 0x23,
    NpcNormalSync = 0x24,
    NpcPlayerTypeNormalSync = 0x25,
    NpcCommandSync = 0x26,
    NpcSecondarySync = 0x27,
    PlayerShowChat = 0x28,
    SysMsgSync = 0x29,
    PlayerDeathSync = 0x2a,
    ObjAddSync = 0x2b,
    ObjRemoveSync = 0x2c,
    ObjStateSync = 0x2d,
    ItemSync = 0x31,
    PlayerAttrSyncShort = 0x32,
    PlayerAttrSyncLong = 0x33,
    TradeSync = 0x34,
    TradeItemSync = 0x35,
    TradeMoneySync = 0x36,
    TradeDecisionSync = 0x37,
    PlayerMoveItemSync = 0x38,
    TeamSync = 0x39,
    SkillLevelSync = 0x3b,
    NpcSyncWithoutPos = 0x40,
    PlayerFactionSync = 0x41,
    PlayerReputeSync = 0x42,
    OpenSaleBoxSync = 0x43,
    SkillExpSync = 0x44,
    PlayerRankSync = 0x45,
    TongSync = 0x48,
    PlayerPkValueSync = 0x50,
    NotifyBig = 0x55,
    NpcWalkSync = 0x60,
    NpcRunSync = 0x61,
    NpcJumpSync = 0x62,
    NpcStandSync = 0x63,
    NpcAttackSync = 0x64,
    NpcMagicSync = 0x65,
    NpcHurtSync = 0x66,
    NpcDeathSync = 0x67,
    NpcSitSync = 0x68,
    NpcRideSync = 0x69,
    NpcMinSync = 0x6d,
    PlayerExpSync = 0x70,
    PlayerLevelUpSync = 0x71,
    PlayerLifeSync = 0x72,
    PlayerManaSync = 0x73,
    PlayerStaminaSync = 0x74,
    NpcMedSync = 0x7e,
    PingResponse = 0xe6,
}

impl S2cOpcode {
    /// Lấy đặc tả độ dài gói tin S2C
    pub const fn length_spec(self) -> PacketLengthSpec {
        match self {
            Self::SyncTime => PacketLengthSpec::Fixed(5),
            Self::PlayerStateSync => PacketLengthSpec::Fixed(9),
            Self::CurPlayerSync => PacketLengthSpec::Fixed(14),
            Self::PlayerNormalSync => PacketLengthSpec::Fixed(273),
            Self::NpcNormalSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 300, max_size: 2048 },
            Self::NpcPlayerTypeNormalSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 200, max_size: 2048 },
            Self::NpcCommandSync => PacketLengthSpec::VariableU32AtOffset1 { min_size: 23, max_size: 31 },
            Self::NpcSecondarySync => PacketLengthSpec::Fixed(23),
            Self::PlayerShowChat => PacketLengthSpec::VariableU16AtOffset1 { min_size: 4, max_size: 2048 },
            Self::SysMsgSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 4, max_size: 2048 },
            Self::PlayerDeathSync => PacketLengthSpec::Fixed(6),
            Self::ObjAddSync => PacketLengthSpec::Fixed(21),
            Self::ObjRemoveSync => PacketLengthSpec::Fixed(6),
            Self::ObjStateSync => PacketLengthSpec::Fixed(10),
            Self::ItemSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 97, max_size: 512 },
            Self::PlayerAttrSyncShort => PacketLengthSpec::Fixed(6),
            Self::PlayerAttrSyncLong => PacketLengthSpec::Fixed(10),
            Self::TradeSync => PacketLengthSpec::Fixed(6),
            Self::TradeItemSync => PacketLengthSpec::Fixed(14),
            Self::TradeMoneySync => PacketLengthSpec::Fixed(10),
            Self::TradeDecisionSync => PacketLengthSpec::Fixed(6),
            Self::PlayerMoveItemSync => PacketLengthSpec::Fixed(9),
            Self::TeamSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 4, max_size: 1024 },
            Self::SkillLevelSync => PacketLengthSpec::Fixed(7),
            Self::NpcSyncWithoutPos => PacketLengthSpec::Fixed(25),
            Self::PlayerFactionSync => PacketLengthSpec::Fixed(6),
            Self::PlayerReputeSync => PacketLengthSpec::Fixed(10),
            Self::OpenSaleBoxSync => PacketLengthSpec::Fixed(21),
            Self::SkillExpSync => PacketLengthSpec::Fixed(9),
            Self::PlayerRankSync => PacketLengthSpec::Fixed(6),
            Self::TongSync => PacketLengthSpec::VariableU16AtOffset1 { min_size: 4, max_size: 2048 },
            Self::PlayerPkValueSync => PacketLengthSpec::Fixed(6),
            Self::NotifyBig => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 65535 },
            Self::NpcWalkSync => PacketLengthSpec::Fixed(14),
            Self::NpcRunSync => PacketLengthSpec::Fixed(14),
            Self::NpcJumpSync => PacketLengthSpec::Fixed(14),
            Self::NpcStandSync => PacketLengthSpec::Fixed(10),
            Self::NpcAttackSync => PacketLengthSpec::Fixed(18),
            Self::NpcMagicSync => PacketLengthSpec::Fixed(18),
            Self::NpcHurtSync => PacketLengthSpec::Fixed(10),
            Self::NpcDeathSync => PacketLengthSpec::Fixed(10),
            Self::NpcSitSync => PacketLengthSpec::Fixed(10),
            Self::NpcRideSync => PacketLengthSpec::Fixed(10),
            Self::NpcMinSync => PacketLengthSpec::Fixed(9),
            Self::PlayerExpSync => PacketLengthSpec::Fixed(9),
            Self::PlayerLevelUpSync => PacketLengthSpec::Fixed(6),
            Self::PlayerLifeSync => PacketLengthSpec::Fixed(10),
            Self::PlayerManaSync => PacketLengthSpec::Fixed(10),
            Self::PlayerStaminaSync => PacketLengthSpec::Fixed(10),
            Self::NpcMedSync => PacketLengthSpec::Fixed(21),
            Self::PingResponse => PacketLengthSpec::Fixed(5),
        }
    }

    /// Tên đại diện của Opcode S2C
    pub const fn name(self) -> &'static str {
        match self {
            Self::SyncTime => "S2C_SyncTime",
            Self::PlayerStateSync => "S2C_PlayerStateSync",
            Self::CurPlayerSync => "S2C_CurPlayerSync",
            Self::PlayerNormalSync => "S2C_PlayerNormalSync",
            Self::NpcNormalSync => "S2C_NpcNormalSync",
            Self::NpcPlayerTypeNormalSync => "S2C_NpcPlayerTypeNormalSync",
            Self::NpcCommandSync => "S2C_NpcCommandSync",
            Self::NpcSecondarySync => "S2C_NpcSecondarySync",
            Self::PlayerShowChat => "S2C_PlayerShowChat",
            Self::SysMsgSync => "S2C_SysMsgSync",
            Self::PlayerDeathSync => "S2C_PlayerDeathSync",
            Self::ObjAddSync => "S2C_ObjAddSync",
            Self::ObjRemoveSync => "S2C_ObjRemoveSync",
            Self::ObjStateSync => "S2C_ObjStateSync",
            Self::ItemSync => "S2C_ItemSync",
            Self::PlayerAttrSyncShort => "S2C_PlayerAttrSyncShort",
            Self::PlayerAttrSyncLong => "S2C_PlayerAttrSyncLong",
            Self::TradeSync => "S2C_TradeSync",
            Self::TradeItemSync => "S2C_TradeItemSync",
            Self::TradeMoneySync => "S2C_TradeMoneySync",
            Self::TradeDecisionSync => "S2C_TradeDecisionSync",
            Self::PlayerMoveItemSync => "S2C_PlayerMoveItemSync",
            Self::TeamSync => "S2C_TeamSync",
            Self::SkillLevelSync => "S2C_SkillLevelSync",
            Self::NpcSyncWithoutPos => "S2C_NpcSyncWithoutPos",
            Self::PlayerFactionSync => "S2C_PlayerFactionSync",
            Self::PlayerReputeSync => "S2C_PlayerReputeSync",
            Self::OpenSaleBoxSync => "S2C_OpenSaleBoxSync",
            Self::SkillExpSync => "S2C_SkillExpSync",
            Self::PlayerRankSync => "S2C_PlayerRankSync",
            Self::TongSync => "S2C_TongSync",
            Self::PlayerPkValueSync => "S2C_PlayerPKValueSync",
            Self::NotifyBig => "S2C_NotifyBig",
            Self::NpcWalkSync => "S2C_NpcWalkSync",
            Self::NpcRunSync => "S2C_NpcRunSync",
            Self::NpcJumpSync => "S2C_NpcJumpSync",
            Self::NpcStandSync => "S2C_NpcStandSync",
            Self::NpcAttackSync => "S2C_NpcAttackSync",
            Self::NpcMagicSync => "S2C_NpcMagicSync",
            Self::NpcHurtSync => "S2C_NpcHurtSync",
            Self::NpcDeathSync => "S2C_NpcDeathSync",
            Self::NpcSitSync => "S2C_NpcSitSync",
            Self::NpcRideSync => "S2C_NpcRideSync",
            Self::NpcMinSync => "S2C_NpcMinSync",
            Self::PlayerExpSync => "S2C_PlayerExpSync",
            Self::PlayerLevelUpSync => "S2C_PlayerLevelUpSync",
            Self::PlayerLifeSync => "S2C_PlayerLifeSync",
            Self::PlayerManaSync => "S2C_PlayerManaSync",
            Self::PlayerStaminaSync => "S2C_PlayerStaminaSync",
            Self::NpcMedSync => "S2C_NpcMedSync",
            Self::PingResponse => "S2C_PingResponse",
        }
    }
}

impl TryFrom<u8> for S2cOpcode {
    type Error = ProtocolError;

    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0x20 => Ok(Self::SyncTime),
            0x21 => Ok(Self::PlayerStateSync),
            0x22 => Ok(Self::CurPlayerSync),
            0x23 => Ok(Self::PlayerNormalSync),
            0x24 => Ok(Self::NpcNormalSync),
            0x25 => Ok(Self::NpcPlayerTypeNormalSync),
            0x26 => Ok(Self::NpcCommandSync),
            0x27 => Ok(Self::NpcSecondarySync),
            0x28 => Ok(Self::PlayerShowChat),
            0x29 => Ok(Self::SysMsgSync),
            0x2a => Ok(Self::PlayerDeathSync),
            0x2b => Ok(Self::ObjAddSync),
            0x2c => Ok(Self::ObjRemoveSync),
            0x2d => Ok(Self::ObjStateSync),
            0x31 => Ok(Self::ItemSync),
            0x32 => Ok(Self::PlayerAttrSyncShort),
            0x33 => Ok(Self::PlayerAttrSyncLong),
            0x34 => Ok(Self::TradeSync),
            0x35 => Ok(Self::TradeItemSync),
            0x36 => Ok(Self::TradeMoneySync),
            0x37 => Ok(Self::TradeDecisionSync),
            0x38 => Ok(Self::PlayerMoveItemSync),
            0x39 => Ok(Self::TeamSync),
            0x3b => Ok(Self::SkillLevelSync),
            0x40 => Ok(Self::NpcSyncWithoutPos),
            0x41 => Ok(Self::PlayerFactionSync),
            0x42 => Ok(Self::PlayerReputeSync),
            0x43 => Ok(Self::OpenSaleBoxSync),
            0x44 => Ok(Self::SkillExpSync),
            0x45 => Ok(Self::PlayerRankSync),
            0x48 => Ok(Self::TongSync),
            0x50 => Ok(Self::PlayerPkValueSync),
            0x55 => Ok(Self::NotifyBig),
            0x60 => Ok(Self::NpcWalkSync),
            0x61 => Ok(Self::NpcRunSync),
            0x62 => Ok(Self::NpcJumpSync),
            0x63 => Ok(Self::NpcStandSync),
            0x64 => Ok(Self::NpcAttackSync),
            0x65 => Ok(Self::NpcMagicSync),
            0x66 => Ok(Self::NpcHurtSync),
            0x67 => Ok(Self::NpcDeathSync),
            0x68 => Ok(Self::NpcSitSync),
            0x69 => Ok(Self::NpcRideSync),
            0x6d => Ok(Self::NpcMinSync),
            0x70 => Ok(Self::PlayerExpSync),
            0x71 => Ok(Self::PlayerLevelUpSync),
            0x72 => Ok(Self::PlayerLifeSync),
            0x73 => Ok(Self::PlayerManaSync),
            0x74 => Ok(Self::PlayerStaminaSync),
            0x7e => Ok(Self::NpcMedSync),
            0xe6 => Ok(Self::PingResponse),
            other => Err(ProtocolError::UnknownS2cOpcode(other)),
        }
    }
}

impl From<S2cOpcode> for u8 {
    #[inline]
    fn from(op: S2cOpcode) -> Self {
        op as u8
    }
}

/// Kiểm tra tính hợp lệ và trả về kích thước kỳ vọng của gói tin C2S độc lập
pub fn validate_c2s_frame(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let opcode = C2sOpcode::try_from(raw[0])?;
    validate_exact_packet_frame(raw[0], opcode.length_spec(), raw)
}

/// Kiểm tra tính hợp lệ và trả về kích thước kỳ vọng của gói tin S2C độc lập
pub fn validate_s2c_frame(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let opcode = S2cOpcode::try_from(raw[0])?;
    validate_exact_packet_frame(raw[0], opcode.length_spec(), raw)
}

/// Trích xuất kích thước gói tin C2S từ luồng buffer (có thể chứa nhiều byte hơn 1 gói)
pub fn inspect_c2s_frame_len(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let opcode = C2sOpcode::try_from(raw[0])?;
    inspect_packet_frame_len(raw[0], opcode.length_spec(), raw)
}

/// Trích xuất kích thước gói tin S2C từ luồng buffer (có thể chứa nhiều byte hơn 1 gói)
pub fn inspect_s2c_frame_len(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let opcode = S2cOpcode::try_from(raw[0])?;
    inspect_packet_frame_len(raw[0], opcode.length_spec(), raw)
}

fn inspect_packet_frame_len(
    opcode_byte: u8,
    spec: PacketLengthSpec,
    raw: &[u8],
) -> Result<usize, ProtocolError> {
    match spec {
        PacketLengthSpec::Fixed(expected) => Ok(expected),
        PacketLengthSpec::Range { min, max } => {
            if raw.len() < min {
                return Err(ProtocolError::UnexpectedEof {
                    expected: min,
                    actual: raw.len(),
                });
            }
            Ok(raw.len().min(max))
        }
        PacketLengthSpec::VariableU16AtOffset1 { min_size, max_size } => {
            if raw.len() < 3 {
                return Err(ProtocolError::UnexpectedEof {
                    expected: 3,
                    actual: raw.len(),
                });
            }
            let w_len = u16::from_le_bytes([raw[1], raw[2]]) as usize;
            let total_len = w_len + 1; // VA 0x0067b834: expected_len = *(u16*)(pProtocol + 1) + 1
            if total_len < min_size {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: min_size,
                    actual: total_len,
                });
            }
            if total_len > max_size {
                return Err(ProtocolError::PacketTooLarge {
                    actual: total_len,
                    max: max_size,
                });
            }
            Ok(total_len)
        }
        PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
            if raw.len() < 5 {
                return Err(ProtocolError::UnexpectedEof {
                    expected: 5,
                    actual: raw.len(),
                });
            }
            let w_len = u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]) as usize;
            let total_len = w_len + 1;
            if total_len < min_size {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: min_size,
                    actual: total_len,
                });
            }
            if total_len > max_size {
                return Err(ProtocolError::PacketTooLarge {
                    actual: total_len,
                    max: max_size,
                });
            }
            Ok(total_len)
        }
        PacketLengthSpec::VariableSubOpcode { min_size }
        | PacketLengthSpec::Unknown { min_size } => {
            if raw.len() < min_size {
                return Err(ProtocolError::UnexpectedEof {
                    expected: min_size,
                    actual: raw.len(),
                });
            }
            Ok(raw.len())
        }
    }
}

fn validate_exact_packet_frame(
    opcode_byte: u8,
    spec: PacketLengthSpec,
    raw: &[u8],
) -> Result<usize, ProtocolError> {
    match spec {
        PacketLengthSpec::Fixed(expected) => {
            if raw.len() < expected {
                return Err(ProtocolError::UnexpectedEof {
                    expected,
                    actual: raw.len(),
                });
            }
            if raw.len() > expected {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected,
                    actual: raw.len(),
                });
            }
            Ok(expected)
        }
        PacketLengthSpec::Range { min, max } => {
            if raw.len() < min {
                return Err(ProtocolError::UnexpectedEof {
                    expected: min,
                    actual: raw.len(),
                });
            }
            if raw.len() > max {
                return Err(ProtocolError::PacketTooLarge {
                    actual: raw.len(),
                    max,
                });
            }
            Ok(raw.len())
        }
        PacketLengthSpec::VariableU16AtOffset1 { min_size, max_size } => {
            if raw.len() < 3 {
                return Err(ProtocolError::UnexpectedEof {
                    expected: 3,
                    actual: raw.len(),
                });
            }
            let w_len = u16::from_le_bytes([raw[1], raw[2]]) as usize;
            let total_len = w_len + 1;
            if total_len < min_size {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: min_size,
                    actual: total_len,
                });
            }
            if total_len > max_size {
                return Err(ProtocolError::PacketTooLarge {
                    actual: total_len,
                    max: max_size,
                });
            }
            if raw.len() < total_len {
                return Err(ProtocolError::UnexpectedEof {
                    expected: total_len,
                    actual: raw.len(),
                });
            }
            if raw.len() > total_len {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: total_len,
                    actual: raw.len(),
                });
            }
            Ok(total_len)
        }
        PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
            if raw.len() < 5 {
                return Err(ProtocolError::UnexpectedEof {
                    expected: 5,
                    actual: raw.len(),
                });
            }
            let w_len = u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]) as usize;
            let total_len = w_len + 1;
            if total_len < min_size {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: min_size,
                    actual: total_len,
                });
            }
            if total_len > max_size {
                return Err(ProtocolError::PacketTooLarge {
                    actual: total_len,
                    max: max_size,
                });
            }
            if raw.len() < total_len {
                return Err(ProtocolError::UnexpectedEof {
                    expected: total_len,
                    actual: raw.len(),
                });
            }
            if raw.len() > total_len {
                return Err(ProtocolError::LengthMismatch {
                    opcode: opcode_byte,
                    expected: total_len,
                    actual: raw.len(),
                });
            }
            Ok(total_len)
        }
        PacketLengthSpec::VariableSubOpcode { min_size }
        | PacketLengthSpec::Unknown { min_size } => {
            if raw.len() < min_size {
                return Err(ProtocolError::UnexpectedEof {
                    expected: min_size,
                    actual: raw.len(),
                });
            }
            Ok(raw.len())
        }
    }
}

