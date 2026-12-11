# Evidence: Map-Transition (`S2C 0x22`) Local-Player Lifecycle & `S2C 0x23` Overwrite Matrix

- **Binary:** `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Live Log:** `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (2026-12-11, map `209 -> 310` transition)
- **Date:** 2026-12-11
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + live log trace); `derived` for Rust defect & test mapping
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004e2830 --stop-address=0x004e28df $exe
  objdump -d -M intel --start-address=0x00494430 --stop-address=0x004944d1 $exe
  objdump -d -M intel --start-address=0x00409ec0 --stop-address=0x00409ed9 $exe
  objdump -d -M intel --start-address=0x005541f0 --stop-address=0x00554460 $exe
  objdump -d -M intel --start-address=0x00556d30 --stop-address=0x00556d9a $exe
  objdump -d -M intel --start-address=0x005aff10 --stop-address=0x005b004c $exe
  objdump -d -M intel --start-address=0x004e84f6 --stop-address=0x004e8530 $exe
  objdump -d -M intel --start-address=0x004943a0 --stop-address=0x00494410 $exe
  objdump -d -M intel --start-address=0x004e2a90 --stop-address=0x004e3046 $exe
  objdump -d -M intel --start-address=0x0050f6f0 --stop-address=0x0050fa50 $exe
  ```
- **Used by:** [TASK-22-60A](../tasks/FEAT-22/Task-22-60A.md), [TASK-22-60B](../tasks/FEAT-22/Task-22-60B.md)

---

## 1. `S2C 0x22` (`SyncWorld`) vs `S2C 0x32/0x20` (`ItemSessionReset`)

| Flow | VA Range | Verified Behavior |
| :--- | :--- | :--- |
| **`S2C 0x22` handler** | `0x004e2830..0x004e28df` | Calls `KNpcSet::RemoveAll` non-local (`0x00494430`), `KSubWorld::Load` (`0x005541f0`), `0x004bfc10` (reads still-alive `KPlayer[1]` team roster `+0x5d78`), sets `[core+0x202308] = 1`, stores weather. |
| **Non-local `RemoveAll`** | `0x00494430..0x004944d1` | Starts `skip_count = 1`. Checks `KNpc::IsPlayer()` (`0x00409ec0`: `([npc+0xf0] & 0x200) != 0`). Removes non-players (`0x004944e0`); **skips local player** and increments `skip_count = 2` so `KPlayer[1]` and its `KNpc` remain alive. |
| **`KSubWorld::Load` / `Close`** | `0x005541f0..0x00554460`, `0x00556d30`, `0x005aff10` | If `[this+0x20] != new_subworld_id`: `KSubWorld::Close` -> `KRegion::Close` (`0x005aff10`) clears region cell arrays and sets `[npc+0x58] = -1` (`0x005affd9`/`0x005b0034`) without deleting entities; `0x0055444c` explicitly sets local player `[npc+0x58] = -1` (`m_RegionIndex = -1`). If `subworld_id` is unchanged (duplicate `0x22`), `je 0x0055445b` skips `Close`. |
| **Contrast: `S2C 0x32/0x20`** | `0x004e84f6 -> 0x00421a20 -> 0x004943a0` | `ItemSessionReset` calls full `RemoveAll` (`0x004943a0`), removing **all** `KPlayer` (`0x004946b0`) and **all** `KNpc` (`0x004944e0`) unconditionally, and clears `[core+0x202308] = 0`. Does NOT fire on map change. |

---

## 2. Post-`0x22` Re-Attachment & `S2C 0x23` Overwrite vs Preserve Matrix

1. **`S2C 0x23` (`0x004e2a90`):** `KPlayerSet::FindId` (`0x004e2ab9 -> 0x004ef720`) finds the surviving `KPlayer[1]`, branches to `0x004e2b64`, updates the existing `KNpc` in place, and re-links `[npc+0x58]` via `0x0050f6f0` / `0x0050f2e0` when `map_x >= 0 && map_y >= 0`.
2. **`S2C 0x25` (`0x004e47b0`):** Local snap check (`0x004e4dd4`) triggers when `[npc+0x58] < 0`, calling `0x0050f2e0` to attach the entity to the new region.

| Category | Fields | `S2C 0x23` (`0x004e2a90`) on Existing Local Player |
| :--- | :--- | :--- |
| **Overwritten** | `name`, `figure`, `sex`, `level`, `camp`/`current_camp`, `exp`, `max_life/mana/stamina`, `field_33`, **base stats ONLY** `Str/Vit/Dex/Eng/Ins` (`+0x38b4..+0x38c2`), `stat_f9..109`, cur `life/mana/stamina`, `state_flags` (`0x0050ab70`), PK (`+0x210`), `anti_addiction`, `silver`, position (`0x0050f6f0`), `stall_name`, `secondary_name`, `tong_*` | Written on existing player (`0x004e2b8f..0x004e3038`). `0x0050abc3` reads existing horse slot `[npc+0x2dc]`. |
| **Preserved (untouched)** | **Equipment appearance** (`+0x2cc..+0x2dc`: head/body/leg/coats/weapon/hand_mode/horse/extras), **`KAttribSet` `0x1e..0x21`** (`effective_damage` from `S2C 0x34` `0x24..0x2b`), **`KAttribSet` `0x12..0x16`** (**effective stats** from `S2C 0x34` `0x34..0x38`), all `S2C 0x34` `combat_attrs`, `unspent_stat_points`, `allowed_weapon_mask`, `equip_level_reduction`, `title`/`owned_titles`/`active_title`, `reputation`, `charm`, `reborn_hi`, `cultural_hi`, `relation_mode_211/212`, `custom_camp`, `series` | Never touched by `0x004e2a90`. |

---

## 3. Live Log Trace (`jx2-client.log:119-148`)

- Map `209 -> 310` delivered **two** `S2C SyncWorld` packets (`subworld_id=310, region_id=6160482`, 47 µs apart) and **no** `S2C SyncEnd`.
- Subsequent `server hard-snapped` / `click-move blocked` logs prove `S2C 0x23` re-bound `world.local_player`, while the server **did not** resend `S2C 0x34` equipment or combat-damage tags. Because Rust cleared `local_player` in `sync_world`, `0x23` spawned a blank `WorldEntity` with zeroed `EntityEquipment` (Lv1 model) and `EffectiveDamageSync::default()` (`"-"` in F3).

---

## 4. Rust Defect Inventory & Existing Test Reconciliation

1. **D1 (`crates/jx2-world/src/world.rs:741` `WorldState::sync_world`):** Clears `entities`, `by_dw_id`, `local_player`, `local_counterpart`. Must preserve `local_player` & `local_counterpart`, remove only non-local entities, reset transient action/cast/movement state, set `region_slot = None`, keep local player's persistent buff `skill_effects`, and call `subworld.recenter_window(center)` **without** `relink_entities()` (preventing accidental link at old-map coords if `(rx, ry)` overlaps).
2. **D2 (`crates/jx2-world/src/world.rs:672` `WorldState::apply_position`):** Skips `reg.add_entity` when `old_spatial.region == new_spatial.region` and `cell_x/cell_y` match, leaving a detached (`region_slot == None`) local player permanently unlinked if the new map spawns at the same cell. Must also link when `entity.region_slot.is_none()`.
3. **D3 (`crates/jx2-world/src/sync.rs:1964` `apply_player_fields`):** Overwrites `entity.stat_sync.effective = initial_stats` on existing-player `0x23`, stomping `S2C 0x34` `0x34..0x38` effective stats. Only seed `effective` when `entity.stat_sync.effective == [0; 5]`.
4. **D4 (`crates/jx2-world/src/sync.rs:714` `on_player_normal_sync`):** Different-ID role switch calls `unbind_local_player_counterpart(true)` without calling `remove_entity(old_key)`, which would leak the old role once `sync_world` preserves `local_player`.
5. **D5 (`crates/jx2-app/src/game_session.rs:4230, 4767` & `crates/jx2-screens/src/host.rs:10285, 10340, 12195-12211`):**
   - `prev_local_dw_id != after_local_dw_id` (`4767`) misfired on every map change, wiping `quest`/`chat`/`party`/`guild`/`relations`/`silver`/`trade`. Preserving `local_player` fixes this automatically; move explicit `trade.reset()`, `clear_trade_rooms()`, and trade outbound purge into `ServerPacket::SyncWorld` (`4230`).
   - Gate `local_player_mps` / `local_player_visual_mps` in `host.rs` on `entity.region_slot.is_some()` so the 1-frame window between `0x22` and `0x23`/`0x25` never feeds stale old-map coords to `WorldMapRuntime` or the camera.
6. **Existing tests relying on old wipe/detach behavior (8 tests to align):**
   - `crates/jx2-world/tests/spatial_region_tests.rs:294`, `combat_learned_skill_sync_tests.rs:241`, `combat_status_sync_tests.rs:333`, `render_bridge_tests.rs:425` (asserted `local_player == None` after `sync_world`).
   - `crates/jx2-world/tests/world_relation_social_tests.rs` (`659, 727, 802, 836, 913, 952`), `world_pk_sync_tests.rs` (`284, 314`), `world_relation_pk_tests.rs:467`, and `crates/jx2-app/tests/party_session_tests.rs:701` (used `SyncWorld` as an artificial `unbind_local_player_counterpart(false)` trigger).

---

## Addendum (2026-12-11) — QuickBar & Active-Skill Preservation Across `S2C 0x22`

- **Binary / Live Log:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (live map transitions sending duplicate `S2C 0x22` -> `S2C 0x23`/`0x25` without `S2C 0x38` `QuickBarSync`)
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + live log + Rust source audit)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004890c0 --stop-address=0x00489305 $exe
  objdump -d -M intel --start-address=0x00489840 --stop-address=0x00489875 $exe
  objdump -d -M intel --start-address=0x004e2830 --stop-address=0x004e28df $exe
  ```
- **Used by:** [TASK-22-61](../tasks/FEAT-22/Task-22-61.md)

### Findings
1. **Legacy `S2C 0x22` (`0x004e2830..0x004e28df`):** Preserves `KPlayer[1]` across map transitions, keeping the 4×8 QuickBar array (`[player+0x5be0]`) and active left/right skills (`[player+0x66a0..+0x66ac]`) intact.
2. **Legacy reset points:** `[player+0x5be0]` and `[player+0x66a0..+0x66ac]` are zeroed only in `KPlayer::Init` (`0x00489129..0x00489150`, `0x004892d2..0x004892f9`, fresh player creation `0x00495660`) and `KPlayer::Release` (`0x00489851..0x0048986b`, full teardown such as `S2C 0x32/0x20` -> `0x004943a0 -> 0x004946b0`).
3. **Server map-change wire stream:** `SO2GameSvrD` sends `S2C 0x38` (`QuickBarSync`) only on initial world entry, never on same-server map transitions (`S2C 0x22 -> S2C 0x23/0x25`).
4. **Rust defect (`crates/jx2-app/src/game_session.rs:5919-5934`, `3744-3753`):**
   - `WorldSyncHandler::on_sync_world` (`crates/jx2-world/src/sync.rs:387`) emits `ReconcileEvent::clear_all()`.
   - `GameSession::sync_reconciler_events` treats `ReconcileKind::ClearAll` as a full combat session reset and calls `self.reset_session_combat_state()`, which wipes `quickbar`, `skill_shortcuts`, `left_skill`, and `right_skill`.
   - `ServerPacket::SyncWorld` (`game_session.rs:4318-4370`) already clears transient movement/interaction flags (`mount_channel`, `pending_talk_npc_id`, `pending_pickup_obj_id`, `pending_chase_attack`) except `sit_requested`.
5. **Required fix:** Remove `if has_clear_all { self.reset_session_combat_state(); }` from `sync_reconciler_events` (retaining `self.reconciler.apply_events(events)`), add `self.sit_requested = false;` to `ServerPacket::SyncWorld`, retain `self.reset_session_combat_state()` on different-character `S2C 0x23` (`game_session.rs:4862-4864`), and update the bug-locking assertion in `crates/jx2-app/tests/combat_quickbar_tests.rs:228-258`.
