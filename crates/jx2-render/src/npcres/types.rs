/// Player character body type variants (`人物显示类型`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterBodyType {
    /// Standard Male (`标准男主角`).
    StandardMale,
    /// Muscular Male (`魁梧男主角`).
    MuscularMale,
    /// Sexy Female (`性感女主角`).
    SexyFemale,
    /// Petite Female (`娇小女主角`).
    PetiteFemale,
}

impl CharacterBodyType {
    /// Returns the Kingsoft table identifier name for this body type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StandardMale => "标准男主角",
            Self::MuscularMale => "魁梧男主角",
            Self::SexyFemale => "性感女主角",
            Self::PetiteFemale => "娇小女主角",
        }
    }

    /// Parses from a string name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "标准男主角" => Some(Self::StandardMale),
            "魁梧男主角" => Some(Self::MuscularMale),
            "性感女主角" => Some(Self::SexyFemale),
            "娇小女主角" => Some(Self::PetiteFemale),
            _ => None,
        }
    }
}

/// High-level logical action states for entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalAction {
    /// Combat stance (`战斗站立`).
    FightStand,
    /// Alert / guard stance (`警戒站立`).
    GuardStand,
    /// Peaceful / idle stance (`普通站立`).
    NormalStand,
    /// Walking (`行走`).
    Walk,
    /// Running (`奔跑`).
    Run,
    /// Taking damage / hurt (`被击`).
    Hurt,
    /// Blocking / parrying (`格档`).
    Block,
    /// Dodging (`闪避`).
    Dodge,
    /// Knocked back (`击退`).
    Knockback,
    /// Knocked down (`击倒`).
    Knockdown,
    /// Death (`死亡`).
    Death,
    /// Getting up (`爬起`).
    GetUp,
    /// Normal attack 1 (`攻击1`).
    Attack1,
    /// Normal attack 2 (`攻击2`).
    Attack2,
    /// Critical / special attack (`暴击`).
    CritAttack,
}

impl LogicalAction {
    /// Returns `true` for looping stances/locomotion (`0..=4`) and `false` for one-shot actions (`5..=14`).
    /// See `docs/evidence/npc-animation-loop-and-playback.md` (`KNpc::Paint` `0x004a0e6b..0x004a23a3`).
    #[must_use]
    pub const fn is_looping(self) -> bool {
        matches!(
            self,
            Self::FightStand | Self::GuardStand | Self::NormalStand | Self::Walk | Self::Run
        )
    }

    /// Returns the Chinese column name in `\settings\npcres\` action tables.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FightStand => "战斗站立",
            Self::GuardStand => "警戒站立",
            Self::NormalStand => "普通站立",
            Self::Walk => "行走",
            Self::Run => "奔跑",
            Self::Hurt => "被击",
            Self::Block => "格档",
            Self::Dodge => "闪避",
            Self::Knockback => "击退",
            Self::Knockdown => "击倒",
            Self::Death => "死亡",
            Self::GetUp => "爬起",
            Self::Attack1 => "攻击1",
            Self::Attack2 => "攻击2",
            Self::CritAttack => "暴击",
        }
    }

    /// Parses from a Chinese action string.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "战斗站立" => Some(Self::FightStand),
            "警戒站立" => Some(Self::GuardStand),
            "普通站立" => Some(Self::NormalStand),
            "行走" => Some(Self::Walk),
            "奔跑" => Some(Self::Run),
            "被击" => Some(Self::Hurt),
            "格档" => Some(Self::Block),
            "闪避" => Some(Self::Dodge),
            "击退" => Some(Self::Knockback),
            "击倒" => Some(Self::Knockdown),
            "死亡" => Some(Self::Death),
            "爬起" => Some(Self::GetUp),
            "攻击1" => Some(Self::Attack1),
            "攻击2" => Some(Self::Attack2),
            "暴击" => Some(Self::CritAttack),
            _ => None,
        }
    }
}

/// Player equipment part slot for row-indexed NpcRes lookup (`KUiSelPlayer::GetPartModelPath`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerPartKind {
    /// Head slot (`主角头部.txt`).
    Head,
    /// Body/armor slot (`主角躯体.txt`).
    Body,
    /// Leg/pants slot (`主角下身.txt`).
    Leg,
}

impl PlayerPartKind {
    pub(super) fn table_suffix(self) -> &'static str {
        match self {
            Self::Head => "主角头部.txt",
            Self::Body => "主角躯体.txt",
            Self::Leg => "主角下身.txt",
        }
    }
}

/// Reference to a 3D Mesh and its associated Material file in VFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartMeshRef {
    /// Virtual path to the `.mesh` file (e.g. `\image\player\m2_bd_mod001.mesh`).
    pub mesh_path: String,
    /// Virtual path to the `.mtl` file (e.g. `\image\player\m2_bd_mod001a.mtl`).
    pub mtl_path: String,
}

/// Resolved weapon attachment for a normal NPC (`0x005f04f1..0x005f0965`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcWeaponRef {
    pub socket_name: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_path: Option<String>,
}

/// Entry in `\settings\npcres\普通npc坐骑类型表.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcMountEntry {
    pub horse_name: String,
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_dir: String,
}

/// Resolved peer-slot mount for a normal NPC (`0x005f3430`, `0x005f2701..0x005f27ce`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcMountRef {
    pub mesh_path: String,
    pub mtl_path: String,
    pub ani_dir: String,
    pub ani_path: String,
    pub clip_name: String,
}

/// Resolved resource bundle for a standard NPC / monster.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalNpcResolvedRes {
    /// Virtual path to the primary `.mesh` file.
    pub mesh_path: String,
    /// Virtual path to the primary `.mtl` file.
    pub mtl_path: String,
    /// Virtual path to the `.ani` animation set file.
    pub ani_path: String,
    /// Animation clip name inside `.ani` for the requested action (e.g. `"站立01"`).
    pub clip_name: String,
    /// Scaling percentage / factor (e.g. 50.0).
    pub scale: f32,
    /// Entity height in world units (e.g. 130.0).
    pub height: f32,
    /// Animation playback speed percentage (typically 100).
    pub speed_percent: u32,
    /// Resolved weapon attachments for this NPC.
    pub weapons: Vec<NormalNpcWeaponRef>,
    /// Resolved peer-slot mount for this NPC, if mounted.
    pub mount: Option<NormalNpcMountRef>,
}

/// Equipment loadout query for player paperdoll resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerEquipmentQuery<'a> {
    /// Head part equipment identifier (e.g. `"标准男头部001"`).
    pub head: Option<&'a str>,
    /// Body armor equipment identifier (e.g. `"标准男躯干000"`).
    pub body: Option<&'a str>,
    /// Leg armor equipment identifier (e.g. `"标准男下身000"`).
    pub leg: Option<&'a str>,
    /// Mount / horse equipment identifier (e.g. `"汗血宝马"`, `None` or `"马00"` for unmounted).
    pub mount: Option<&'a str>,
    /// Weapon equipment identifier (e.g. `"单刀1c"` or `"空手"`).
    pub weapon: Option<&'a str>,
}

/// Per-slot `NpcRes` row ids for one player (`KNpcRes::SetBasePart/SetCoatPart/SetWeapon/SetHorse` inputs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlayerEquipmentIds {
    pub head: i16,
    pub body: i16,
    pub leg: i16,
    pub coat_head: i16,
    pub coat_body: i16,
    pub coat_leg: i16,
    pub weapon: i16,
    pub weapon_hand_mode: u8, // 0 right (S_HR), 1 left (S_HL), 2 both
    pub horse: i16,           // 0 = unmounted
    pub show_coat: bool,
}

/// Weapon meshes chosen for one weapon row and hand mode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerWeaponRes {
    pub weapon_name: Option<String>,
    pub left: Option<PartMeshRef>,
    pub right: Option<PartMeshRef>,
}

/// Resolved Paperdoll resource bundle for a player character.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPaperdollResolvedRes {
    /// Head part mesh and material.
    pub head: Option<PartMeshRef>,
    /// Body armor part mesh and material.
    pub body: Option<PartMeshRef>,
    /// Leg armor part mesh and material.
    pub leg: Option<PartMeshRef>,
    /// Mount / horse part mesh and material.
    pub mount: Option<PartMeshRef>,
    /// Left-hand weapon mesh and material.
    pub left_weapon: Option<PartMeshRef>,
    /// Right-hand weapon mesh and material.
    pub right_weapon: Option<PartMeshRef>,
    /// Virtual path to the body `.ani` animation set file.
    pub body_ani_path: String,
    /// Virtual path to the mount `.ani` animation set file (if mounted).
    pub mount_ani_path: Option<String>,
    /// Animation playback speed percentage.
    pub speed_percent: u32,
}

/// Resolved `.ani` paths and playback speed for a player action without scanning equipment parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerActionResolvedRes {
    /// Virtual path to the body `.ani` animation set file.
    pub body_ani_path: String,
    /// Virtual path to the mount `.ani` animation set file (if mounted).
    pub mount_ani_path: Option<String>,
    /// Animation playback speed percentage.
    pub speed_percent: u32,
}

/// Entry in `\settings\npcres\人物类型.txt`.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterTypeEntry {
    /// Display type identifier (e.g. `"标准男主角"`, `"木人桩"`).
    pub display_type: String,
    /// Whether this entry represents a player character (`主角`).
    pub is_player: bool,
    /// Base VFS asset directory (e.g. `\image\player` or `\image\enemy\001`).
    pub base_dir: String,
    /// Shadow circle size factor.
    pub shadow_size: u32,
    /// Model height.
    pub height: f32,
    /// Model scale factor.
    pub scale: f32,
    /// Head equipment table filename (e.g. `"标准男主角头部.txt"`).
    pub head_table: String,
    /// Body equipment table filename.
    pub body_table: String,
    /// Leg equipment table filename.
    pub leg_table: String,
    /// Mount equipment table filename.
    pub mount_table: String,
    /// Body animation subdirectory (e.g. `"\MA_STD"`).
    pub body_action_dir: String,
    /// Mount animation subdirectory (e.g. `"\RD_HORSE"`).
    pub mount_action_dir: String,
}

/// Entry in `\settings\npcres\普通npc资源.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalNpcEntry {
    /// NPC display type (e.g. `"木人桩"`).
    pub display_type: String,
    /// Mesh filename (e.g. `"001.mesh"`).
    pub mesh: String,
    /// Material filename (e.g. `"001a.Mtl"`).
    pub mtl: String,
    /// Animation set filename (e.g. `"001a.Ani"`).
    pub ani: String,
    /// Attachment slot 1 name.
    pub slot1: String,
    /// Weapon 1 name.
    pub weapon1: String,
    /// Attachment slot 2 name.
    pub slot2: String,
    /// Weapon 2 name.
    pub weapon2: String,
    /// Optional mount horse name (`坐骑` column).
    pub mount: Option<String>,
}

/// Entry in `\settings\npcres\武器图形类型表.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeaponEntry {
    /// Weapon display type name (e.g. `"单刀1c"`).
    pub weapon_name: String,
    /// Left-hand mesh path.
    pub left_mesh: Option<String>,
    /// Left-hand material path.
    pub left_mtl: Option<String>,
    /// Left-hand animation path.
    pub left_ani: Option<String>,
    /// Right-hand mesh path.
    pub right_mesh: Option<String>,
    /// Right-hand material path.
    pub right_mtl: Option<String>,
    /// Right-hand animation path.
    pub right_ani: Option<String>,
}
