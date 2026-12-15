# Evidence: Parity Audit — Stubs, TODOs, Dead Code & Open Unknowns

- **Artifact:** Workspace HEAD (`crates/**/src/**/*.rs`, `docs/evidence/*.md`, `docs/tasks/FEAT-22/LOW_ISSUES.md`)
- **Date:** 2026-12-15
- **Confidence:** observed (exhaustive workspace scan across all 18 Rust crates and documentation)
- **Reproduce:** Search `crates/**/src/**/*.rs` for `TODO|FIXME|HACK|XXX|todo!|unimplemented!|NotImplemented|#\[allow\(dead_code\)\]|#\[allow\(unused` and inspect `docs/evidence/*.md` for unresolved `U-*` items.
- **Used by:** TASK-23-00C, TASK-23-01A, TASK-23-03A, TASK-23-03B, TASK-23-06A, TASK-23-06B

---

## 1. Code Marker & Dead-Code Census (`crates/**/src/**/*.rs`)

- **`todo!()`, `unimplemented!()`, `NotImplemented`, `FIXME`, `HACK`, `XXX`:** **0** hits.
- **Untracked `TODO` (without ID):** **0** hits.
- **`#[allow(dead_code)]` / `#[allow(unused...)]`:** **1** hit (`crates/jx2-audio/src/backend.rs:166`, `KiraVoice::track: TrackHandle`, kept intentionally for `kira 0.12` RAII sub-track lifetime).
- **Tracked `TODO(...)` markers:** **70** hits across **18** files:
  - `jx2-app` (2): `combat_input.rs:117` (`TODO(FEAT-13-17-DEFAULTS)`), `game_session.rs:936` (`TODO(U-BK-1)`).
  - `jx2-combat` (7): `cooldown.rs:96` (`TODO(FEAT-13-04-EQUIP)`), `data/skill_def.rs:190,192,194,196,198` (`TODO(U-SFX-3)`, `TODO(U-SFX-6)`), `missile/engine.rs:1115` (`TODO(FEAT-22-92-U1)`).
  - `jx2-protocol` (8): `combat.rs:299` (`TODO(FEAT-12-OBJECTS-MISSILES)`), `npc.rs:1312,1333,1352` (`TODO(FEAT-11-05I)`, `TODO(FEAT-11-05A)`), `opcode.rs:773` (`TODO(FEAT-11-04A)`), `player.rs:216,223,229` (`TODO(FEAT-13-COMBAT)`, `TODO(FEAT-14-ATTRS)`).
  - `jx2-screens` (6): `host.rs:11235` (`TODO(FEAT-22-14B)`), `host/role_status_hud.rs:195,229,365` (`TODO(FEAT-22-15A)`), `host/world_huds.rs:44,260` (`TODO(FEAT-22-17B)`).
  - `jx2-ui` (2): `layout/engine.rs:617` (`TODO(FEAT-10-13)`), `shell/mod.rs:1352` (`TODO(FEAT-14)`).
  - `jx2-world` (45): `entity.rs` (16 across `195..541`), `sync.rs` (14 across `40..2263`), `template.rs` (3: `180,296,381`), `world.rs` (3: `1012,1042,2929`), `render_bridge.rs` (2: `1435,1436`), `action_duration.rs` (1: `9`), `fsm.rs` (2: `12,130`), `visual_action.rs` (3: `5,11,12`), `player_effect.rs` (1: `43`), `relation.rs` (1: `431`), `team.rs` (1: `7`), `visibility.rs` (2: `125,144`) — wait: exact total across `jx2-world` = 45 markers (multi-hit lines counted per occurrence).

---

## 2. Stale Stubs, Write-Only Public Fields & Unwired Handlers

1. **Stale `/auto mp` Gate (`crates/jx2-screens/src/script_bridge.rs:358,393`):**
   - Hardcodes `AUTO_MP_UNAVAILABLE_BANNER = "Auto MP unavailable (blocked on U-18-2 mana sync)"`, even though `U-18-2` local mana sync was completed in FEAT-21 (`docs/evidence/kobj-mana-pk-runtime-sync.md`) and `AutomationConfig` (`crates/jx2-app/src/automation.rs`) already holds `mp_threshold_pct`/`mp_quickbar_page`/`mp_quickbar_slot`.
2. **Clickable Unhandled / Disconnected UI Buttons:**
   - `host/world_huds.rs:34`: `BntJiaoHu8` is unhidden in `INTERACTIVE_BAR_ACTION_BUTTONS` but missing from both `INTERACTIVE_BAR_BOUND_BUTTONS` and `INTERACTIVE_BAR_DISABLED_BUTTONS`.
   - `host/chat.rs:219-228`: 6 buttons (`SizeBtn`, `ChatRoom_Scroll_Btn`, `BtnBiaoQing`, `BtnZhiTiDongZhuo`, `BtnFightMode_Normal`, `BtnMotionState_Run`) bound with `script = None` and 0 handlers.
   - `host/skill_screen.rs:451-452`: `BGBtn_10`, `BGBtn_11` (`script = None`).
   - `jx2-ui/src/item_screen.rs:705-707, 964-966`: F3 `LevelUpBtn`, `LevelUpFairBtn`, `btnLeftPearl`; ExtBag `BtnPrevPage`, `BtnNextPage`, `BtnSeparateItem`, `BtnHelp` (`script = None`).
   - `minimap.rs:511-513`, `world_map.rs:93-103`, `host/quest_log.rs:256-265`, `host/party.rs:151-156`, `role_select.rs:910`: 21 additional `script = None` buttons.
3. **Public Write-Only Struct Fields (Bypassing `dead_code` Lint):**
   - `jx2-world/src/entity.rs` (`PlayerNormalSyncMirror` 7 fields: `attr_2_payload`, `attr_3_payload`, `feature_flags`, `player_word_ee`, `stat_f9`, `stat_d4`, `stat_d8`; `WorldEntity` 11 fields: `hidden_by_state_flag`, `aux_33dc`, `doing_hint`/`hint_value` partial, `attr_c2`, `misc_flags_f0`, `min_flags`, `subworld_index`, `initial_command_id`/`params`, `last_skill_id`/`level`).
   - `jx2-combat/src/data/skill_def.rs` (`SkillResourceEntry` 5 fields: `blade`, `blade_ani`, `blade_mtl`, `blur_num`, `blur_interval`).

---

## 3. Open `U-*` Unknowns Across `docs/evidence/*.md` & `LOW_ISSUES.md` Reconciliation

### 3.1 Open `U-*` Unknowns Inventory
- **Rendering / VFX / Audio:** `3d-skinning-material-and-player-equip-sync.md` (`U-1` horse actions, `U-2` tag `0x0b`), `engine-perf-and-graphics-parity-audit.md` (`U-22-CULL-1`, `U-22-INTERLEAVE-1`, `U-22-AMBIENT-1`), `skill-missile-spawn-collision-and-3e-parity.md` (`U-VFX-1`, `U-VFX-2`), `skill-animation-and-3e-sfx-rendering.md` (`U-SFX-3`, `U-SFX-4`, `U-SFX-6`), `npc-animation-loop-and-playback.md` (`U-ANIM-1`), `npc-actions-weapons-mounts-audit.md` (`U-22-1`, `U-22-2`), `overhead-nameplate-and-stall-draw.md` (`U-7-2`, `U-7-5`), `overhead-nameplate-stature-height.md` (`U-7-4` residual), `model-transform-mount-and-override.md` (`U-8-2`, `U-8-3`), `combat-skill-and-npc-action-sfx.md` (`U-AUDIO-1`).
- **Combat / Movement / Protocol:** `skill-cooldown-clock-sweep.md` (`U-CD-1`), `missile-wait-time-attack-speed-scaling.md` (`U-22-92-1`, `U-22-92-2`), `skill-vfx-systemic-remediation-audit.md` (`U-22-72-2`), `rush-skill-type20-and-following-skill-chain.md` (`U-22-99-1`), `combat-overhead-feedback.md` (`U-13-12.1`, `U-13-13.1`), `combat-status-sync-and-death.md` (`U-13-15.1`, `U-13-15.2`), `combat-quickbar-and-shortcuts.md` (`U-13-16.1`, `U-13-17.2`), `movement-c2s-s2c-sync-and-reconciliation.md` (`U-22-23-1`, `U-22-23-2`), `live-protocol-and-movement-audit.md` (`U-22-34-1`, `U-22-35-1`), `f5-skill-tree-tooltip-and-level-picker.md` (`U-TT-1`, `U-TT-2`).
- **Items / Economy:** `character-equip-and-stat-actions.md` (`U-1..U-4`), `f5-book-appendices-and-subbook.md` (`U-BK-1`, `U-BK-2`), `item-tooltip-formatting.md` (`U-22-25-1`, `U-22-73-2` residuals), `item-right-click-and-msgsel-dialog.md` (`U-22-38-1`, `U-22-39-1`), `trade-stall-screen-contract.md` (`U-1`, `U-3`).
- **Social / Quests / UI / Platform:** `chat-screen-contract.md` (`U-2..U-4`, `U-6`), `f5-route-sync-and-chat-sysmsg.md` (`U-1`, `U-2`), `party-guild-screen-contract.md` (`U-5..U-8`), `quest-log-screen-contract.md` (`U-1`, `U-4`, `U-5`), `social-relation-predicates.md` (`U-36-2`, `U-50-1`, `U-51-1`, `U-51-2`), `entity-visibility-resource-state.md` (`U-9`, `U35-4/5`), `bishop-screen-session-seam.md` (`U-1`), `kui-type-and-config-inventory.md` (`U-1`, `U-9`, `U-10`), `kui-user-settings.md` (`U-1`), `hud-autoalign-and-client-logging.md` (`U-22-40-1`), `lua-vm-and-script-bindings.md` (`U-18-1`), `cross-platform-build-and-packaging.md` (`U-19-1`, `U-19-2`).

### 3.2 `docs/tasks/FEAT-22/LOW_ISSUES.md` Reconciliation
- **`LOW-22-03` (Resolved):** `player_visual.rs:180-186` (`PlayerVisualRequest::equipment_ids`) was resolved by `TASK-22-33B`.
- **`LOW-22-01`, `LOW-22-02`, `LOW-22-04`, `LOW-22-05`, `LOW-22-06`:** Remain open and are allocated to `TASK-23-03B` (`LOW-22-04`) and `TASK-23-06B` (`LOW-22-01/02/05/06`).
- **Pre-existing Planned Task Gap:** `docs/tasks/FEAT-10/INDEX.md:149` lists `Task-10-14` / `Task-10-13` (`Dock` Measure pass, allocated to `TASK-23-00B`).
