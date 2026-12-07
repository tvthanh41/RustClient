# FEAT-22: Live Client Playability & Legacy Parity Remediation
## Fixing GameServer Wire Demuxing, Login/Status Flow, Character 3D Preview, Minimap/World HUDs & F3/F4 Parity

> **Metadata:**
> - **Feature ID:** `FEAT-22`
> - **Priority:** `P0 (Live Client Blocker — End-to-End Playability & Legacy Parity Remediation)`
> - **Complexity:** `9/10`
> - **Estimated Sessions:** `8 sessions (~40h)`
> - **Legacy Kingsoft Modules:** `z.exe`, `SO2GameSvrD`, `KUiSelServer`, `KUiLogin`, `KUiConnectInfo`, `KUiSelPlayer`, `KUiNewPlayer`, `KUiMiniMap`, `KUiRoleStatus`, `KUiSkillBar`, `KUiState`
> - **Target Rust Crates:** `crates/jx2-protocol`, `crates/jx2-net`, `crates/jx2-ui`, `crates/jx2-render`, `crates/jx2-world`, `crates/jx2-app`, `crates/jx2-screens`
> - **Document Scope:** High-level overview only. Binary/PAK evidence lives in `docs/evidence/`, Critical/High/Medium tasks live in `docs/tasks/FEAT-22/Task-22-01.md`..`Task-22-22B.md` (34 atomic tasks), and Low-severity polish items are tracked in `docs/tasks/FEAT-22/LOW_ISSUES.md`.

---

## 1. High-Level Overview

Although `FEAT-01` through `FEAT-21` implemented individual subsystems and unit/synthetic tests, live end-to-end testing against a real `SO2GameSvrD` server and real PAK assets exposed why the client appeared completely broken on launch:

1. **Black world, `-/-` minimap, blank F3, and `0/60` F4 on entering world:** `SO2GameSvrD` sends multiple S2C packets back-to-back inside each `Standard4` TCP frame, `S2cOpcode` missed 69 of 141 opcodes and mismatched 8 sizes (`0x60` `s2c_syncframe`, `0x69`, etc.), `S2cPlayerNormalSync::decode` rejected valid `0x23` headers (`w_len != 272`), and the client never answered `S2C 0x21` (`SyncEnd`) with `C2S 0x22` or sent 3-second `C2S 0x20` keepalives. In addition, `WorldMapRuntime` fell back to `(0, 0)` when `local_player` lagged behind `S2cSyncWorld`.
2. **Broken startup & login flow:** Startup skipped `KUiSelServer` (`0x2a89b2eb`) and opened `KUiLogin` (`0x7676fac8`) directly; `KUiConnectInfo` (`0x83a1ad7d`) status/error modal did not exist while legacy `0x7676fac8` had no `StatusText` widget; `connectings.ini` `[List]`/`[TopServers]` and `Remember` account persistence / `Tab`/`Enter`/`Esc` ergonomics were incomplete.
3. **Broken Character Select screen:** No 3D character preview pass existed for `RoleSelect`/`CreateRole`, 56 of 88 bytes in `BishopRoleEntry` were ignored (blank `Level0..2` and `LoginOrDeleteTime0..2`), `WndText` prepended `$PrefixText` producing jammed `"Têncbtest"`, role creation was blocked if `roles.len() >= 1` and ignored `body_type`, slot 0 was not auto-selected, and `C2S 0x22` delete role was unimplemented.
4. **Broken Minimap & Missing Core HUDs:** Neither minimap (`0xa1b1d57c`) nor regional map (`0x7d4f1e51`) loaded `\maps\<folder>24.jpg` from `maps.pak` or populated `txtSceneName`/`txtScenePos`/`txtFlagPos`/`txtTime`, minimap scale was 16x/32x too zoomed (`1.0` vs `1/16 × 1/32`), `KUiRoleStatus` (top-left HP/MP/Stamina/Exp/Buffs), `KUiSkillBar` (L/R skills), `KUiGatherProgress`, `KUiInteractiveBar`, and `KUiSystemStatus` were never opened, and `TerrainTextureAtlas` ignored `AtlasFull`.
5. **Broken F3 Character Sheet & HUD Z-Order:** `DawnUiShell` lacked persistent HUD layering so clicking `PlayerBar`/Chat raised Chat over F3; F3 hid legacy `[TextAttrs]` (`_txt1.._txt25`) in favor of incomplete English labels, used invisible `\u{2014}` in ASF fonts, and left identity/EXP/5-element/3D paperdoll/tabs unbound.

---

## 2. Sub-Features & Remediation Scope

1. **SUB-22.1: GameServer Multi-Packet S2C Demuxing, 141-Opcode Table, `0x23` Fix, `SyncEnd` & Keepalive** (`TASK-22-01` .. `TASK-22-04`)
   - Complete 141-entry S2C table (`0x20..=0xac`), fix the 8 mismatched sizes and `0xe6` pong, remove spurious `w_len != 272` check on `S2C 0x23`, implement sequential S2C burst demuxing, respond to `S2C 0x21` with `C2S 0x22`, send 3-second `C2S 0x20` keepalive, and log decode/disconnect failures.
2. **SUB-22.2: Map Initial Focus Recovery, Minimap Radar, Core World HUDs & Atlas Recovery** (`TASK-22-05`, `TASK-22-14` .. `TASK-22-18`)
   - Fix `S2cSyncWorld` `(0, 0)` fallback race, render `*24.jpg` radar texture with `1/16 × 1/32` scale and live `txtSceneName`/`txtScenePos`/`txtFlagPos`/`txtTime`, open and bind `KUiRoleStatus` (`0x96211aae`), `KUiSkillBar` (`0xbf32c1af`), `KUiGatherProgress`, `KUiInteractiveBar`, and `KUiSystemStatus`, and recover cleanly from `TerrainTextureAtlas` `AtlasFull`.
3. **SUB-22.3: Server Select First (`KUiSelServer`), `KUiConnectInfo` Status Modal & Login Ergonomics** (`TASK-22-06` .. `TASK-22-09`)
   - Open `KUiSelServer` first with proper Back/Cancel routing, implement `KUiConnectInfo` (`0x83a1ad7d`) with `\ui\Setting.ini` `[InfoString]`, parse `connectings.ini` `[List]` regions and `[TopServers]`, persist `Remember` account, and wire `Tab`/`Enter`/`Esc` keyboard navigation.
4. **SUB-22.4: Character Select Wire Decode, 3D Character Preview, `$PrefixText` Fix & Delete Role** (`TASK-22-10` .. `TASK-22-13`)
   - Decode full 88-byte `BishopRoleEntry`, populate role cards and auto-select slot 0, allow creation up to 3 roles with `body_type`, build `RolePreviewRenderer` from `role_resource.ini`, restrict `$PrefixText` to `WndPrefixText`, and implement `C2S 0x22` delete role.
5. **SUB-22.5: `DawnUiShell` `ScreenLayer` Z-Order, Legacy F3 `[TextAttrs]` & Chat/Quickbar Parity** (`TASK-22-19` .. `TASK-22-22`)
   - Enforce `ScreenLayer` (`Hud < Normal < Modal`), restore legacy Vietnamese F3 `[TextAttrs]` + `WndSubTitle`/`WndLabel`/`TxtNextLevelExp`/5-element widgets, replace invisible `\u{2014}`, fix Chat `[GUILD]` chip & `[TabButtons]` layout, show Quickbar item icons, and wire F3 3D paperdoll & `BtnInfoPad_1..4` tabs.

---

## 3. Severity Allocation Policy

- **Critical / High / Medium issues (34 atomic tasks):** Tracked as `TASK-22-01` .. `TASK-22-22B` in [`docs/tasks/FEAT-22/INDEX.md`](../tasks/FEAT-22/INDEX.md).
- **Low issues (4 items):** Tracked in [`docs/tasks/FEAT-22/LOW_ISSUES.md`](../tasks/FEAT-22/LOW_ISSUES.md) for later polish.

---

## 4. High-Level Completion Criteria

1. Launching `jx2-client` opens `KUiSelServer`, transitions cleanly through `KUiLogin` -> `KUiConnectInfo` -> `KUiSelPlayer` (with 3D preview and full role cards) -> `KUiConnectInfo` -> live game world.
2. Live `SO2GameSvrD` frames (`enter_world.pcap` and live server) demux 100% of packets, complete `S2C 0x21`/`C2S 0x22` and 3s `C2S 0x20` keepalive, and populate world, local player, NPCs, minimap, F3, and F4.
3. World terrain/entities render cleanly, minimap displays `*24.jpg` + coordinates + map name, `KUiRoleStatus` & `KUiSkillBar` display vitals/skills, and persistent HUDs never occlude F3/F4/F5/F11.
4. Full workspace verification (`cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`) passes at Feature Review (`docs/04_FEATURE_REVIEW_PROCESS.md`).

---

## 5. References

- Architecture & Feature Catalog: [`docs/00_INDEX_AND_ARCHITECTURE.md`](../00_INDEX_AND_ARCHITECTURE.md)
- Evidence Library: [`docs/evidence/README.md`](../evidence/README.md)
- FEAT-22 Task Index: [`docs/tasks/FEAT-22/INDEX.md`](../tasks/FEAT-22/INDEX.md)
- FEAT-22 Low-Severity Notes: [`docs/tasks/FEAT-22/LOW_ISSUES.md`](../tasks/FEAT-22/LOW_ISSUES.md)
