use crate::error::ProtocolError;

/// Đặc tả quy tắc xác định độ dài gói tin
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketLengthSpec {
    /// Gói tin có kích thước cố định (tính cả byte opcode đầu tiên)
    Fixed(usize),
    /// Gói tin có phạm vi kích thước hợp lệ [min, max] (ví dụ: `C2S_PK` 7..=14)
    Range { min: usize, max: usize },
    /// Variable-length framing used on server C2S packets:
    /// Offset 1..=2 stores `wLength` (u16 little-endian), total size = `wLength + 1`
    /// (verified at `SO2GameSvrD_unpacked.bin` C2S framer `VA 0x0067b834`).
    VariableU16AtOffset1 { min_size: usize, max_size: usize },
    /// Variable-length framing used by the JX2 2021 client S2C framer (`z_unpacked.exe`
    /// `VA 0x0040eae0 -> 0x0040eb38`: `mov ecx, dword ptr [eax+1]; add ecx, 1`) and select
    /// C2S packets (e.g. `C2S_PlayerSelectResult` 0x65):
    /// Offset 1..=4 stores `wLength` (u32 little-endian), total size = `wLength + 1`.
    VariableU32AtOffset1 { min_size: usize, max_size: usize },
    /// Gói tin đa hợp dựa trên sub-opcode (ví dụ: `C2S_Notify`)
    VariableSubOpcode { min_size: usize },
    /// Gói tin chưa xác định kích thước cố định
    Unknown { min_size: usize },
}

/// Bảng `g_nProtocolSize` đọc trực tiếp từ tiến trình `SO2GameSvrD` 2021 đang chạy
/// (`exe_sha256 = 882c89f3…`, `data_sha256 = 8c1fa440…492f`).
///
/// Index = `opcode - 0x1F`; giá trị `-1` nghĩa là gói động, độ dài lấy từ
/// `u16 wLength` tại `+0x01` (`total_len = wLength + 1`, khớp `CheckProtocolSize`
/// tại `VA 0x0067b834`). Bảng có 85 phần tử cho opcode `0x1F..=0x73`; `0x1F` không dùng.
///
/// This table covers C2S opcodes only (`SO2GameSvrD`). The `0x70..=0x73` entries below are
/// C2S runtime-table entries, not S2C. S2C `0x70..=0x74` live in a different table in
/// `z_unpacked.exe` (`0x008F758C + opcode*4`) and were corrected by TASK-11-04-02.
pub const G_N_PROTOCOL_SIZE: [i32; 85] = [
    -1,  // 0x1F (unused)
    5,   // 0x20
    97,  // 0x21
    1,   // 0x22
    -1,  // 0x23 NpcCommandSync
    18,  // 0x24 NpcImmedCommandSync
    7,   // 0x25 PlayerMoveItem
    6,   // 0x26 Notify
    7,   // 0x27 PlayerBuyCmd
    11,  // 0x28 PlayerAddProperty
    9,   // 0x29 SetQuickBar
    10,  // 0x2A Team
    -1,  // 0x2B Pk
    17,  // 0x2C ItemBeset
    5,   // 0x2D IdentifyItem
    5,   // 0x2E ItemCompose
    -1,  // 0x2F
    2,   // 0x30 ItemEnhance2
    4,   // 0x31 CleanEnhance2Room
    13,  // 0x32 StoneEpurate
    4,   // 0x33 StuffEpurate
    5,   // 0x34 TradeApplyStart
    6,   // 0x35 TradeReplyStart
    6,   // 0x36 TradePutItem
    3,   // 0x37 TradeGetItem
    5,   // 0x38 TradeMonySync
    2,   // 0x39 TradeStateChange
    5,   // 0x3A ViewEquip
    7,   // 0x3B ExchangeMoney
    130, // 0x3C BoxOperation
    6,   // 0x3D InteractiveApply
    6,   // 0x3E InteractiveReply
    1,   // 0x3F InteractiveClean
    6,   // 0x40 SeparateItem
    33,  // 0x41 StallSetSellAdv
    -1,  // 0x42 StallMarkPrice
    5,   // 0x43 StallSetSellState
    5,   // 0x44 StallViewStall
    13,  // 0x45 StallBuy
    -1,  // 0x46 SetMoodPhrase
    6,   // 0x47 SyncCompList
    -1,  // 0x48 NewTongHandler
    -1,  // 0x49 GamePlugAnti
    9,   // 0x4A RandomTaskCallBack
    -1,  // 0x4B DynChannelMsg
    -1,  // 0x4C CommonInputString
    9,   // 0x4D CommonInputNumber
    -1,  // 0x4E
    9,   // 0x4F
    41,  // 0x50 LingShiCompose
    9,   // 0x51 CatchLifeSkill
    10,  // 0x52 RollAItem
    6,   // 0x53 CountDownChoice
    130, // 0x54 ItemLockOp
    10,  // 0x55 NotifyBig
    -1,  // 0x56
    -1,  // 0x57 MasterPrentice
    66,  // 0x58 BaGuaSuit
    1,   // 0x59 SwordCollectorUpgrade
    1,   // 0x5A SwordCollectorClean
    6,   // 0x5B GestConventionOperation
    10,  // 0x5C GestConventionRankOp
    1,   // 0x5D
    33,  // 0x5E
    33,  // 0x5F QueryPlayerPos
    5,   // 0x60 GetNewbieGift
    1,   // 0x61 ComposeSilingMountBegin
    1,   // 0x62 ComposeSilingMountCancel
    38,  // 0x63 OnNotifyString
    40,  // 0x64 CollectionOper
    -1,  // 0x65 PlayerSelectResult
    -1,  // 0x66 SyncRequire
    -1,  // 0x67 AgentRequire
    -1,  // 0x68 FightTeamNotify
    -1,  // 0x69 MailOperation
    -1,  // 0x6A WantedBossHandler
    5,   // 0x6B IdentifyLeftPearl
    5,   // 0x6C QuenchLeftPearl
    -1,  // 0x6D DisassembleLeftPearl
    5,   // 0x6E ActCdkGetAward
    33,  // 0x6F ActiveCode
    -1,  // 0x70
    -1,  // 0x71 ExtendChat
    -1,  // 0x72
    -1,  // 0x73
];

/// Tra cứu kích thước C2S từ bảng runtime; trả `None` nếu opcode ngoài `0x20..=0x73`.
#[inline]
pub fn c2s_protocol_size(opcode: u8) -> Option<i32> {
    if (0x20..=0x73).contains(&opcode) {
        Some(G_N_PROTOCOL_SIZE[(opcode - 0x1F) as usize])
    } else {
        None
    }
}

/// Spec tương ứng cho một opcode C2S: ưu tiên `length_spec()` của biến thể đã biết
/// (để giữ min/max chính xác), fallback về bảng runtime cho opcode chưa có enum.
fn c2s_spec_for_opcode(opcode: u8) -> Option<PacketLengthSpec> {
    if let Ok(known) = C2sOpcode::try_from(opcode) {
        return Some(known.length_spec());
    }
    match c2s_protocol_size(opcode)? {
        -1 => Some(PacketLengthSpec::VariableU16AtOffset1 {
            min_size: 3,
            max_size: 65535,
        }),
        size if size > 0 => Some(PacketLengthSpec::Fixed(size as usize)),
        _ => None,
    }
}

/// Bảng toàn bộ 71 mã Opcode Client-To-Server (C2S) của phiên bản Võ Lâm Truyền Kỳ 2 (2021)
/// Trích xuất từ `KProtocolProcess::KProtocolProcess()` (`VA 0x00663124`) trong `SO2GameSvrD_unpacked.bin`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum C2sOpcode {
    SyncTime = 0x20,
    SyncEnd = 0x22,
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
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x2f = 0x2f,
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
    StallSetSellAdv = 0x41,
    StallMarkPrice = 0x42,
    StallSetSellState = 0x43,
    StallViewStall = 0x44,
    StallBuy = 0x45,
    SetMoodPhrase = 0x46,
    SyncCompList = 0x47,
    NewTongHandler = 0x48,
    GamePlugAnti = 0x49,
    RandomTaskCallBack = 0x4a,
    DynChannelMsg = 0x4b,
    CommonInputString = 0x4c,
    CommonInputNumber = 0x4d,
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x4e = 0x4e,
    /// Active ping-echo of S2C 0x73 (z_unpacked.exe 0x004e41f0..0x004e4265, 9 B).
    PingEcho = 0x4f,
    LingShiCompose = 0x50,
    CatchLifeSkill = 0x51,
    RollAItem = 0x52,
    CountDownChoice = 0x53,
    ItemLockOp = 0x54,
    NotifyBig = 0x55,
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x56 = 0x56,
    MasterPrentice = 0x57,
    BaGuaSuit = 0x58,
    SwordCollectorUpgrade = 0x59,
    SwordCollectorClean = 0x5a,
    GestConventionOperation = 0x5b,
    GestConventionRankOp = 0x5c,
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x5d = 0x5d,
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x5e = 0x5e,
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
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x70 = 0x70,
    ExtendChat = 0x71,
    /// Active Friend/Relation Relay protocol (z_unpacked.exe 0x00418e7c, 0x00418fa8, 0x0041983c, VarU32).
    FriendRelation = 0x72,
    /// UnusedNullSlot (SO2GameSvrD KProtocolProcess 0x00663124..0x00663a70 NULL; 0 client builders).
    Unverified0x73 = 0x73,
}

impl C2sOpcode {
    /// Lấy đặc tả độ dài gói tin C2S
    pub const fn length_spec(self) -> PacketLengthSpec {
        match self {
            Self::SyncTime => PacketLengthSpec::Fixed(5),
            Self::SyncEnd => PacketLengthSpec::Fixed(1),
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
            Self::Unverified0x2f => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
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
            Self::StallSetSellAdv => PacketLengthSpec::Fixed(33),
            // u32 wLength at +0x01 with upper 16 bits 0 (SO2GameSvrD 0x0066a014; 1..=7 entries -> 17..=65 B).
            Self::StallMarkPrice => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 17,
                max_size: 65,
            },
            Self::StallSetSellState => PacketLengthSpec::Fixed(5),
            Self::StallViewStall => PacketLengthSpec::Fixed(5),
            Self::StallBuy => PacketLengthSpec::Fixed(13),
            // z_unpacked.exe 0x0050b650 & SO2GameSvrD 0x0066a186: u32 wLength = 4 + len_with_nul (1..=32) -> 6..=37 B.
            Self::SetMoodPhrase => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 37,
            },
            Self::SyncCompList => PacketLengthSpec::Fixed(6),
            // u32 wLength at +0x01 with upper 16 bits 0 (SO2GameSvrD 0x0067b892 / 0x0087ee82 / 0x00832bee).
            Self::NewTongHandler => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            // z_unpacked.exe 0x0050bba0..0x0050bbf6: exact 8-byte packet (wLength = 7).
            Self::GamePlugAnti => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 8,
                max_size: 8,
            },
            Self::RandomTaskCallBack => PacketLengthSpec::Fixed(9),
            // u32 wLength at +0x01 with upper 16 bits 0 (SO2GameSvrD 0x0067b892 / 0x0087ee82 / 0x00832bee).
            Self::DynChannelMsg => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            // z_unpacked.exe 0x0050ba50 & SO2GameSvrD 0x0066a4b0: u32 wLength = 10 + len_with_nul
            Self::CommonInputString => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 12,
                max_size: 267,
            },
            Self::CommonInputNumber => PacketLengthSpec::Fixed(9),
            Self::Unverified0x4e => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::PingEcho => PacketLengthSpec::Fixed(9),
            Self::LingShiCompose => PacketLengthSpec::Fixed(41),
            Self::CatchLifeSkill => PacketLengthSpec::Fixed(9),
            Self::RollAItem => PacketLengthSpec::Fixed(10),
            Self::CountDownChoice => PacketLengthSpec::Fixed(6),
            Self::ItemLockOp => PacketLengthSpec::Fixed(130),
            Self::NotifyBig => PacketLengthSpec::Fixed(10),
            Self::Unverified0x56 => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            // z_unpacked.exe 0x0050c0a0..0x0050c254: u32 wLength at +0x01; sub 0x00..=0x0e span 6..=134 B.
            Self::MasterPrentice => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 134,
            },
            Self::BaGuaSuit => PacketLengthSpec::Fixed(66),
            Self::SwordCollectorUpgrade => PacketLengthSpec::Fixed(1),
            Self::SwordCollectorClean => PacketLengthSpec::Fixed(1),
            Self::GestConventionOperation => PacketLengthSpec::Fixed(6),
            Self::GestConventionRankOp => PacketLengthSpec::Fixed(10),
            Self::Unverified0x5d => PacketLengthSpec::Fixed(1),
            Self::Unverified0x5e => PacketLengthSpec::Fixed(33),
            Self::QueryPlayerPos => PacketLengthSpec::Fixed(33),
            Self::GetNewbieGift => PacketLengthSpec::Fixed(5),
            Self::ComposeSilingMountBegin => PacketLengthSpec::Fixed(1),
            Self::ComposeSilingMountCancel => PacketLengthSpec::Fixed(1),
            Self::OnNotifyString => PacketLengthSpec::Fixed(38),
            Self::CollectionOper => PacketLengthSpec::Fixed(40),
            Self::PlayerSelectResult => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 18,
                max_size: 4096,
            },
            // See docs/evidence/c2s-opcode-and-action-subtable-parity.md for the u32 length field.
            Self::SyncRequire => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::AgentRequire => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::FightTeamNotify => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::MailOperation => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 4096,
            },
            Self::WantedBossHandler => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::IdentifyLeftPearl => PacketLengthSpec::Fixed(5),
            Self::QuenchLeftPearl => PacketLengthSpec::Fixed(5),
            Self::DisassembleLeftPearl => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 10,
                max_size: 4096,
            },
            Self::ActCdkGetAward => PacketLengthSpec::Fixed(5),
            Self::ActiveCode => PacketLengthSpec::Fixed(33),
            Self::Unverified0x70 => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
            Self::ExtendChat => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 7,
                max_size: 4096,
            },
            Self::FriendRelation => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::Unverified0x73 => PacketLengthSpec::VariableU16AtOffset1 {
                min_size: 3,
                max_size: 65535,
            },
        }
    }

    /// Tên đại diện của Opcode C2S
    pub const fn name(self) -> &'static str {
        match self {
            Self::SyncTime => "C2S_SyncTime",
            Self::SyncEnd => "C2S_SyncEnd",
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
            Self::Unverified0x2f => "C2S_Unverified0x2f",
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
            Self::StallSetSellAdv => "C2S_StallSetSellAdv",
            Self::StallMarkPrice => "C2S_StallMarkPrice",
            Self::StallSetSellState => "C2S_StallSetSellState",
            Self::StallViewStall => "C2S_StallViewStall",
            Self::StallBuy => "C2S_StallBuy",
            Self::SetMoodPhrase => "C2S_SetMoodPhrase",
            Self::SyncCompList => "C2S_SyncCompList",
            Self::NewTongHandler => "C2S_NewTongHandler",
            Self::GamePlugAnti => "C2S_GamePlugAnti",
            Self::RandomTaskCallBack => "C2S_RandomTaskCallBack",
            Self::DynChannelMsg => "C2S_DynChannelMsg",
            Self::CommonInputString => "C2S_CommonInputString",
            Self::CommonInputNumber => "C2S_CommonInputNumber",
            Self::Unverified0x4e => "C2S_Unverified0x4e",
            Self::PingEcho => "C2S_PingEcho",
            Self::LingShiCompose => "C2S_LingShiCompose",
            Self::CatchLifeSkill => "C2S_CatchLifeSkill",
            Self::RollAItem => "C2S_RollAItem",
            Self::CountDownChoice => "C2S_CountDownChoice",
            Self::ItemLockOp => "C2S_ItemLockOp",
            Self::NotifyBig => "C2S_NotifyBig",
            Self::Unverified0x56 => "C2S_Unverified0x56",
            Self::MasterPrentice => "C2S_MasterPrentice",
            Self::BaGuaSuit => "C2S_BaGuaSuit",
            Self::SwordCollectorUpgrade => "C2S_SwordCollectorUpgrade",
            Self::SwordCollectorClean => "C2S_SwordCollectorClean",
            Self::GestConventionOperation => "C2S_GestConventionOperation",
            Self::GestConventionRankOp => "C2S_GestConventionRankOp",
            Self::Unverified0x5d => "C2S_Unverified0x5d",
            Self::Unverified0x5e => "C2S_Unverified0x5e",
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
            Self::Unverified0x70 => "C2S_Unverified0x70",
            Self::ExtendChat => "C2S_ExtendChat",
            Self::FriendRelation => "C2S_FriendRelation",
            Self::Unverified0x73 => "C2S_Unverified0x73",
        }
    }
}

impl TryFrom<u8> for C2sOpcode {
    type Error = ProtocolError;

    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0x20 => Ok(Self::SyncTime),
            0x22 => Ok(Self::SyncEnd),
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
            0x2f => Ok(Self::Unverified0x2f),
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
            0x41 => Ok(Self::StallSetSellAdv),
            0x42 => Ok(Self::StallMarkPrice),
            0x43 => Ok(Self::StallSetSellState),
            0x44 => Ok(Self::StallViewStall),
            0x45 => Ok(Self::StallBuy),
            0x46 => Ok(Self::SetMoodPhrase),
            0x47 => Ok(Self::SyncCompList),
            0x48 => Ok(Self::NewTongHandler),
            0x49 => Ok(Self::GamePlugAnti),
            0x4a => Ok(Self::RandomTaskCallBack),
            0x4b => Ok(Self::DynChannelMsg),
            0x4c => Ok(Self::CommonInputString),
            0x4d => Ok(Self::CommonInputNumber),
            0x4e => Ok(Self::Unverified0x4e),
            0x4f => Ok(Self::PingEcho),
            0x50 => Ok(Self::LingShiCompose),
            0x51 => Ok(Self::CatchLifeSkill),
            0x52 => Ok(Self::RollAItem),
            0x53 => Ok(Self::CountDownChoice),
            0x54 => Ok(Self::ItemLockOp),
            0x55 => Ok(Self::NotifyBig),
            0x56 => Ok(Self::Unverified0x56),
            0x57 => Ok(Self::MasterPrentice),
            0x58 => Ok(Self::BaGuaSuit),
            0x59 => Ok(Self::SwordCollectorUpgrade),
            0x5a => Ok(Self::SwordCollectorClean),
            0x5b => Ok(Self::GestConventionOperation),
            0x5c => Ok(Self::GestConventionRankOp),
            0x5d => Ok(Self::Unverified0x5d),
            0x5e => Ok(Self::Unverified0x5e),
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
            0x70 => Ok(Self::Unverified0x70),
            0x71 => Ok(Self::ExtendChat),
            0x72 => Ok(Self::FriendRelation),
            0x73 => Ok(Self::Unverified0x73),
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

/// Authoritative 141-entry S2C size table from `z_unpacked.exe` (`VA 0x008f760c..0x008f783f`,
/// `0x008f758c + opcode * 4`) covering opcodes `0x20..=0xac`.
/// `-1` denotes variable-length `u32` at `+0x01` (`total_len = wLength + 1`).
/// See `docs/evidence/gameserver-s2c-demux-and-handshake.md` (§2).
pub const G_N_S2C_PROTOCOL_SIZE: [i32; 141] = [
    9, 1, 14, 273, -1, 17, -1, 23, -1, 9, 9, 21, -1, 6, -1, 6, // 0x20..=0x2f
    7, -1, 6, 10, -1, 10, 10, 10, 9, -1, -1, 7, 23, -1, -1, -1, // 0x30..=0x3f
    25, 2, 3, 21, 9, 6, 5, 2, 5, 3591, 7, 10, 6, 7, 6, 15, // 0x40..=0x4f
    9, -1, 6, 11, 9, 25, 1, 21, 77, 37, -1, -1, 45, 135, -1, 7, // 0x50..=0x5f
    5, -1, -1, -1, -1, 78, 135, -1, 2, 5, 5, 11, 78, 9, 14, -1, // 0x60..=0x6f
    13, -1, 9, 9, -1, 5, 4, -1, 1, 96, -1, 1, -1, 9, 21, -1, // 0x70..=0x7f
    -1, 11, 41, -1, -1, 7, 7, 65, 13, 9, 10, 45, -1, 13, 11, 262, // 0x80..=0x8f
    6, 5, 1028, 61, 721, 134, 58, 1, -1, -1, -1, -1, -1, 41, 721, 45, // 0x90..=0x9f
    449, 449, 41, -1, 29, -1, -1, -1, 5, 5, 5, 9, 101, // 0xa0..=0xac
];

/// Looks up the raw S2C protocol size for `opcode` in `0x20..=0xac`.
#[inline]
pub fn s2c_protocol_size(opcode: u8) -> Option<i32> {
    if opcode < 0x20 {
        return None;
    }
    G_N_S2C_PROTOCOL_SIZE.get((opcode - 0x20) as usize).copied()
}

/// Resolves the [`PacketLengthSpec`] for an S2C opcode, preferring [`S2cOpcode::length_spec`]
/// for known variants before falling back to [`G_N_S2C_PROTOCOL_SIZE`].
pub fn s2c_spec_for_opcode(opcode: u8) -> Option<PacketLengthSpec> {
    if let Ok(known) = S2cOpcode::try_from(opcode) {
        return Some(known.length_spec());
    }
    match s2c_protocol_size(opcode)? {
        -1 => Some(PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 5,
            max_size: 65536,
        }),
        sz if sz > 0 => Some(PacketLengthSpec::Fixed(sz as usize)),
        _ => None,
    }
}

/// Bảng các mã Opcode Server-To-Client (S2C) cốt lõi của phiên bản 2021
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum S2cOpcode {
    // Verified in `SO2GameSvrD_unpacked.bin` (`0x00487eb6..0x00487f84`) & `z_unpacked.exe`
    // (`0x004e28e0 -> 0x00489aa0`): `0x20` is `S2C_SyncTime` RTT tick response (Fixed 9 bytes), not login.
    SyncTime = 0x20,
    // See docs/evidence/gameserver-s2c-demux-and-handshake.md (§4).
    SyncEnd = 0x21,
    SyncWorld = 0x22,
    PlayerNormalSync = 0x23,
    NpcNormalSync = 0x24,
    NpcPosMinSync = 0x25,
    NpcCommandSync = 0x26,
    NpcSecondarySync = 0x27,
    PlayerShowChat = 0x28,
    NpcRemoveSync = 0x29,
    NpcDeathSync = 0x2a,
    MissileSync = 0x2b,
    ObjAddSync = 0x2c,
    ObjSyncState = 0x2d,
    ObjSyncData = 0x2e,
    ObjRemove = 0x2f,
    ItemSync = 0x31,
    PlayerAttrSyncShort = 0x32,
    PlayerAttrSyncLong = 0x33,
    NpcTagValueSync = 0x34,
    /// Identifies the client build's three fixed-length overhead feedback messages. Legacy anchor: 0x004e1966.
    CombatFeedbackHit = 0x35,
    CombatFeedbackPopup = 0x36,
    CombatFeedbackExp = 0x37,
    QuickBarSync = 0x38,
    TeamSync = 0x39,
    PlayerPkSync = 0x3a,
    ItemCountSync = 0x3b,
    ChatChannel = 0x3d,
    FriendRelationSync = 0x3e,
    NpcSyncWithoutPos = 0x40,
    PlayerFactionSync = 0x41,
    SystemMessageId = 0x42,
    IdentifyItemSync = 0x43,
    ItemDurabilitySync = 0x44,
    TradeStartSync = 0x45,
    TradeApplySync = 0x46,
    TradeStateSync = 0x47,
    TradeMoneySync = 0x48,
    ExchangeMoneySync = 0x4a,
    BoxOperationSync = 0x4b,
    NpcBattleStateSync = 0x4c,
    CombatStatusShort = 0x4d,
    LifeSkillSync = 0x4f,
    SyncTaskValue = 0x50,
    TaskProgressText = 0x51,
    NotifyBig = 0x55,
    NpcPlayerSync = 0x58,
    StallAdvSync = 0x59,
    StallRestoreSync = 0x5b,
    SystemMessageText = 0x5d,
    NpcNicknameSync = 0x5e,
    SyncFrame = 0x60,
    // 0x61/0x63/0x68: sizes verified (docs/evidence/gameserver-s2c-demux-and-handshake.md line 60); legacy names never were (U-22-35-1).
    Unverified0x61 = 0x61,
    NewTongHandler = 0x62,
    Unverified0x63 = 0x63,
    SystemMessageFormat2 = 0x64,
    NpcTongSync = 0x65,
    SystemMessageParam = 0x66,
    DynChannelSync = 0x67,
    Unverified0x68 = 0x68,
    LifeSkillRecipeAdd = 0x69,
    LifeSkillRecipeRemove = 0x6a,
    CommonInputPrompt = 0x6c,
    NpcMinSync = 0x6d,
    SkillModifierSync = 0x6e,
    // TASK-11-04-02: corrected from unverified PlayerExp/Life/Mana names; sizes from
    // z_unpacked.exe S2C table (0x008F774C/50/54/58/5C) and handlers below. No gameplay names.
    /// NPC/Player attribute table setter (`0x004eab70`, Fixed 13 B).
    /// See `docs/evidence/s2c-opcode-and-opaque-tail-parity.md` §1 Claim 2.
    AttributeSetSync = 0x70,
    IbShopPageSync = 0x71,
    Unverified0x72 = 0x72,
    Unverified0x73 = 0x73,
    IbShopSortListSync = 0x74,
    MissileRemove = 0x75,
    MissileStateSync = 0x76,
    TongBaseRefresh = 0x78,
    DoScript = 0x7a,
    CountDownDialog = 0x7c,
    NpcMedSync = 0x7e,
    MasterPrenticeSync = 0x7f,
    ServerGateMessageSync = 0x80,
    CombatStatusWithParam = 0x81,
    CombatStatusWithTail = 0x82,
    PlayerRebornSync = 0x87,
    CustomCampPairSync = 0x88,
    NpcCustomCampSync = 0x89,
    AntiAddictionSync = 0x8d,
    PlayerSaveBlobSync = 0x92,
    TaskProgressPacked = 0x98,
    SubsystemDataSync = 0x9b,
    UiNoticeSync = 0x9d,
    PlayerCharmSync = 0xa4,
    // `0x30`..=`0xac` remaining active handlers (`z_unpacked.exe` §2 VAs); neutral names until domain typing.
    ActiveS2c0x30 = 0x30,
    /// `0x3c` (23 B): NULL-slot special-case handler (`z_unpacked.exe 0x00622c10`).
    SpecialCase0x3c = 0x3c,
    /// `0x3f` (-1): genuinely unused NULL slot (`KProtocolProcess` NULL).
    UnusedNullSlot0x3f = 0x3f,
    ActiveS2c0x49 = 0x49,
    ActiveS2c0x4e = 0x4e,
    /// `0x52` (6 B): interactive request (`z_unpacked.exe 0x004ec240`; typed in `TASK-17-14-01`).
    InteractiveRequest = 0x52,
    /// `0x53` (11 B): interactive response (`z_unpacked.exe 0x004ec2a0`; typed in `TASK-17-14-01`).
    InteractiveResponse = 0x53,
    /// `0x54` (9 B): interactive clean (`z_unpacked.exe 0x004ec540`; typed in `TASK-17-14-01`).
    InteractiveCleanSync = 0x54,
    ActiveS2c0x56 = 0x56,
    ActiveS2c0x57 = 0x57,
    /// `0x5a` (-1): genuinely unused NULL slot (`KProtocolProcess` NULL).
    UnusedNullSlot0x5a = 0x5a,
    ActiveS2c0x5c = 0x5c,
    ActiveS2c0x5f = 0x5f,
    /// `0x6b` (11 B): binary no-op (`z_unpacked.exe 0x004ed140`, `ret 8`).
    BinaryNoOp0x6b = 0x6b,
    /// `0x6f` (-1): genuinely unused NULL slot (`KProtocolProcess` NULL).
    UnusedNullSlot0x6f = 0x6f,
    ActiveS2c0x77 = 0x77,
    ActiveS2c0x79 = 0x79,
    /// `0x7b` (1 B): timer-state sync (`z_unpacked.exe 0x004e3fd0`: `[player+0x662c]=0x1518`, `[+0x6650]=2`).
    TimerStateSync0x7b = 0x7b,
    /// `0x7d` (9 B): interactive NPC flag sync (`z_unpacked.exe 0x004ec470`; typed in `TASK-17-14-01`).
    InteractiveFlagSync = 0x7d,
    ActiveS2c0x83 = 0x83,
    ActiveS2c0x84 = 0x84,
    ActiveS2c0x85 = 0x85,
    ActiveS2c0x86 = 0x86,
    /// `0x8a` (10 B): NULL-slot special-case handler (`z_unpacked.exe 0x00639ca0`).
    SpecialCase0x8a = 0x8a,
    ActiveS2c0x8b = 0x8b,
    ActiveS2c0x8c = 0x8c,
    ActiveS2c0x8e = 0x8e,
    ActiveS2c0x8f = 0x8f,
    ActiveS2c0x90 = 0x90,
    ActiveS2c0x91 = 0x91,
    ActiveS2c0x93 = 0x93,
    ActiveS2c0x94 = 0x94,
    ActiveS2c0x95 = 0x95,
    ActiveS2c0x96 = 0x96,
    /// `0x97` (1 B): timer-state sync (`z_unpacked.exe 0x004e4030`: `[player+0x662c]=0x1518`, `[+0x6650]=2`).
    TimerStateSync0x97 = 0x97,
    ActiveS2c0x99 = 0x99,
    ActiveS2c0x9a = 0x9a,
    ActiveS2c0x9c = 0x9c,
    ActiveS2c0x9e = 0x9e,
    ActiveS2c0x9f = 0x9f,
    ActiveS2c0xa0 = 0xa0,
    ActiveS2c0xa1 = 0xa1,
    ActiveS2c0xa2 = 0xa2,
    ActiveS2c0xa3 = 0xa3,
    ActiveS2c0xa5 = 0xa5,
    /// `0xa6` (-1): Mail subsystem S2C (`z_unpacked.exe 0x004ed9d0`, subs `1,2,3,5,8,10`).
    MailOperation = 0xa6,
    ActiveS2c0xa7 = 0xa7,
    ActiveS2c0xa8 = 0xa8,
    ActiveS2c0xa9 = 0xa9,
    ActiveS2c0xaa = 0xaa,
    ActiveS2c0xab = 0xab,
    ActiveS2c0xac = 0xac,
}

impl S2cOpcode {
    /// Lấy đặc tả độ dài gói tin S2C
    pub const fn length_spec(self) -> PacketLengthSpec {
        match self {
            // Verified `0x20` (`S2C_SyncTime`) = 9B RTT tick echo; `0x21` (`S2C_SyncEnd`) = 1B.
            Self::SyncTime => PacketLengthSpec::Fixed(9),
            Self::SyncEnd => PacketLengthSpec::Fixed(1),
            Self::SyncWorld => PacketLengthSpec::Fixed(14),
            Self::PlayerNormalSync => PacketLengthSpec::Fixed(273),
            Self::NpcNormalSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 300,
                max_size: 2048,
            },
            Self::NpcPosMinSync => PacketLengthSpec::Fixed(17),
            Self::NpcCommandSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 23,
                max_size: 31,
            },
            Self::NpcSecondarySync => PacketLengthSpec::Fixed(23),
            Self::PlayerShowChat => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 14,
                max_size: 2048,
            },
            // 0x29 framed as 9B in both z_unpacked.exe (VA 0x008F7630) and SO2GameSvrD (VA 0x006403fe).
            Self::NpcRemoveSync => PacketLengthSpec::Fixed(9),
            Self::NpcDeathSync => PacketLengthSpec::Fixed(9),
            Self::MissileSync => PacketLengthSpec::Fixed(21),
            Self::ObjAddSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 33,
                max_size: 2048,
            },
            Self::ObjSyncState => PacketLengthSpec::Fixed(6),
            Self::ObjSyncData => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 33,
                max_size: 2048,
            },
            Self::ObjRemove => PacketLengthSpec::Fixed(6),
            Self::ItemSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 97,
                max_size: 512,
            },
            Self::PlayerAttrSyncShort => PacketLengthSpec::Fixed(6),
            Self::PlayerAttrSyncLong => PacketLengthSpec::Fixed(10),
            // Verified z_unpacked.exe g_nProtocolSize[0x34] = -1 (VA 0x008f765c), handler 0x004eab50 -> 0x005087b0.
            Self::NpcTagValueSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
            Self::CombatFeedbackHit => PacketLengthSpec::Fixed(10),
            Self::CombatFeedbackPopup => PacketLengthSpec::Fixed(10),
            Self::CombatFeedbackExp => PacketLengthSpec::Fixed(10),
            Self::QuickBarSync => PacketLengthSpec::Fixed(9),
            Self::TeamSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 1024,
            },
            // Verified z_unpacked.exe g_nProtocolSize[0x3a] = -1 (VA 0x008f7674), slot +0xe8, handler 0x004eb0d0.
            Self::PlayerPkSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 1024,
            },
            Self::ItemCountSync => PacketLengthSpec::Fixed(7),
            // g_nProtocolSize[0x3d] = -1 (0x008f7680); handler 0x005e57f0.
            Self::ChatChannel => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
            // g_nProtocolSize[0x3e] = -1 (0x008f7684); handler 0x005e5fd0.
            Self::FriendRelationSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            Self::NpcSyncWithoutPos => PacketLengthSpec::Fixed(25),
            Self::PlayerFactionSync => PacketLengthSpec::Fixed(2),
            Self::SystemMessageId => PacketLengthSpec::Fixed(3),
            Self::IdentifyItemSync => PacketLengthSpec::Fixed(21),
            Self::ItemDurabilitySync => PacketLengthSpec::Fixed(9),
            Self::TradeStartSync => PacketLengthSpec::Fixed(6),
            Self::TradeApplySync => PacketLengthSpec::Fixed(5),
            Self::TradeStateSync => PacketLengthSpec::Fixed(2),
            // g_nProtocolSize[0x48] = 5 (0x008f76ac); KPlayerTrade 0x004e2630 -> KUiTrade, not Guild.
            Self::TradeMoneySync => PacketLengthSpec::Fixed(5),
            Self::ExchangeMoneySync => PacketLengthSpec::Fixed(7),
            Self::BoxOperationSync => PacketLengthSpec::Fixed(10),
            Self::NpcBattleStateSync => PacketLengthSpec::Fixed(6),
            Self::CombatStatusShort => PacketLengthSpec::Fixed(7),
            Self::LifeSkillSync => PacketLengthSpec::Fixed(15),
            // g_nProtocolSize[0x50] = 9 (VA 0x008f76cc); handler 0x004ebe00.
            Self::SyncTaskValue => PacketLengthSpec::Fixed(9),
            // Variable (g_nProtocolSize = -1); msg_id 0x21 progress handlers 0x004eb470 / 0x004eb560.
            Self::TaskProgressText => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 7,
                max_size: 4096,
            },
            Self::TaskProgressPacked => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 11,
                max_size: 4096,
            },
            // Verified in z_unpacked.exe g_nProtocolSize[0x55] = 25 (VA 0x008F76E0); handler 0x4ec6b0.
            // TODO(FEAT-11-04A): Audit 0x55 S2C semantics and rename from NotifyBig.
            Self::NotifyBig => PacketLengthSpec::Fixed(25),
            Self::NpcPlayerSync => PacketLengthSpec::Fixed(77),
            Self::StallAdvSync => PacketLengthSpec::Fixed(37),
            Self::StallRestoreSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 41,
                max_size: 321,
            },
            Self::SystemMessageText => PacketLengthSpec::Fixed(135),
            Self::NpcNicknameSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 10,
                max_size: 41,
            },
            Self::SyncFrame => PacketLengthSpec::Fixed(5),
            Self::Unverified0x61 => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 5,
                max_size: 65536,
            },
            // g_nProtocolSize[0x62] = -1 (0x008f7714); KTongHandler 0x00481be0; max_size >= 8192 for S2C 0x62 sub 0x34 (5,210 B).
            Self::NewTongHandler => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 8192,
            },
            Self::Unverified0x63 => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 5,
                max_size: 65536,
            },
            // 0x64: [opcode, u32 wLength, u16 msg_id, NUL s1, NUL s2] (docs/evidence/f5-route-sync-and-chat-sysmsg.md §3).
            Self::SystemMessageFormat2 => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
            // Verified z_unpacked.exe g_nProtocolSize[0x65] = 0x4e (78B, VA 0x008f7720), handler 0x004eb930.
            Self::NpcTongSync => PacketLengthSpec::Fixed(78),
            Self::SystemMessageParam => PacketLengthSpec::Fixed(135),
            // g_nProtocolSize[0x67] = -1 (0x008f7728); handler 0x005e67a0.
            Self::DynChannelSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
            Self::Unverified0x68 => PacketLengthSpec::Fixed(2),
            Self::LifeSkillRecipeAdd => PacketLengthSpec::Fixed(5),
            Self::LifeSkillRecipeRemove => PacketLengthSpec::Fixed(5),
            // z_unpacked.exe 0x008f773c / 0x004ed070
            Self::CommonInputPrompt => PacketLengthSpec::Fixed(78),
            Self::NpcMinSync => PacketLengthSpec::Fixed(9),
            Self::SkillModifierSync => PacketLengthSpec::Fixed(14),
            // Verified 0x70 fixed 13 B (size VA 0x008F774C; handler 0x004eab70 reads +0x01/+0x05/+0x09).
            Self::AttributeSetSync => PacketLengthSpec::Fixed(13),
            // TASK-11-04-02: 0x71 variable (size VA 0x008F7750 = -1; S2C framer u32 at +0x01 +1 at
            // 0x0040eb35..0x0040eb3b; handler 0x004e3e40 reads +0x07/+0x08, payload from +0x09).
            Self::IbShopPageSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
            // TASK-11-04-02: 0x72 fixed 9 (size VA 0x008F7754; handler 0x004e3ec0 reads +0x01/+0x02/+0x06/+0x08).
            Self::Unverified0x72 => PacketLengthSpec::Fixed(9),
            // TASK-11-04-02: 0x73 fixed 9 (size VA 0x008F7758; handler 0x004e41f0 reads +0x00/+0x04/+0x08).
            Self::Unverified0x73 => PacketLengthSpec::Fixed(9),
            // TASK-11-04-02: 0x74 variable (size VA 0x008F775C = -1; same framer rule; handler
            // 0x004e3e80 reads +0x05, payload from +0x06).
            Self::IbShopSortListSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 4096,
            },
            Self::MissileRemove => PacketLengthSpec::Fixed(5),
            // z_unpacked.exe g_nProtocolSize[0x76] = 4; handler 0x004e5dd0 -> 0x004ef310.
            Self::MissileStateSync => PacketLengthSpec::Fixed(4),
            // z_unpacked.exe 0x008f7770 / 0x004e2940
            Self::TongBaseRefresh => PacketLengthSpec::Fixed(1),
            // z_unpacked.exe 0x008f7774 / 0x004e3fa0 (S2C_DoScript)
            Self::DoScript => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 4096,
            },
            // z_unpacked.exe 0x008f777c / 0x004e4090 -> 0x004bef70 (KUiCountDown)
            Self::CountDownDialog => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 12,
                max_size: 4096,
            },
            Self::NpcMedSync => PacketLengthSpec::Fixed(21),
            // g_nProtocolSize[0x7f] = -1 (0x008f7788); handler 0x005e65d0.
            Self::MasterPrenticeSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 65536,
            },
            // z_unpacked.exe 0x008f778c / 0x004e40c0 (sub 0 >=27B, sub 1..=3 >=7B, unknown >=6B)
            Self::ServerGateMessageSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 4096,
            },
            Self::CombatStatusWithParam => PacketLengthSpec::Fixed(11),
            Self::CombatStatusWithTail => PacketLengthSpec::Fixed(41),
            Self::PlayerRebornSync => PacketLengthSpec::Fixed(65),
            Self::CustomCampPairSync => PacketLengthSpec::Fixed(13),
            Self::NpcCustomCampSync => PacketLengthSpec::Fixed(9),
            // z_unpacked.exe 0x008f77c0 / 0x004ed6d0
            Self::AntiAddictionSync => PacketLengthSpec::Fixed(13),
            // z_unpacked.exe 0x008f77d4 / 0x004ed8e0
            Self::PlayerSaveBlobSync => PacketLengthSpec::Fixed(1028),
            // z_unpacked.exe 0x008f77f8 / 0x004ee030
            Self::SubsystemDataSync => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 7,
                max_size: 8192,
            },
            // z_unpacked.exe 0x008f7800 / 0x004ee0c0
            Self::UiNoticeSync => PacketLengthSpec::Fixed(41),
            Self::PlayerCharmSync => PacketLengthSpec::Fixed(29),
            Self::ActiveS2c0x30
            | Self::ActiveS2c0x5f
            | Self::ActiveS2c0x85
            | Self::ActiveS2c0x86 => PacketLengthSpec::Fixed(7),
            Self::SpecialCase0x3c => PacketLengthSpec::Fixed(23),
            Self::ActiveS2c0x49 => PacketLengthSpec::Fixed(3591),
            Self::ActiveS2c0x4e | Self::InteractiveRequest | Self::ActiveS2c0x90 => {
                PacketLengthSpec::Fixed(6)
            }
            Self::InteractiveResponse | Self::BinaryNoOp0x6b | Self::ActiveS2c0x8e => {
                PacketLengthSpec::Fixed(11)
            }
            Self::InteractiveCleanSync | Self::InteractiveFlagSync | Self::ActiveS2c0xab => {
                PacketLengthSpec::Fixed(9)
            }
            Self::ActiveS2c0x56 | Self::TimerStateSync0x7b | Self::TimerStateSync0x97 => {
                PacketLengthSpec::Fixed(1)
            }
            Self::ActiveS2c0x57 => PacketLengthSpec::Fixed(21),
            Self::ActiveS2c0x5c | Self::ActiveS2c0x8b | Self::ActiveS2c0x9f => {
                PacketLengthSpec::Fixed(45)
            }
            Self::ActiveS2c0x79 => PacketLengthSpec::Fixed(96),
            Self::SpecialCase0x8a => PacketLengthSpec::Fixed(10),
            Self::ActiveS2c0x8f => PacketLengthSpec::Fixed(262),
            Self::ActiveS2c0x91
            | Self::ActiveS2c0xa8
            | Self::ActiveS2c0xa9
            | Self::ActiveS2c0xaa => PacketLengthSpec::Fixed(5),
            Self::ActiveS2c0x93 => PacketLengthSpec::Fixed(61),
            Self::ActiveS2c0x94 | Self::ActiveS2c0x9e => PacketLengthSpec::Fixed(721),
            Self::ActiveS2c0x95 => PacketLengthSpec::Fixed(134),
            Self::ActiveS2c0x96 => PacketLengthSpec::Fixed(58),
            Self::ActiveS2c0xa0 | Self::ActiveS2c0xa1 => PacketLengthSpec::Fixed(449),
            Self::ActiveS2c0xa2 => PacketLengthSpec::Fixed(41),
            Self::ActiveS2c0xac => PacketLengthSpec::Fixed(101),
            Self::MailOperation => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 6,
                max_size: 4096,
            },
            Self::UnusedNullSlot0x3f
            | Self::UnusedNullSlot0x5a
            | Self::UnusedNullSlot0x6f
            | Self::ActiveS2c0x77
            | Self::ActiveS2c0x83
            | Self::ActiveS2c0x84
            | Self::ActiveS2c0x8c
            | Self::ActiveS2c0x99
            | Self::ActiveS2c0x9a
            | Self::ActiveS2c0x9c
            | Self::ActiveS2c0xa3
            | Self::ActiveS2c0xa5
            | Self::ActiveS2c0xa7 => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 5,
                max_size: 65536,
            },
        }
    }

    /// Tên đại diện của Opcode S2C
    pub const fn name(self) -> &'static str {
        match self {
            Self::SyncTime => "S2C_SyncTime",
            Self::SyncEnd => "S2C_SyncEnd",
            Self::SyncWorld => "S2C_SyncWorld",
            Self::PlayerNormalSync => "S2C_PlayerNormalSync",
            Self::NpcNormalSync => "S2C_NpcNormalSync",
            Self::NpcPosMinSync => "S2C_NpcPosMinSync",
            Self::NpcCommandSync => "S2C_NpcCommandSync",
            Self::NpcSecondarySync => "S2C_NpcSecondarySync",
            Self::PlayerShowChat => "S2C_PlayerShowChat",
            Self::NpcRemoveSync => "S2C_NpcRemoveSync",
            Self::NpcDeathSync => "S2C_NpcDeathSync",
            Self::MissileSync => "S2C_MissileSync",
            Self::ObjAddSync => "S2C_ObjAddSync",
            Self::ObjSyncState => "S2C_ObjSyncState",
            Self::ObjSyncData => "S2C_ObjSyncData",
            Self::ObjRemove => "S2C_ObjRemove",
            Self::ItemSync => "S2C_ItemSync",
            Self::PlayerAttrSyncShort => "S2C_PlayerAttrSyncShort",
            Self::PlayerAttrSyncLong => "S2C_PlayerAttrSyncLong",
            Self::NpcTagValueSync => "S2C_NpcTagValueSync",
            Self::CombatFeedbackHit => "S2C_CombatFeedbackHit",
            Self::CombatFeedbackPopup => "S2C_CombatFeedbackPopup",
            Self::CombatFeedbackExp => "S2C_CombatFeedbackExp",
            Self::QuickBarSync => "S2C_QuickBarSync",
            Self::TeamSync => "S2C_TeamSync",
            Self::PlayerPkSync => "S2C_PlayerPkSync",
            Self::ItemCountSync => "S2C_ItemCountSync",
            Self::ChatChannel => "S2C_ChatChannel",
            Self::FriendRelationSync => "S2C_FriendRelationSync",
            Self::NpcSyncWithoutPos => "S2C_NpcSyncWithoutPos",
            Self::PlayerFactionSync => "S2C_PlayerFactionSync",
            Self::SystemMessageId => "S2C_SystemMessageId",
            Self::IdentifyItemSync => "S2C_IdentifyItemSync",
            Self::ItemDurabilitySync => "S2C_ItemDurabilitySync",
            Self::TradeStartSync => "S2C_TradeStartSync",
            Self::TradeApplySync => "S2C_TradeApplySync",
            Self::TradeStateSync => "S2C_TradeStateSync",
            Self::TradeMoneySync => "S2C_TradeMoneySync",
            Self::ExchangeMoneySync => "S2C_ExchangeMoneySync",
            Self::BoxOperationSync => "S2C_BoxOperationSync",
            Self::NpcBattleStateSync => "S2C_NpcBattleStateSync",
            Self::CombatStatusShort => "S2C_CombatStatusShort",
            Self::LifeSkillSync => "S2C_LifeSkillSync",
            Self::SyncTaskValue => "S2C_SyncTaskValue",
            Self::TaskProgressText => "S2C_TaskProgressText",
            Self::NotifyBig => "S2C_NotifyBig",
            Self::NpcPlayerSync => "S2C_NpcPlayerSync",
            Self::StallAdvSync => "S2C_StallAdvSync",
            Self::StallRestoreSync => "S2C_StallRestoreSync",
            Self::SystemMessageText => "S2C_SystemMessageText",
            Self::NpcNicknameSync => "S2C_NpcNicknameSync",
            Self::SyncFrame => "S2C_SyncFrame",
            Self::Unverified0x61 => "S2C_Unverified0x61",
            Self::NewTongHandler => "S2C_NewTongHandler",
            Self::Unverified0x63 => "S2C_Unverified0x63",
            Self::SystemMessageFormat2 => "S2C_SystemMessageFormat2",
            Self::NpcTongSync => "S2C_NpcTongSync",
            Self::SystemMessageParam => "S2C_SystemMessageParam",
            Self::DynChannelSync => "S2C_DynChannelSync",
            Self::Unverified0x68 => "S2C_Unverified0x68",
            Self::LifeSkillRecipeAdd => "S2C_LifeSkillRecipeAdd",
            Self::LifeSkillRecipeRemove => "S2C_LifeSkillRecipeRemove",
            Self::CommonInputPrompt => "S2C_CommonInputPrompt",
            Self::NpcMinSync => "S2C_NpcMinSync",
            Self::SkillModifierSync => "S2C_SkillModifierSync",
            Self::AttributeSetSync => "S2C_AttributeSetSync",
            Self::IbShopPageSync => "S2C_IbShopPageSync",
            Self::Unverified0x72 => "S2C_Unverified0x72",
            Self::Unverified0x73 => "S2C_Unverified0x73",
            Self::IbShopSortListSync => "S2C_IbShopSortListSync",
            Self::MissileRemove => "S2C_MissileRemove",
            Self::MissileStateSync => "S2C_MissileStateSync",
            Self::TongBaseRefresh => "S2C_TongBaseRefresh",
            Self::DoScript => "S2C_DoScript",
            Self::CountDownDialog => "S2C_CountDownDialog",
            Self::NpcMedSync => "S2C_NpcMedSync",
            Self::MasterPrenticeSync => "S2C_MasterPrenticeSync",
            Self::ServerGateMessageSync => "S2C_ServerGateMessageSync",
            Self::CombatStatusWithParam => "S2C_CombatStatusWithParam",
            Self::CombatStatusWithTail => "S2C_CombatStatusWithTail",
            Self::PlayerRebornSync => "S2C_PlayerRebornSync",
            Self::CustomCampPairSync => "S2C_CustomCampPairSync",
            Self::NpcCustomCampSync => "S2C_NpcCustomCampSync",
            Self::AntiAddictionSync => "S2C_AntiAddictionSync",
            Self::PlayerSaveBlobSync => "S2C_PlayerSaveBlobSync",
            Self::TaskProgressPacked => "S2C_TaskProgressPacked",
            Self::SubsystemDataSync => "S2C_SubsystemDataSync",
            Self::UiNoticeSync => "S2C_UiNoticeSync",
            Self::PlayerCharmSync => "S2C_PlayerCharmSync",
            Self::ActiveS2c0x30 => "S2C_ActiveS2c0x30",
            Self::SpecialCase0x3c => "S2C_SpecialCase0x3c",
            Self::UnusedNullSlot0x3f => "S2C_UnusedNullSlot0x3f",
            Self::ActiveS2c0x49 => "S2C_ActiveS2c0x49",
            Self::ActiveS2c0x4e => "S2C_ActiveS2c0x4e",
            Self::InteractiveRequest => "S2C_InteractiveRequest",
            Self::InteractiveResponse => "S2C_InteractiveResponse",
            Self::InteractiveCleanSync => "S2C_InteractiveCleanSync",
            Self::ActiveS2c0x56 => "S2C_ActiveS2c0x56",
            Self::ActiveS2c0x57 => "S2C_ActiveS2c0x57",
            Self::UnusedNullSlot0x5a => "S2C_UnusedNullSlot0x5a",
            Self::ActiveS2c0x5c => "S2C_ActiveS2c0x5c",
            Self::ActiveS2c0x5f => "S2C_ActiveS2c0x5f",
            Self::BinaryNoOp0x6b => "S2C_BinaryNoOp0x6b",
            Self::UnusedNullSlot0x6f => "S2C_UnusedNullSlot0x6f",
            Self::ActiveS2c0x77 => "S2C_ActiveS2c0x77",
            Self::ActiveS2c0x79 => "S2C_ActiveS2c0x79",
            Self::TimerStateSync0x7b => "S2C_TimerStateSync0x7b",
            Self::InteractiveFlagSync => "S2C_InteractiveFlagSync",
            Self::ActiveS2c0x83 => "S2C_ActiveS2c0x83",
            Self::ActiveS2c0x84 => "S2C_ActiveS2c0x84",
            Self::ActiveS2c0x85 => "S2C_ActiveS2c0x85",
            Self::ActiveS2c0x86 => "S2C_ActiveS2c0x86",
            Self::SpecialCase0x8a => "S2C_SpecialCase0x8a",
            Self::ActiveS2c0x8b => "S2C_ActiveS2c0x8b",
            Self::ActiveS2c0x8c => "S2C_ActiveS2c0x8c",
            Self::ActiveS2c0x8e => "S2C_ActiveS2c0x8e",
            Self::ActiveS2c0x8f => "S2C_ActiveS2c0x8f",
            Self::ActiveS2c0x90 => "S2C_ActiveS2c0x90",
            Self::ActiveS2c0x91 => "S2C_ActiveS2c0x91",
            Self::ActiveS2c0x93 => "S2C_ActiveS2c0x93",
            Self::ActiveS2c0x94 => "S2C_ActiveS2c0x94",
            Self::ActiveS2c0x95 => "S2C_ActiveS2c0x95",
            Self::ActiveS2c0x96 => "S2C_ActiveS2c0x96",
            Self::TimerStateSync0x97 => "S2C_TimerStateSync0x97",
            Self::ActiveS2c0x99 => "S2C_ActiveS2c0x99",
            Self::ActiveS2c0x9a => "S2C_ActiveS2c0x9a",
            Self::ActiveS2c0x9c => "S2C_ActiveS2c0x9c",
            Self::ActiveS2c0x9e => "S2C_ActiveS2c0x9e",
            Self::ActiveS2c0x9f => "S2C_ActiveS2c0x9f",
            Self::ActiveS2c0xa0 => "S2C_ActiveS2c0xa0",
            Self::ActiveS2c0xa1 => "S2C_ActiveS2c0xa1",
            Self::ActiveS2c0xa2 => "S2C_ActiveS2c0xa2",
            Self::ActiveS2c0xa3 => "S2C_ActiveS2c0xa3",
            Self::ActiveS2c0xa5 => "S2C_ActiveS2c0xa5",
            Self::MailOperation => "S2C_MailOperation",
            Self::ActiveS2c0xa7 => "S2C_ActiveS2c0xa7",
            Self::ActiveS2c0xa8 => "S2C_ActiveS2c0xa8",
            Self::ActiveS2c0xa9 => "S2C_ActiveS2c0xa9",
            Self::ActiveS2c0xaa => "S2C_ActiveS2c0xaa",
            Self::ActiveS2c0xab => "S2C_ActiveS2c0xab",
            Self::ActiveS2c0xac => "S2C_ActiveS2c0xac",
        }
    }
}

impl TryFrom<u8> for S2cOpcode {
    type Error = ProtocolError;

    fn try_from(val: u8) -> Result<Self, Self::Error> {
        match val {
            0x20 => Ok(Self::SyncTime),
            0x21 => Ok(Self::SyncEnd),
            0x22 => Ok(Self::SyncWorld),
            0x23 => Ok(Self::PlayerNormalSync),
            0x24 => Ok(Self::NpcNormalSync),
            0x25 => Ok(Self::NpcPosMinSync),
            0x26 => Ok(Self::NpcCommandSync),
            0x27 => Ok(Self::NpcSecondarySync),
            0x28 => Ok(Self::PlayerShowChat),
            0x29 => Ok(Self::NpcRemoveSync),
            0x2a => Ok(Self::NpcDeathSync),
            0x2b => Ok(Self::MissileSync),
            0x2c => Ok(Self::ObjAddSync),
            0x2d => Ok(Self::ObjSyncState),
            0x2e => Ok(Self::ObjSyncData),
            0x2f => Ok(Self::ObjRemove),
            0x30 => Ok(Self::ActiveS2c0x30),
            0x31 => Ok(Self::ItemSync),
            0x32 => Ok(Self::PlayerAttrSyncShort),
            0x33 => Ok(Self::PlayerAttrSyncLong),
            0x34 => Ok(Self::NpcTagValueSync),
            0x35 => Ok(Self::CombatFeedbackHit),
            0x36 => Ok(Self::CombatFeedbackPopup),
            0x37 => Ok(Self::CombatFeedbackExp),
            0x38 => Ok(Self::QuickBarSync),
            0x39 => Ok(Self::TeamSync),
            0x3a => Ok(Self::PlayerPkSync),
            0x3b => Ok(Self::ItemCountSync),
            0x3c => Ok(Self::SpecialCase0x3c),
            0x3d => Ok(Self::ChatChannel),
            0x3e => Ok(Self::FriendRelationSync),
            0x3f => Ok(Self::UnusedNullSlot0x3f),
            0x40 => Ok(Self::NpcSyncWithoutPos),
            0x41 => Ok(Self::PlayerFactionSync),
            0x42 => Ok(Self::SystemMessageId),
            0x43 => Ok(Self::IdentifyItemSync),
            0x44 => Ok(Self::ItemDurabilitySync),
            0x45 => Ok(Self::TradeStartSync),
            0x46 => Ok(Self::TradeApplySync),
            0x47 => Ok(Self::TradeStateSync),
            0x48 => Ok(Self::TradeMoneySync),
            0x49 => Ok(Self::ActiveS2c0x49),
            0x4a => Ok(Self::ExchangeMoneySync),
            0x4b => Ok(Self::BoxOperationSync),
            0x4c => Ok(Self::NpcBattleStateSync),
            0x4d => Ok(Self::CombatStatusShort),
            0x4e => Ok(Self::ActiveS2c0x4e),
            0x4f => Ok(Self::LifeSkillSync),
            0x50 => Ok(Self::SyncTaskValue),
            0x51 => Ok(Self::TaskProgressText),
            0x52 => Ok(Self::InteractiveRequest),
            0x53 => Ok(Self::InteractiveResponse),
            0x54 => Ok(Self::InteractiveCleanSync),
            0x55 => Ok(Self::NotifyBig),
            0x56 => Ok(Self::ActiveS2c0x56),
            0x57 => Ok(Self::ActiveS2c0x57),
            0x58 => Ok(Self::NpcPlayerSync),
            0x59 => Ok(Self::StallAdvSync),
            0x5a => Ok(Self::UnusedNullSlot0x5a),
            0x5b => Ok(Self::StallRestoreSync),
            0x5c => Ok(Self::ActiveS2c0x5c),
            0x5d => Ok(Self::SystemMessageText),
            0x5e => Ok(Self::NpcNicknameSync),
            0x5f => Ok(Self::ActiveS2c0x5f),
            0x60 => Ok(Self::SyncFrame),
            0x61 => Ok(Self::Unverified0x61),
            0x62 => Ok(Self::NewTongHandler),
            0x63 => Ok(Self::Unverified0x63),
            0x64 => Ok(Self::SystemMessageFormat2),
            0x65 => Ok(Self::NpcTongSync),
            0x66 => Ok(Self::SystemMessageParam),
            0x67 => Ok(Self::DynChannelSync),
            0x68 => Ok(Self::Unverified0x68),
            0x69 => Ok(Self::LifeSkillRecipeAdd),
            0x6a => Ok(Self::LifeSkillRecipeRemove),
            0x6b => Ok(Self::BinaryNoOp0x6b),
            0x6c => Ok(Self::CommonInputPrompt),
            0x6d => Ok(Self::NpcMinSync),
            0x6e => Ok(Self::SkillModifierSync),
            0x6f => Ok(Self::UnusedNullSlot0x6f),
            0x70 => Ok(Self::AttributeSetSync),
            0x71 => Ok(Self::IbShopPageSync),
            0x72 => Ok(Self::Unverified0x72),
            0x73 => Ok(Self::Unverified0x73),
            0x74 => Ok(Self::IbShopSortListSync),
            0x75 => Ok(Self::MissileRemove),
            0x76 => Ok(Self::MissileStateSync),
            0x77 => Ok(Self::ActiveS2c0x77),
            0x78 => Ok(Self::TongBaseRefresh),
            0x79 => Ok(Self::ActiveS2c0x79),
            0x7a => Ok(Self::DoScript),
            0x7b => Ok(Self::TimerStateSync0x7b),
            0x7c => Ok(Self::CountDownDialog),
            0x7d => Ok(Self::InteractiveFlagSync),
            0x7e => Ok(Self::NpcMedSync),
            0x7f => Ok(Self::MasterPrenticeSync),
            0x80 => Ok(Self::ServerGateMessageSync),
            0x81 => Ok(Self::CombatStatusWithParam),
            0x82 => Ok(Self::CombatStatusWithTail),
            0x83 => Ok(Self::ActiveS2c0x83),
            0x84 => Ok(Self::ActiveS2c0x84),
            0x85 => Ok(Self::ActiveS2c0x85),
            0x86 => Ok(Self::ActiveS2c0x86),
            0x87 => Ok(Self::PlayerRebornSync),
            0x88 => Ok(Self::CustomCampPairSync),
            0x89 => Ok(Self::NpcCustomCampSync),
            0x8a => Ok(Self::SpecialCase0x8a),
            0x8b => Ok(Self::ActiveS2c0x8b),
            0x8c => Ok(Self::ActiveS2c0x8c),
            0x8d => Ok(Self::AntiAddictionSync),
            0x8e => Ok(Self::ActiveS2c0x8e),
            0x8f => Ok(Self::ActiveS2c0x8f),
            0x90 => Ok(Self::ActiveS2c0x90),
            0x91 => Ok(Self::ActiveS2c0x91),
            0x92 => Ok(Self::PlayerSaveBlobSync),
            0x93 => Ok(Self::ActiveS2c0x93),
            0x94 => Ok(Self::ActiveS2c0x94),
            0x95 => Ok(Self::ActiveS2c0x95),
            0x96 => Ok(Self::ActiveS2c0x96),
            0x97 => Ok(Self::TimerStateSync0x97),
            0x98 => Ok(Self::TaskProgressPacked),
            0x99 => Ok(Self::ActiveS2c0x99),
            0x9a => Ok(Self::ActiveS2c0x9a),
            0x9b => Ok(Self::SubsystemDataSync),
            0x9c => Ok(Self::ActiveS2c0x9c),
            0x9d => Ok(Self::UiNoticeSync),
            0x9e => Ok(Self::ActiveS2c0x9e),
            0x9f => Ok(Self::ActiveS2c0x9f),
            0xa0 => Ok(Self::ActiveS2c0xa0),
            0xa1 => Ok(Self::ActiveS2c0xa1),
            0xa2 => Ok(Self::ActiveS2c0xa2),
            0xa3 => Ok(Self::ActiveS2c0xa3),
            0xa4 => Ok(Self::PlayerCharmSync),
            0xa5 => Ok(Self::ActiveS2c0xa5),
            0xa6 => Ok(Self::MailOperation),
            0xa7 => Ok(Self::ActiveS2c0xa7),
            0xa8 => Ok(Self::ActiveS2c0xa8),
            0xa9 => Ok(Self::ActiveS2c0xa9),
            0xaa => Ok(Self::ActiveS2c0xaa),
            0xab => Ok(Self::ActiveS2c0xab),
            0xac => Ok(Self::ActiveS2c0xac),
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

/// Kiểm tra tính hợp lệ và trả về kích thước kỳ vọng của gói tin C2S độc lập.
///
/// Dùng [`c2s_spec_for_opcode`] để các opcode có trong `g_nProtocolSize` nhưng chưa
/// có biến thể trong [`C2sOpcode`] vẫn được xác thực đúng.
pub fn validate_c2s_frame(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let spec = c2s_spec_for_opcode(raw[0]).ok_or(ProtocolError::UnknownC2sOpcode(raw[0]))?;
    validate_exact_packet_frame(raw[0], spec, raw)
}

/// Validates a standalone S2C packet frame and returns its expected length.
pub fn validate_s2c_frame(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let spec = s2c_spec_for_opcode(raw[0]).ok_or(ProtocolError::UnknownS2cOpcode(raw[0]))?;
    validate_exact_packet_frame(raw[0], spec, raw)
}

/// Trích xuất kích thước gói tin C2S từ luồng buffer (có thể chứa nhiều byte hơn 1 gói)
pub fn inspect_c2s_frame_len(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let spec = c2s_spec_for_opcode(raw[0]).ok_or(ProtocolError::UnknownC2sOpcode(raw[0]))?;
    inspect_packet_frame_len(raw[0], spec, raw)
}

/// Inspects the expected length of an S2C packet at the start of `raw`.
pub fn inspect_s2c_frame_len(raw: &[u8]) -> Result<usize, ProtocolError> {
    if raw.is_empty() {
        return Err(ProtocolError::EmptyPacket);
    }
    let spec = s2c_spec_for_opcode(raw[0]).ok_or(ProtocolError::UnknownS2cOpcode(raw[0]))?;
    inspect_packet_frame_len(raw[0], spec, raw)
}

fn parse_variable_frame_len(
    opcode_byte: u8,
    raw: &[u8],
    header_bytes: usize,
    min_size: usize,
    max_size: usize,
) -> Result<usize, ProtocolError> {
    if raw.len() < header_bytes {
        return Err(ProtocolError::UnexpectedEof {
            expected: header_bytes,
            actual: raw.len(),
        });
    }
    let w_len = match header_bytes {
        3 => u16::from_le_bytes([raw[1], raw[2]]) as usize,
        5 => u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]) as usize,
        _ => unreachable!(),
    };
    let total_len = w_len.checked_add(1).ok_or(ProtocolError::PacketTooLarge {
        actual: usize::MAX,
        max: max_size,
    })?;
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
            parse_variable_frame_len(opcode_byte, raw, 3, min_size, max_size)
        }
        PacketLengthSpec::VariableU32AtOffset1 { min_size, max_size } => {
            parse_variable_frame_len(opcode_byte, raw, 5, min_size, max_size)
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
            let total_len = parse_variable_frame_len(opcode_byte, raw, 3, min_size, max_size)?;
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
            let total_len = parse_variable_frame_len(opcode_byte, raw, 5, min_size, max_size)?;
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
