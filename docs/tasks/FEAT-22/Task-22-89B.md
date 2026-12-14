# TASK-22-89B: Populate Entity Stature Height (`U-7-1`), Mount Offsets, and Doing `extra_z` (`U-7-4`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-89A](Task-22-89A.md) (must be Completed)
- **Evidence:** [docs/evidence/overhead-nameplate-stature-height.md](../../evidence/overhead-nameplate-stature-height.md) — §2–3, §5; [docs/evidence/overhead-nameplate-and-stall-draw.md](../../evidence/overhead-nameplate-and-stall-draw.md) — §5 (`U-7-1`, `U-7-4`)

## Goal
Resolve `U-7-1` and `U-7-4` by populating `WorldEntity::stature_offset` from `\settings\npcres\人物类型.txt` (`高度`), mounted `+35`, and `\settings\npcres\特殊坐骑动作路径表.txt` (`Height` when `AniPath` is non-empty). Apply legacy `extra_z` for `NpcDoing::SpecialSkill` (`0x0d` Sit) and `Special1..=Special3` (`0x0e..=0x10` 3-phase leap) in `build_overhead_with_offset` and `is_overhead_potentially_visible`.

## STOP — report back, do not improvise, if:
- `TASK-22-89A` is not yet `[x]` Completed in `INDEX.md`.
- Any synthetic test VFS omits `\settings\npcres\特殊坐骑动作路径表.txt` and fails load (must default to empty map).
- Changing `parse_character_types` empty-height fallback from `130.0` to `0.0` breaks an existing test asserting `130.0` for an empty cell.
- Syncing `stature_offset` via `StatureIdentity` change detection clobbers a manually set `entity.stature_offset` in an existing `jx2-world` or `jx2-screens` test (such as `persist_sfx_tests.rs`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-89A` `[x]` Completed in `INDEX.md`.
2. Inspect `crates/jx2-render/src/npcres.rs` (`NpcResRegistry`, `load_from_vfs`, `parse_character_types`, `resolve_mount_by_row`), `crates/jx2-world/src/render_bridge.rs` (`duration_identity`, `prepare_entity_durations`, `is_overhead_potentially_visible`), `crates/jx2-world/src/tick.rs` (`packet_identity_target_dw_id`, `apply_decoded_server_packet`), `crates/jx2-world/src/nameplate.rs` (`build_overhead_with_offset`), and `crates/jx2-world/src/fsm.rs` (`NpcDoing`).

## Steps
### Step 1 — `crates/jx2-render/src/npcres.rs` & `crates/jx2-render/tests/npcres_tests.rs`, symbols `NpcResRegistry`, `parse_character_types`, `parse_special_mount_heights`, `resolve_stature_height`
1. Add `pub special_mount_heights: HashMap<i32, i32>` to `NpcResRegistry` (initialized empty in `new_empty`).
2. In `parse_character_types`, change the empty `高度` fallback from `.unwrap_or(130.0)` to `.unwrap_or(0.0)` (legacy `0x0047c132`/`0x0047c39a`).
3. Add `pub fn parse_special_mount_heights(&mut self, tab: &TabDocument)` reading `"AniPath"` and `"Height"` keyed by **0-based data row index** (`row as i32`, matching `0x0047daa4..0x0047dc08`), inserting `(row as i32, height)` **only when** `!ani_path.is_empty()` and `height != 0` (`KNpcRes::SetHorse` `0x005f3287..0x005f32ee`), and load `\settings\npcres\特殊坐骑动作路径表.txt` optionally in `load_from_vfs` (missing file -> empty map, no error).
4. Add `resolve_stature_height` on `NpcResRegistry`:

```rust
/// Resolves `KNpcRes::GetHeight + GetHorseHeightOffset` (`0x005f3a90..0x005f3b63`).
/// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2–2.3).
pub fn resolve_stature_height(&self, display_type: &str, mounted: bool, horse_id: i32) -> i32 {
    let base = self.character_types.get(display_type).map_or(0, |e| e.height.round() as i32).max(0);
    if !mounted {
        return base;
    }
    base.saturating_add(35).saturating_add(self.special_mount_heights.get(&horse_id).copied().unwrap_or(0))
}
```

5. Add unit tests in `crates/jx2-render/tests/npcres_tests.rs` covering unmounted player/NPC (`标准男主角 = 130`, `饿狼 = 80`), empty `高度` (`箱子 = 0`) and unknown type (`0`), normal horse (`horse_id = 1` -> `+35`), special horse (`46` `玉麒麟` -> `+35 + 50`, `49` `象` -> `+35 + 100`), empty-`AniPath` special row (`75` `斑马` -> `+35 + 0`), and dismounted with retained `horse_id = 46` (`+0`).

Run: `cargo test -p jx2-render --test npcres_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/{render_bridge.rs, tick.rs}`, symbols `StatureIdentity`, `stature_identity`, `WorldRenderBridge::sync_entity_stature`, `packet_identity_target_dw_id`, `apply_decoded_server_packet`
1. In `crates/jx2-world/src/render_bridge.rs`, add `pub(crate) struct StatureIdentity { pub is_player: bool, pub display_type: String, pub mounted: bool, pub horse_id: i16 }`, `stature_identity(entity, templates)` (using `entity.equipment.is_riding`, `entity.equipment.ids.horse`, `select_player_body(entity.figure, entity.sex).body_type.as_str()` for `NpcKind::Player`, and `templates.res_type_override(&entity.title).unwrap_or(entity.npc_res_type.as_str())` for non-players), and:

```rust
pub fn sync_entity_stature(&self, world: &mut WorldState, key: EntityKey) -> Option<i32> {
    let id = stature_identity(world.get(key)?, &world.templates);
    let height = self.registry.resolve_stature_height(&id.display_type, id.mounted, i32::from(id.horse_id));
    if let Some(entity) = world.get_mut(key) {
        entity.stature_offset = height;
    }
    Some(height)
}
```

2. In `crates/jx2-world/src/tick.rs`: add `ServerPacket::NpcSecondarySync(p) => Some(p.id),` to `packet_identity_target_dw_id`; track `stature_identity` alongside `duration_identity` in `apply_decoded_server_packet` (`before` / `after`) and call `self.render_bridge.sync_entity_stature(&mut self.world, after_key)` **only when** newly spawned or `before_stature != after_stature`.

### Step 3 — `crates/jx2-world/src/{nameplate.rs, render_bridge.rs}`, symbols `doing_overhead_extra_z`, `build_overhead_with_offset`, `is_overhead_potentially_visible`
1. Add `pub(crate) fn doing_overhead_extra_z(entity: &WorldEntity) -> i32` in `crates/jx2-world/src/nameplate.rs`:

```rust
/// Legacy `extra_z` (`0x004f78e0..0x004f79ec`): Sit (`0x0d`) ramp to `-45` and 3-phase leap (`0x0e..=0x10`) arc `0..=+100`.
pub(crate) fn doing_overhead_extra_z(entity: &WorldEntity) -> i32 {
    match entity.doing {
        NpcDoing::SpecialSkill => -((entity.cur_frame.min(22) as i32) * 45 / 22),
        NpcDoing::Special1 => if entity.cur_frame >= 5 { ((entity.cur_frame - 5).saturating_mul(25)).min(100) as i32 } else { 0 },
        NpcDoing::Special2 => 100,
        NpcDoing::Special3 => 100i32.saturating_sub((entity.cur_frame.min(4) as i32) * 25),
        _ => 0,
    }
}
```

2. In `build_overhead_with_offset` (`nameplate.rs`) and `is_overhead_potentially_visible` (`render_bridge.rs`), compute head Z as `entity.map_z.saturating_add(entity.stature_offset).saturating_add(doing_overhead_extra_z(entity))`.

### Step 4 — `crates/jx2-world/tests/overhead_stature_height_tests.rs` (new test file per `05_TASK_CREATION.md` §2.7)
Add integration tests backed by real PAKs exercising `WorldSimulation::apply_decoded_server_packet -> WorldRenderBridge::sync_entity_stature -> build_overhead_with_offset`:
1. `spawned_player_and_npc_populate_stature_and_project_above_head`: `标准男主角` gets `stature_offset = 130`, projects HP bar `112.5 px` and nameplate `129.5 px` above feet at `zoom = 5500`; `饿狼` NPC gets `80`.
2. `mount_dismount_and_special_mount_update_stature_across_packets`: `NpcTagValueSync` tag `0x03` (`1 -> 165`, `46` `玉麒麟 -> 215`, `75` `斑马 -> 165`), `NpcSecondarySync` cmd `6` dismount restores `130` (with retained `ids.horse`), and cmd `5` remount restores `130 + 35 + special`.
3. `title_res_type_override_updates_npc_stature`: `NpcNormalSync` `title` matching a template override updates `stature_offset` to the override `npc_res_type`'s height.
4. `doing_extra_z_applies_sit_ramp_and_three_phase_leap`: `SpecialSkill` (`cur_frame` `0 -> 0`, `11 -> -22`, `22 -> -45`), `Special1` (`0..=5 -> 0`, `7 -> 50`, `9 -> 100`), `Special2` (`100`), `Special3` (`0 -> 100`, `2 -> 50`, `4 -> 0`), `Stand` (`0`), plus `is_overhead_potentially_visible` consistency.

Run: `cargo test -p jx2-world --test overhead_stature_height_tests`
Expect: 4 passed, 0 failed.

## Do NOT touch
- `IsometricCamera` projection math in `crates/jx2-render/src/coords.rs` (`TASK-22-89A`).
- `m_Doing == 0x14` skill-vtable custom Z query (`U-7-4` deferred residual).
- `character_name_color.ini` color resolution, stall banner formatting, chat bubble layout, or `jx2-protocol` wire offsets.

## Done when
- [x] `NpcResRegistry` loads `特殊坐骑动作路径表.txt` (`Height` gated by `!AniPath.is_empty()`), defaults empty `高度` to `0.0`, and exposes `resolve_stature_height`; live-synced players/NPCs populate `stature_offset` so `标准男主角` projects HP bar `112.5 px` and nameplate `129.5 px` above feet at `zoom = 5500`.
- [x] All 4 tests in `overhead_stature_height_tests` and the new `npcres_tests` stature tests pass (production callers: `NpcResRegistry::load_from_vfs`, `WorldSimulation::apply_decoded_server_packet -> WorldRenderBridge::sync_entity_stature`, `build_overhead_with_offset`, `is_overhead_potentially_visible`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test npcres_tests`, `cargo test -p jx2-world --lib --test overhead_stature_height_tests --test world_overhead_tests --test persist_sfx_tests --test leap_skill_tests --test tick_tests --test render_bridge_tests --test render_frame_reuse_tests --test player_equip_appearance_tests --test world_mode_sync_tests --test world_quest_marker_tests`, and `cargo test -p jx2-screens --lib --test world_overlays_seam_tests --test stall_world_and_player_menu_tests --test viewport_left_click_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test npcres_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test overhead_stature_height_tests --test world_overhead_tests --test persist_sfx_tests --test leap_skill_tests --test tick_tests --test render_bridge_tests --test render_frame_reuse_tests --test player_equip_appearance_tests --test world_mode_sync_tests --test world_quest_marker_tests -- -D warnings`, `cargo clippy -p jx2-screens --lib --test world_overlays_seam_tests --test stall_world_and_player_menu_tests --test viewport_left_click_tests -- -D warnings`, `cargo check -p jx2-app`, and `cargo fmt -p jx2-render -p jx2-world -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "stature_offset" crates/jx2-world/src/` confirms `WorldRenderBridge::sync_entity_stature` is the single production writer (besides `0` at spawn constructors) and all readers (`nameplate.rs`, `render_bridge.rs`) consume it directly.
- [x] No field/state is written without a production reader.

## Log (one line per work session, maximum 5)
- 2026-12-13: Architect — Created task from `z_unpacked.exe` `0x0047da3b`/`0x004f7830`/`0x005f3a90` disassembly and `jx2-world` audit.
- 2026-12-14: 4 Neon — Reviewed and refined task spec: added `AniPath` gate & 0-based indexing, `equipment.is_riding` + `ids.horse`, `NpcSecondarySync` + `StatureIdentity` guard, `SpecialSkill`/`Special1..=3` `extra_z`, and scoped Quality Gate §8 checks.
- 2026-12-14: 4 Neon — Implemented `NpcResRegistry::special_mount_heights`/`resolve_stature_height`, `WorldRenderBridge::sync_entity_stature` via `StatureIdentity` in `tick.rs`, and `doing_overhead_extra_z` in `nameplate.rs`/`render_bridge.rs`; tests 247 passed (100 jx2-render, 75 jx2-world, 72 jx2-screens); clippy/check/fmt clean.
