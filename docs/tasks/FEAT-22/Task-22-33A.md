# TASK-22-33A: Resolve player paperdoll parts, weapon hand slots and mount by `NpcRes` row ids with coat polarity

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #2 in-game paperdoll shows default outfit, two giant sabers)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-32B (must be Completed)
- **Evidence:** [docs/evidence/3d-skinning-material-and-player-equip-sync.md](../../evidence/3d-skinning-material-and-player-equip-sync.md) — §4 (coat polarity, row indexing, `SetWeapon` hand modes), §5 rows 3, 4, 8

## Goal
`NpcResRegistry` resolves a player's head/body/leg/coat/weapon/horse by 0-based row ids (coat polarity, `hand_mode` socket choice, per-slot default fallback) and no longer invents `"单刀1c"` for an unspecified weapon. TASK-22-33B feeds it the wire values.

## STOP — report back, do not improvise, if:
- A snippet below does not match its anchor symbol, or `jx2-render` would need to depend on `jx2-world`; real `武器图形类型表.txt` data row `19` has no mesh on either side (evidence §4 pcap weapon id `19`).
- **U-1** Coat rows index the same slot table as the base part (`CharacterTypeEntry` has no coat table column — observed). **U-2** `hand_mode == 3` is unevidenced and resolves to no sockets: report if a capture shows it.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "weapon_rows\|resolve_weapon_by_row\|PlayerEquipmentIds" -- crates` returns 0 hits. Snippets may be compact; finish with `cargo fmt -p jx2-render`.

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs`, symbols `PlayerEquipmentIds`, `PlayerWeaponRes` (new, below `PlayerEquipmentQuery`; export both in `lib.rs`)

```rust
/// Per-slot `NpcRes` row ids for one player (`KNpcRes::SetBasePart/SetCoatPart/SetWeapon/SetHorse` inputs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlayerEquipmentIds {
    pub head: i16, pub body: i16, pub leg: i16,
    pub coat_head: i16, pub coat_body: i16, pub coat_leg: i16,
    pub weapon: i16,
    pub weapon_hand_mode: u8, // 0 right (S_HR), 1 left (S_HL), 2 both
    pub horse: i16,           // 0 = unmounted
    pub show_coat: bool,
}
/// Weapon meshes chosen for one weapon row and hand mode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerWeaponRes { pub weapon_name: Option<String>, pub left: Option<PartMeshRef>, pub right: Option<PartMeshRef> }
```

### Step 2 — `crates/jx2-render/src/npcres.rs`, symbols `NpcResRegistry::weapon_rows` (new field), `parse_weapons`
After `weapons` add `pub weapon_rows: Vec<WeaponEntry>,` (doc: row-ordered, index = 0-based data row, SetWeapon 0x005f0970). In `parse_weapons` add `self.weapon_rows.clear();` before the loop, and replace the `let Some(weapon_name) ... else { continue; };` through the `.or_insert(WeaponEntry { .. })` call with:
```rust
            let Some(weapon_name) = opt_cell(0) else {
                self.weapon_rows.push(WeaponEntry::default());
                continue;
            };
            let entry = WeaponEntry {
                weapon_name: weapon_name.clone(), left_mesh: opt_cell(1), left_mtl: opt_cell(2),
                left_ani: opt_cell(3), right_mesh: opt_cell(4), right_mtl: opt_cell(5), right_ani: opt_cell(6),
            };
            self.weapon_rows.push(entry.clone());
            self.weapons.entry(weapon_name).or_insert(entry);
```

### Step 3 — `crates/jx2-render/src/npcres.rs`, symbols `resolve_weapon_by_row`, `resolve_mount_by_row` (after `resolve_player_part_by_row`)
```rust
    /// `KNpcRes::SetWeapon` (0x005f0970): mode 0 = `S_HR` only, 1 = `S_HL` only, 2 = both; row `<= 0` is unarmed.
    pub fn resolve_weapon_by_row(&self, row_id: i16, hand_mode: u8) -> PlayerWeaponRes {
        let Some(entry) = usize::try_from(row_id).ok().filter(|r| *r > 0).and_then(|r| self.weapon_rows.get(r)) else {
            return PlayerWeaponRes::default();
        };
        let part = |m: &Option<String>, t: &Option<String>| {
            m.clone().zip(t.clone()).map(|(mesh_path, mtl_path)| PartMeshRef { mesh_path, mtl_path })
        };
        let (left, right) = match hand_mode { 0 => (false, true), 1 => (true, false), 2 => (true, true), _ => (false, false) };
        PlayerWeaponRes {
            weapon_name: (!entry.weapon_name.is_empty()).then(|| entry.weapon_name.clone()),
            left: if left { part(&entry.left_mesh, &entry.left_mtl) } else { None },
            right: if right { part(&entry.right_mesh, &entry.right_mtl) } else { None },
        }
    }
    /// `KNpcRes::SetHorse` (0x005f2f90..0x005f3130): row `<= 0` is unmounted; rows index the body type's mount table.
    pub fn resolve_mount_by_row(&self, body_type: CharacterBodyType, row_id: i16) -> Option<PartMeshRef> {
        let entry = self.character_types.get(body_type.as_str())?;
        let (mesh, mtl) = self.equipment_part_rows.get(&entry.mount_table)?.get(usize::try_from(row_id).ok().filter(|r| *r > 0)?)?;
        let base_dir = entry.base_dir.trim_end_matches(['\\', '/']);
        (!mesh.is_empty()).then(|| PartMeshRef {
            mesh_path: format!(r"{}\{}", base_dir, mesh.trim_start_matches('\\')),
            mtl_path: format!(r"{}\{}", base_dir, mtl.trim_start_matches('\\')),
        })
    }
```

### Step 4 — `crates/jx2-render/src/npcres.rs`, symbol `resolve_player_paperdoll` (extract the action block)
Move the block from `// 6. Action animation name` through the `let mount_ani_path = ...;` computation **verbatim** into a private method; the old site becomes one call:
```rust
    fn resolve_player_action_paths(&self, char_entry: &CharacterTypeEntry, weapon_name: &str, is_mounted: bool, action: LogicalAction) -> (String, Option<String>) {
        let base_dir = char_entry.base_dir.trim_end_matches(['\\', '/']);
        // <moved block, unchanged>
        (body_ani_path, mount_ani_path)
    }
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths(char_entry, weapon_name, is_mounted, action);
```

### Step 5 — `crates/jx2-render/src/npcres.rs`, symbols `SlotRow`, `select_slot_row` (free, above `impl NpcResRegistry`), `resolve_player_paperdoll_by_ids` (after `resolve_player_paperdoll`)
```rust
enum SlotRow { Row(u16), Suppressed, Unset }
/// `show_coat` with `coat > 0` replaces the base row, `coat < 0` hides the slot (KNpcRes::SetCoatPart 0x005f16ef..0x005f1732).
fn select_slot_row(base: i16, coat: i16, show_coat: bool) -> SlotRow {
    match (show_coat, coat, base) {
        (true, c, _) if c < 0 => SlotRow::Suppressed,
        (true, c, _) if c > 0 => SlotRow::Row(c as u16),
        (_, _, b) if b >= 0 => SlotRow::Row(b as u16),
        _ => SlotRow::Unset,
    }
}
    /// Resolves a player paperdoll from wire row ids; an unresolved slot falls back to the default part, a suppressed slot stays empty.
    pub fn resolve_player_paperdoll_by_ids(&self, vfs: &VirtualFileSystem, body_type: CharacterBodyType, equipment: &PlayerEquipmentIds, action: LogicalAction) -> Result<PlayerPaperdollResolvedRes, RenderError> {
        let mounted = equipment.horse > 0;
        let defaults = self.resolve_default_player_paperdoll(vfs, body_type, mounted, None, action)?;
        let char_entry = self.character_types.get(body_type.as_str())
            .ok_or_else(|| RenderError::NpcResError(format!("CharacterBodyType not found: {}", body_type.as_str())))?;
        let index = body_type as u8;
        let slot = |kind: PlayerPartKind, base: i16, coat: i16, fallback: &Option<PartMeshRef>| match select_slot_row(base, coat, equipment.show_coat) {
            SlotRow::Suppressed => None,
            SlotRow::Row(row) => self.resolve_player_part_by_row(index, kind, row).or_else(|| fallback.clone()),
            SlotRow::Unset => fallback.clone(),
        };
        let head = slot(PlayerPartKind::Head, equipment.head, equipment.coat_head, &defaults.head);
        let body = slot(PlayerPartKind::Body, equipment.body, equipment.coat_body, &defaults.body);
        let leg = slot(PlayerPartKind::Leg, equipment.leg, equipment.coat_leg, &defaults.leg);
        let mount = if mounted { self.resolve_mount_by_row(body_type, equipment.horse).or(defaults.mount) } else { None };
        let weapon = self.resolve_weapon_by_row(equipment.weapon, equipment.weapon_hand_mode);
        let weapon_name = weapon.weapon_name.as_deref().unwrap_or("空手");
        let (body_ani_path, mount_ani_path) = self.resolve_player_action_paths(char_entry, weapon_name, mount.is_some(), action);
        Ok(PlayerPaperdollResolvedRes { head, body, leg, mount, left_weapon: weapon.left, right_weapon: weapon.right, body_ani_path, mount_ani_path, speed_percent: 100 })
    }
```

### Step 6 — `resolve_default_player_paperdoll` (`npcres.rs`); `build_player_visual` (`crates/jx2-world/src/player_visual.rs`)
Replace the `weapon_resolved` `match` (the `"单刀1c"` fallback) with `let weapon_resolved = weapon.filter(|w| self.weapons.contains_key(*w));` (`None` = unarmed). Until TASK-22-33B replaces the call, change the `None` weapon argument of `registry.resolve_default_player_paperdoll(..)` in `build_player_visual` to `Some("单刀1c"), // TODO(FEAT-22-33B): superseded by resolve_player_paperdoll_by_ids`.

### Step 7 — tests, `crates/jx2-render/tests/npcres_tests.rs` (896 lines; append)
In `test_real_client_npcres_registry_load_and_lookup` change `default_player.right_weapon.is_some()` to `is_none()`. Append (synthetic via `parse_weapons`/`parse_part_table`; empty VFS `VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst)`): `weapon_rows_follow_table_row_order` (4 rows incl. empty-name → `len() == 4`), `weapon_hand_mode_selects_sockets` (modes `0/1/2/3`; rows `0`, `-1`, out of range), `mount_row_zero_is_unmounted_and_row_resolves` (`resolve_mount_by_row`), `coat_override_and_suppression` (`show_coat`+`coat_body=1` → coat row; `coat_body=-1` → `body == None`; `show_coat=false` → base row), `default_paperdoll_without_weapon_is_unarmed`. Real PAK: `real_weapon_row_19_resolves_one_side_by_hand_mode` (skip if `REAL_CLIENT_DIR` missing; load VFS as the existing real test; mode `0` → `left == None`, mode `1` → `right == None`).

Run: `cargo test -p jx2-render --test npcres_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `jx2-world` wire/entity/sync/render-bridge logic (TASK-22-33B); texture/material (TASK-22-32B); pose math (TASK-22-32A).

## Done when
- [x] `resolve_weapon_by_row(19, 0)` yields only `right`, `(19, 1)` only `left`, `(0, 2)` unarmed; `show_coat` + `coat_body = -1` yields `body == None`.
- [x] Tests `weapon_hand_mode_selects_sockets`, `coat_override_and_suppression`, `default_paperdoll_without_weapon_is_unarmed` pass (production caller: `build_player_visual -> resolve_player_paperdoll_by_ids`, wired by 33B; interim `-> resolve_default_player_paperdoll`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib` and `cargo test -p jx2-render --test npcres_tests`; `cargo test -p jx2-world --test world_player_visual_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test npcres_tests -- -D warnings`; `cargo check -p jx2-world --tests`; `cargo fmt -p jx2-render -p jx2-world -- --check`
- [x] Sweep: `git grep -n "\"单刀1c\"" -- "crates/jx2-render/src/*"` returns only doc-comment hits; `git grep -n "TODO(FEAT-22-33B)" -- crates` returns exactly 1 hit (removed by 33B).
- [x] No field/state is written but never read (`weapon_rows` read by `resolve_weapon_by_row`; `PlayerEquipmentIds` consumed in Step 5, produced by 33B).

## Log (one line per work session, maximum 5)
- 2026-12-09: Added `PlayerEquipmentIds`, `PlayerWeaponRes`, `weapon_rows`, `resolve_weapon_by_row`, `resolve_mount_by_row`, `resolve_player_paperdoll_by_ids` with coat polarity, unarmed default paperdoll, and 6 new `npcres_tests`; `review-5-1` approved.
