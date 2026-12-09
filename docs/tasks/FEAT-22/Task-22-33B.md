# TASK-22-33B: Sync `S2C 0x34`/`0x24` player appearance into `EntityEquipment` and build equipped player visuals

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #2 in-game paperdoll shows the default outfit)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-33A (must be Completed: `PlayerEquipmentIds`, `resolve_player_paperdoll_by_ids`, interim `TODO(FEAT-22-33B)` in `build_player_visual`)
- **Evidence:** [docs/evidence/3d-skinning-material-and-player-equip-sync.md](../../evidence/3d-skinning-material-and-player-equip-sync.md) — §4 (tag table, `S2C 0x24` slots, coat polarity), §5 rows 1, 2, 5, 6, 7, §6

## Goal
The wire appearance (`S2C 0x34` tags `0x00..=0x09`, `S2C 0x24` kind-5 slots) lands in one `EntityEquipment::ids: PlayerEquipmentIds`, which keys the visual cache and drives `build_player_visual`, so the equipped character renders instead of the default loadout.

## STOP — report back, do not improvise, if:
- A snippet does not match its anchor symbol, or `PlayerEquipmentIds` / `resolve_player_paperdoll_by_ids` differ from TASK-22-33A.
- **U-22-33B-1** `show_coat` source: the legacy `show_coat` argument is not tied to `state_flags & 0x1000` (`hidden_by_state_flag`, `0x005f1cc0`, `U-8-3`) by any evidence. This task fixes `show_coat = true` (server coat ids are meant to be shown); do not map the `0x1000` bit until an evidence addendum proves the polarity.
- **U-22-33B-2** Tag `0x0b` (extra slot, `0x004a9a60`) has no Rust consumer; it is intentionally not stored (no write-only field).
- A visual test fails for a reason other than a missing default weapon (Step 6).

## Pre-flight
1. `git status` clean; on the branch above; `git grep -n "TODO(FEAT-22-33B)" -- crates` returns exactly 1 hit (`player_visual.rs`).
2. `git grep -n "is_riding" -- crates/jx2-world/src` lists every reader (`player_visual.rs`, `render_bridge.rs` x2, `tick.rs`); they stay valid.

## Steps
### Step 1 — `crates/jx2-world/src/entity.rs`, symbol `EntityEquipment`
Add the field (keep `Default`/`PartialEq`/`Eq`; `PlayerEquipmentIds` is `Copy + Hash`; add `use jx2_render::PlayerEquipmentIds;`):

```rust
    /// Wire appearance row ids (`S2C 0x34` tags `0x00..=0x09`, `S2C 0x24` kind 5); `horse > 0` implies `is_riding`.
    pub ids: PlayerEquipmentIds,
```
Run: `cargo check -p jx2-world` — Expect: compiles (struct literals in tests use `..Default::default()` or fail; fix only literal sites the compiler names).

### Step 2 — `crates/jx2-world/src/sync.rs`, symbol `on_npc_tag_value_sync`
Before `_ => {}` add these arms (see evidence §4; `0x08`/`0x09` use `-1` to suppress the head/leg coat slot):

```rust
                0x00 => entity.equipment.ids.body = value as i16,
                0x01 => entity.equipment.ids.head = value as i16,
                0x02 => entity.equipment.ids.leg = value as i16,
                0x03 => {
                    entity.equipment.ids.horse = (value as i16).max(0);
                    entity.equipment.is_riding = entity.equipment.ids.horse > 0;
                }
                0x04 => {
                    let raw = value as i16;
                    let weapon = raw & 0x1ff;
                    let ids = &mut entity.equipment.ids;
                    (ids.weapon, ids.weapon_hand_mode) = if weapon == 0x1ff || weapon <= 0 {
                        (0, 0)
                    } else {
                        (weapon, ((raw as u16 & 0xc000) >> 14) as u8)
                    };
                }
                0x05 => entity.equipment.ids.coat_head = value as i16,
                0x06 => entity.equipment.ids.coat_body = value as i16,
                0x07 => entity.equipment.ids.coat_leg = value as i16,
                0x08 | 0x09 => {
                    let ids = &mut entity.equipment.ids;
                    let body = if value == 0 { 0 } else { (value as i16).max(0) };
                    ids.coat_body = body;
                    ids.coat_leg = if value == 0 { 0 } else { -1 };
                    if tag == 0x08 {
                        ids.coat_head = if value == 0 { 0 } else { -1 };
                    }
                }
```
Update the doc comment of `on_npc_tag_value_sync` to list tags `0x00..=0x09` (`0x0b` ignored, U-22-33B-2).

### Step 3 — `crates/jx2-world/src/sync.rs`, symbols `on_npc_normal_sync`, `equipment_from_raw`
In `on_npc_normal_sync`, inside the existing `if p.kind == 5 {` block (before `entity.equipment = equipment_from_raw(..)` is fine) add `entity.figure = p.series as u8; // S2C 0x24 +0x18 is the player body figure (evidence §4)`. Replace `equipment_from_raw` body's `is_riding: false` + closing so it computes ids (evidence §4: `+0x19` head, `+0x1b` coat head, `+0x1d` body, `+0x1f` coat body, `+0x21` weapon, `+0x27` hand mode, `+0x28` leg, `+0x2a` coat leg, `+0x2c` horse):

```rust
fn equipment_from_raw(raw: &NpcNormalEquipRaw) -> EntityEquipment {
    let s = raw.slots_19_21;
    let ids = PlayerEquipmentIds {
        head: s[0], coat_head: s[1], body: s[2], coat_body: s[3],
        weapon: if s[4] > 0 { s[4] & 0x1ff } else { 0 },
        weapon_hand_mode: raw.equip_byte_27,
        leg: raw.equip_word_28, coat_leg: raw.equip_word_2a,
        horse: raw.equip_word_2c.max(0),
        show_coat: true, // U-22-33B-1
    };
    EntityEquipment { ids, is_riding: ids.horse > 0, /* existing raw fields unchanged */ ..Default::default() }
}
```
Keep the existing raw-field assignments (`slots_19_21`, `packed_23`, ..., `extra_slots`) inside the literal instead of `..Default::default()`. Also set `show_coat: true` in the tag arms' ids by making `PlayerEquipmentIds::default()` callers use `show_coat: true`: in `WorldEntity` constructors this is `false`; therefore `build_player_visual` (Step 5) forces `show_coat = true` and no tag arm touches it.

### Step 4 — `crates/jx2-world/src/render_bridge.rs`, symbol `VisualRequestKey::Player`
Add `equipment: PlayerEquipmentIds,` to the `Player` variant and `equipment: entity.equipment.ids,` in `from_entity`. Update the four literals in `crates/jx2-world/tests/render_bridge_cache_tests.rs` (`~lines 129, 146, 168, 214`) with `equipment: PlayerEquipmentIds::default(),` (import it from `jx2_render`).

### Step 5 — `crates/jx2-world/src/player_visual.rs`, symbols `PlayerVisualRequest::equipment_ids` (new), `build_player_visual`
```rust
    /// Row ids for the registry: mount state follows `mounted`, coats are always shown (U-22-33B-1).
    fn equipment_ids(&self) -> PlayerEquipmentIds {
        let mut ids = self.equipment.ids;
        ids.show_coat = true;
        ids.horse = match (self.mounted, ids.horse) { (false, _) => 0, (true, h) if h > 0 => h, (true, _) => 1 };
        ids
    }
```
In `build_player_visual` replace the `registry.resolve_default_player_paperdoll(.., Some("单刀1c"), ..)` call (and its `// TODO(FEAT-22-33B)` comment) with `registry.resolve_player_paperdoll_by_ids(vfs, body_type, &ids, request.action)?` where `let ids = request.equipment_ids();`. Replace the three `require_part` head/body/leg calls with a slot-aware check so a suppressed coat slot stays empty:

```rust
    let suppressed = |coat: i16| coat < 0;
    if !suppressed(ids.coat_head) { require_part(resolved.head.as_ref(), body_name, PlayerPartKind::Head)?; }
    if !suppressed(ids.coat_body) { require_part(resolved.body.as_ref(), body_name, PlayerPartKind::Body)?; }
    if !suppressed(ids.coat_leg) { require_part(resolved.leg.as_ref(), body_name, PlayerPartKind::Leg)?; }
```
Remove the `PlayerEquipmentNote` "unmapped" debug log's `TODO(FEAT-14-EQUIP)` wording (the note stays as a report). Run: `cargo check -p jx2-world -p jx2-screens -p jx2-app`.

### Step 6 — re-baseline default-weapon visual tests
Tests that previously relied on the default `单刀1c` loadout now see unarmed players. NEW `crates/jx2-world/tests/player_equip_common/mod.rs`:

```rust
use jx2_render::NpcResRegistry;
use jx2_world::WorldEntity;

/// Gives the entity the former default dual-saber loadout (`单刀1c`, both hands).
pub fn arm_with_dual_sabers(entity: &mut WorldEntity, registry: &NpcResRegistry) {
    let row = registry.weapon_rows.iter().position(|w| w.weapon_name == "单刀1c").expect("单刀1c row");
    entity.equipment.ids.weapon = row as i16;
    entity.equipment.ids.weapon_hand_mode = 2;
}
```
Run `cargo test -p jx2-world --test render_bridge_tests --test world_visual_assembly_tests --test world_player_visual_tests --test world_visual_transform_tests`; for each failure at an `expect("rw")`/`unwrap()` on a weapon, call the helper before the visual build (add `mod player_equip_common;`). Do not edit assertions. `world_player_visual_tests` `~line 734` (`weapons.remove("单刀1c")`) must be re-aimed at an explicit weapon row; STOP if it cannot.

### Step 7 — NEW `crates/jx2-world/tests/player_equip_appearance_tests.rs`
Use the helpers of `world_player_visual_tests.rs` (`real_vfs`, `real_registry`) via the real client folder like its siblings. Tests: (1) `tag_04_value_19_sets_weapon_and_zero_clears` (feed `S2C 0x34` tag `0x04=19` then `0` for a spawned player: `ids.weapon == 19, hand_mode == 0`, then `0`); (2) `tag_04_hand_mode_bits` (`0x8000|19` → mode `2`, `0x4000|19` → `1`, `0x01ff` → unarmed); (3) `tags_08_and_09_suppress_coat_slots` (`0x08=7` → `coat_head == -1, coat_leg == -1, coat_body == 7`; `0x09=7` leaves head untouched; `0` clears); (4) `tag_03_sets_is_riding`; (5) `s2c_24_kind5_populates_figure_and_ids` (slots `[101, 0, 102, 0, 19]`, hand `0`, leg `103` → ids match, `entity.figure` equals the wire byte); (6) `visual_request_key_changes_with_equipment` (`VisualRequestKey::from_entity` differs after tag `0x04`); (7) `build_player_visual_uses_equipment_ids` (weapon `19`, mode `0` → `paperdoll.right_weapon.is_some()`, `left_weapon.is_none()`; suppressed `coat_head = -1` + `show` → `paperdoll.head.is_none()`).

Run: `cargo test -p jx2-world --test player_equip_appearance_tests`
Expect: 7 passed, 0 failed.

## Do NOT touch
- `NpcResRegistry` logic (TASK-22-33A); skinning/material (TASK-22-32A/B); `S2C 0x23` movement/route fields (TASK-22-34A, TASK-22-36A).

## Done when
- [x] After `S2C 0x34` tag `0x04 = 19`, `entity.equipment.ids.weapon == 19`; `VisualRequestKey::Player` differs and the cached paperdoll is rebuilt with `right_weapon` only.
- [x] Tests `build_player_visual_uses_equipment_ids`, `visual_request_key_changes_with_equipment` pass (production caller: `WorldSyncHandler::on_npc_tag_value_sync -> VisualRequestKey::from_entity -> RenderBridge::reconcile_active_entities -> build_player_visual -> resolve_player_paperdoll_by_ids`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib` and `--test player_equip_appearance_tests --test world_player_visual_tests --test render_bridge_cache_tests --test render_bridge_tests --test world_visual_assembly_tests --test world_visual_transform_tests --test world_visual_animation_tests --test network_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test player_equip_appearance_tests -- -D warnings`; `cargo check -p jx2-app -p jx2-screens`; `cargo fmt -p jx2-world -- --check`.
- [x] Sweep: `git grep -n "TODO(FEAT-22-33B)" -- crates` returns 0 hits; `git grep -n "单刀1c" -- crates/jx2-world/src` returns 0 hits.
- [x] No field/state is written but never read (`ids` read by the key and the builder; tag `0x0b` deliberately not stored).

## Log (one line per work session, maximum 5)
- 2026-12-09: Synced `S2C 0x34` (`0x00..=0x09`) & `S2C 0x24` kind-5 player appearance into `EntityEquipment::ids`, wired `VisualRequestKey::Player` & `DurationIdentity::Player` & `build_player_visual`, re-baselined visual tests, and added 8 `player_equip_appearance_tests`; `review-6-2` approved.
