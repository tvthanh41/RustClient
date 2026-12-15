use std::collections::HashMap;

use jx2_data::load_tab_bytes_from_vfs;
use jx2_protocol::{S2cObjSyncPayload, S2cObjSyncState};
use jx2_text::decode_auto;
use jx2_vfs::{hash_bytes, VirtualFileSystem};

/// VFS path to the legacy object template table (`KObjSet::Init` `0x004f2235`, `VA 0x008754c8`).
pub const OBJ_DATA_TABLE_PATH: &str = r"\settings\object.txt";

const LEGACY_OBJ_DATA_FALLBACK_PATH: &str = r"\settings\obj\objdata.txt";

fn trim_ascii_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

/// Maps the first 4 bytes of `\settings\object.txt` column 1 (`Kind`) to its numeric ID (`0x008f9468`).
fn kind_from_prefix(col1: &[u8]) -> u8 {
    let mut prefix = [0u8; 4];
    let n = col1.len().min(4);
    prefix[..n].copy_from_slice(&col1[..n]);
    match &prefix {
        b"MapO" => 0,
        b"Box\0" => 1,
        b"Item" => 2,
        b"Mone" => 3,
        b"Loop" => 4,
        b"Rand" => 5,
        b"Ligh" => 6,
        b"Door" => 7,
        b"Trap" => 8,
        b"Prop" => 9,
        [0xcf, 0x62, 0x73, 0x74] => 10,
        _ => 0,
    }
}

fn decode_obj_name(raw_name: &[u8]) -> String {
    let nul_pos = raw_name
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_name.len());
    decode_auto(&raw_name[..nul_pos]).0
}

/// Lookup table mapping `KObj` `data_id` (`hash_bytes(col0) as i32`) to legacy object kind (`0..=10`).
/// See `docs/evidence/kobj-mana-pk-runtime-sync.md` Addendum (2026-12-06).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjDataKindTable {
    kinds: HashMap<i32, u8>,
}

impl ObjDataKindTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses `\settings\object.txt` raw bytes without lossy UTF-8 conversion.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut table = Self::new();
        for line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let mut cols = line.split(|&b| b == b'\t');
            let Some(col0) = cols.next() else {
                continue;
            };
            let col0_trimmed = trim_ascii_bytes(col0);
            if col0_trimmed.is_empty() {
                continue;
            }
            let data_id = hash_bytes(col0_trimmed) as i32;
            let col1_trimmed = trim_ascii_bytes(cols.next().unwrap_or(b""));
            let kind = kind_from_prefix(col1_trimmed);
            // Match legacy `std::map::insert` (`0x005f48b0`), which keeps the first entry on duplicate keys.
            table.kinds.entry(data_id).or_insert(kind);
        }
        table
    }

    /// Loads `ObjDataKindTable` from VFS (`\settings\object.txt`, falling back to
    /// `\settings\obj\objdata.txt` for synthetic fixtures); returns an empty table if missing.
    #[must_use]
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Self {
        match load_tab_bytes_from_vfs(vfs, OBJ_DATA_TABLE_PATH)
            .or_else(|_| load_tab_bytes_from_vfs(vfs, LEGACY_OBJ_DATA_FALLBACK_PATH))
        {
            Ok(bytes) => Self::parse(&bytes),
            Err(_) => Self::default(),
        }
    }

    pub fn register(&mut self, data_id: i32, kind: u8) {
        self.kinds.insert(data_id, kind);
    }

    #[must_use]
    pub fn kind_for(&self, data_id: i32) -> u8 {
        self.kinds.get(&data_id).copied().unwrap_or(0)
    }
}

/// Legacy `KObj` name/item ARGB color palette (`0x008f9494`, indexed by `color_or_flag` in
/// `KObjSet::ClientAdd` `0x004f2c92` and consumed by `KObj::DrawName` `0x005ead67`).
pub const OBJ_NAME_COLOR_PALETTE: [u32; 8] = [
    0xfff5_f5f5,
    0xff2b_a1fe,
    0xff5f_f066,
    0xffd5_64fe,
    0xffff_c801,
    0xffff_5a00,
    0x0000_0000,
    0xffff_ffff,
];

/// Client-side ground object synced via `S2C 0x2c..=0x2f`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundObject {
    pub obj_id: u32,
    pub data_id: i32,
    pub kind: u8,
    pub mps_x: i32,
    pub mps_y: i32,
    pub dir: u8,
    pub state: u8,
    pub param0: i32,
    pub param1: i32,
    pub color_or_flag: u8,
    pub name: String,
    pub sound_flag: bool,
    pub have_name: bool,
}

impl GroundObject {
    /// Returns `true` for pickable drops (`Item = 2`, `Money = 3`, `0x00510dcd`).
    #[must_use]
    pub fn is_pickable(&self) -> bool {
        self.kind == 2 || self.kind == 3
    }

    /// Returns `true` for interactive ground objects matched by `KObjSet::SearchObjAt`
    /// (`0x004f3196..0x004f31f5`: `Box=1`, `Item=2`, `Money=3`, `Door=7`, `Prop=9`).
    /// See `docs/evidence/kobj-mana-pk-runtime-sync.md` Addendum (2026-12-07).
    #[must_use]
    pub const fn is_selectable(&self) -> bool {
        matches!(self.kind, 1 | 2 | 3 | 7 | 9)
    }

    /// Display name gated by `have_name` (`KObjSet::ClientAdd` `0x004f29a0`).
    #[must_use]
    pub fn display_name(&self) -> Option<&str> {
        (self.have_name && !self.name.is_empty()).then_some(self.name.as_str())
    }

    /// Floating label ARGB color for pickable drops (`Item = 2`, `Money = 3`, `0x005ead39`).
    #[must_use]
    pub fn name_color_argb(&self) -> Option<u32> {
        if !self.is_pickable() {
            return None;
        }
        OBJ_NAME_COLOR_PALETTE
            .get(usize::from(self.color_or_flag))
            .copied()
    }

    /// `true` when an `Item` (`kind == 2`) drop has a pending one-shot drop sound (`0x004f2be9`).
    #[must_use]
    pub const fn should_play_drop_sound(&self) -> bool {
        self.kind == 2 && self.sound_flag
    }
}

/// Authoritative table of active ground objects in the current subworld (`KObjSet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroundObjectTable {
    objects: HashMap<u32, GroundObject>,
    kinds: ObjDataKindTable,
}

impl GroundObjectTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_kind_table(&mut self, table: ObjDataKindTable) {
        self.kinds = table;
    }

    pub fn register_data_kind(&mut self, data_id: i32, kind: u8) {
        self.kinds.register(data_id, kind);
    }

    /// `S2C 0x2c` (`ObjAddSync`): inserts a new object only if `obj_id` is absent (`0x004e5e4f`).
    pub fn apply_add(&mut self, pkt: &S2cObjSyncPayload) {
        if self.objects.contains_key(&pkt.obj_id) {
            return;
        }
        let kind = self.kinds.kind_for(pkt.data_id);
        self.objects.insert(
            pkt.obj_id,
            GroundObject {
                obj_id: pkt.obj_id,
                data_id: pkt.data_id,
                kind,
                mps_x: pkt.map_x,
                mps_y: pkt.map_y,
                dir: pkt.dir,
                state: pkt.state,
                param0: pkt.param0,
                param1: pkt.param1,
                color_or_flag: pkt.color_or_flag,
                name: decode_obj_name(&pkt.raw_name),
                sound_flag: pkt.sound_flag,
                have_name: pkt.have_name,
            },
        );
    }

    /// `S2C 0x2d` (`ObjSyncState`): updates an existing object's state, or inserts a provisional
    /// `kind = 0` stub if absent (`0x004e607c`).
    pub fn apply_state(&mut self, pkt: &S2cObjSyncState) {
        if let Some(obj) = self.objects.get_mut(&pkt.obj_id) {
            obj.state = pkt.state;
            return;
        }
        self.objects.insert(
            pkt.obj_id,
            GroundObject {
                obj_id: pkt.obj_id,
                data_id: 0,
                kind: 0,
                mps_x: 0,
                mps_y: 0,
                dir: 0,
                state: pkt.state,
                param0: 0,
                param1: 0,
                color_or_flag: 0,
                name: String::new(),
                sound_flag: false,
                have_name: false,
            },
        );
    }

    /// `S2C 0x2e` (`ObjSyncData`): refreshes an existing object only (`0x004e617f`).
    pub fn apply_refresh(&mut self, pkt: &S2cObjSyncPayload) {
        let Some(obj) = self.objects.get_mut(&pkt.obj_id) else {
            return;
        };
        obj.data_id = pkt.data_id;
        obj.kind = self.kinds.kind_for(pkt.data_id);
        obj.mps_x = pkt.map_x;
        obj.mps_y = pkt.map_y;
        // `0x2e` (`ClientRefresh`) does not pass `dir`; preserve the initial `0x2c` value.
        obj.state = pkt.state;
        obj.param0 = pkt.param0;
        obj.param1 = pkt.param1;
        obj.color_or_flag = pkt.color_or_flag;
        obj.name = decode_obj_name(&pkt.raw_name);
        obj.sound_flag = pkt.sound_flag;
        obj.have_name = pkt.have_name;
    }

    /// `S2C 0x2f` (`ObjRemove`): removes an object by `obj_id`, returning `true` if it existed.
    pub fn remove(&mut self, obj_id: u32) -> bool {
        self.objects.remove(&obj_id).is_some()
    }

    pub fn clear(&mut self) {
        self.objects.clear();
    }

    /// Drains `obj_id`s of `Item` ground objects with pending drop sounds and consumes
    /// their `sound_flag` (matching `0x005eb128..0x005eb15a` play-once transition).
    pub fn take_pending_drop_sounds(&mut self) -> Vec<u32> {
        let mut out = Vec::new();
        for obj in self.objects.values_mut() {
            if obj.should_play_drop_sound() {
                obj.sound_flag = false;
                out.push(obj.obj_id);
            }
        }
        out.sort_unstable();
        out
    }

    #[must_use]
    pub fn get(&self, obj_id: u32) -> Option<&GroundObject> {
        self.objects.get(&obj_id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &GroundObject> {
        self.objects.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Finds the nearest pickable object (`kind == 2 || kind == 3`) with Manhattan distance
    /// strictly `< max_manhattan` (`0x00510dcd..0x00510e2b`).
    #[must_use]
    pub fn find_nearest_pickable(
        &self,
        origin_mps: (i32, i32),
        max_manhattan: i32,
    ) -> Option<&GroundObject> {
        let limit = i64::from(max_manhattan);
        let mut best: Option<(i64, &GroundObject)> = None;
        for obj in self.objects.values() {
            if !obj.is_pickable() {
                continue;
            }
            let dist = (i64::from(origin_mps.0) - i64::from(obj.mps_x)).abs()
                + (i64::from(origin_mps.1) - i64::from(obj.mps_y)).abs();
            if dist >= limit {
                continue;
            }
            let replace = match best {
                None => true,
                Some((best_dist, best_obj)) => {
                    dist < best_dist || (dist == best_dist && obj.obj_id < best_obj.obj_id)
                }
            };
            if replace {
                best = Some((dist, obj));
            }
        }
        best.map(|(_, obj)| obj)
    }
}
