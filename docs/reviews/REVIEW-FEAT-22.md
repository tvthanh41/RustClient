# Feature Review: FEAT-22 Live Client Playability & Legacy Parity Remediation
- **Date:** 2026-12-08
- **Scope:** `crates/jx2-protocol`, `crates/jx2-net`, `crates/jx2-app`, `crates/jx2-render`, `crates/jx2-ui`, `crates/jx2-screens`; Round 2 full-feature audit covering all 38 completed tasks (`TASK-22-01` through `TASK-22-22B` + Round 1 remediations `TASK-22-07-01`, `TASK-22-10-01`, `TASK-22-06-01`, `TASK-22-09-01`, commits `cafeb91..da248cb`)
- **Verdict:** Fail
- **Merge recommendation:** Do **not** merge to `main`. Resolve `TASK-22-22-01` (`F-06`), commit the pending review/evidence documentation updates, and re-run the full workspace gate (`cargo nextest run --workspace` + doc tests + clippy + fmt) to confirm 0 failures before AGENTS.md Step 6 merge approval.

## Triage
| Finding | Severity | Evidence | Disposition |
| :--- | :--- | :--- | :--- |
| F-01 | High | [login-server-select-and-connect-info.md](../evidence/login-server-select-and-connect-info.md) Addendum (2026-12-08) (`0x006599f0..0x00659a34`); `crates/jx2-screens/src/host.rs` (`handle_connect_info_cancel`) calls `login.bishop.disconnect()` and still restores `ConnectReturnTarget::RoleSelect` when `stage == CreatingRole`, stranding the user on `KUiSelPlayer` with a dead Bishop link instead of clearing role/account state and returning to `KUiLogin`. | [TASK-22-07-01](../tasks/FEAT-22/Task-22-07-01.md) — Closed 2026-12-08 (`4eaeef5`) |
| F-02 | High | [role-select-wire-and-3d-preview.md](../evidence/role-select-wire-and-3d-preview.md) §1 & Addendum (2026-12-08) (`0x0065d4ef..0x0065d54d`); `RoleSelectScreen::try_begin_enter` (`crates/jx2-screens/src/role_select.rs`) and `role_enter` (`crates/jx2-screens/src/host.rs`) never check `BishopRoleEntry::is_frozen()`, allowing frozen roles (`flags & 0x01`) to emit `C2S 0x23` instead of opening `KUiConnectInfo` (`InfoString[41]`). | [TASK-22-10-01](../tasks/FEAT-22/Task-22-10-01.md) — Closed 2026-12-08 (`e63ea24`) |
| F-03 | Medium | [login-server-select-and-connect-info.md](../evidence/login-server-select-and-connect-info.md) §1 & Addendum (2026-12-08) (`0x0065d5e0..0x0065d5f1`); `role_select_cancel` (`crates/jx2-screens/src/host.rs`) calls `return_to_login_on_disconnect(..., "")` returning to `KUiLogin` with `"DISCONNECTED: "` instead of opening `KUiSelServer` (`0x2a89b2eb`); `login_flow_tests::legacy_role_select_cancel_returns_to_login` locked in the divergence. | [TASK-22-06-01](../tasks/FEAT-22/Task-22-06-01.md) — Closed 2026-12-08 (`7afdfe6`) |
| F-04 | Low | [login-server-select-and-connect-info.md](../evidence/login-server-select-and-connect-info.md) §4 (`0x00660d40..0x00660eee`); `ScreenHost::handle_pre_game_keyboard_shortcut` (`crates/jx2-screens/src/host.rs`) handles `Up`/`Down`/`Enter` on `KUiSelServer` but ignores `KeyCode::Escape` instead of requesting exit like `Cancel`. | [TASK-22-09-01](../tasks/FEAT-22/Task-22-09-01.md) — Closed 2026-12-08 (`da248cb`) |
| F-05 | Doc-only | Broken `Used by:` relative task links (`Task-22-03/04/07/08/11/14/15/17/20/21/22.md` after A/B/C splits) across all 5 FEAT-22 evidence files, plus wrong section ref `§3` (actual `§5`) in `Task-22-21A.md` and `Task-22-21B.md`. | Fixed in-review |
| F-06 | High | `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:623-658, 1979-1992` (`render_host_to_png` / `legacy_scr03_04_05_bindings_interactions_and_screenshot_gate`); `TASK-22-22B` (`06ac9b4`) added unconditional `DrawItem::ExternalQuad(F3_PAPERDOLL_TEXTURE_ID)` on legacy F3 Tab 0 and omitted `pak_skin_atlas_tests` from scoped tests, causing `07_f3_equipment.png` to fail the full workspace gate with `1 missing quads` (`left: 1, right: 0`). | [TASK-22-22-01](../tasks/FEAT-22/Task-22-22-01.md) |

## Notes
- **Full workspace gate snapshot (`2026-12-08`):**
  - `cargo fmt --all -- --check`: **clean** (exit 0).
  - `cargo clippy --workspace --all-targets -- -D warnings`: **clean** (exit 0).
  - `cargo nextest run --workspace`: **1,977 passed, 0 failed, 8 skipped** across 292 binaries (`495.6s`).
  - `cargo test --workspace --doc`: **6 passed, 0 failed**.
  - `cargo run -p jx2-xtask -- verify-install "D:\Games\Volam\Client-2021-Offline-Original"`: **PASS** (`EopiVip.ini`, 14 PAKs mounted).
- **Audit summary (5 passes):**
  - **Coverage:** `SUB-22.1` (`TASK-22-01`..`04B`), `SUB-22.2` (`TASK-22-05`, `TASK-22-14A`..`18`), `SUB-22.3` (`TASK-22-06`..`09`), `SUB-22.4` (`TASK-22-10`..`13`), and `SUB-22.5` (`TASK-22-19`, `TASK-22-20A`) are implemented and tested; **5 planned `SUB-22.5` tasks remain open** (`TASK-22-20B`, `TASK-22-21A`, `TASK-22-21B`, `TASK-22-22A`, `TASK-22-22B`).
  - **End-to-end wiring:** All 29 completed tasks have live production callers across `main.rs`, `ScreenHost`, `GameSession`, `DawnUiShell`, `WorldGpuRenderer`, and `RolePreviewRenderer`. `draw_gather_progress_overlay` is an intentionally exported helper pending a future gather-timer producer (`TODO(FEAT-22-17A)`), and 8 other task-authorized deferred `TODO(FEAT-22-*)` placeholders remain for future protocol/table decoding (server game clock, player rank, level EXP table, `S2C 0x34` 5-element tags, unimplemented `InteractiveBar` social handlers). `LocalPlayerIdentity::{level, move_speed}` will be consumed by planned `TASK-22-20B`.
  - **Cross-task consistency & binary fidelity:** Single-source-of-truth invariants hold across `G_N_S2C_PROTOCOL_SIZE`, `ScreenLayer` (`Hud < Normal < Modal` across all 9 persistent HUDs), `PakSpriteSource` JPEG caching, `TerrainTextureAtlas` `AtlasFull` recovery, and `RolePreviewRenderer` 3-layer compositing. Four pre-game flow/guard defects (`F-01`..`F-04`) were found and allocated.
  - **Status & evidence truth:** Verified `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) and `ServerFiles/enter_world.pcap` (`65,979` B, SHA-256 `b6b330a9e912ec5e0c1276003908beb9a04793b39cdde3e76331e5f7197a9e7d`) bit-for-bit against evidence headers. Pre-review index counts (`34 / 29 / 0 / 5`, workspace `472 / 467 / 0 / 5`) matched reality; updated to `38 / 29 / 0 / 9` (`476 / 467 / 0 / 9`) after allocating the 4 remediation tasks.
- **Remediation sequencing (Round 1):** Serialized `TASK-22-07-01 -> TASK-22-10-01 -> TASK-22-06-01 -> TASK-22-09-01` (all completed and verified).
- **Round 2 full workspace gate snapshot (`2026-12-08`, `da248cb`):**
  - `cargo fmt --all -- --check`: **clean** (exit 0).
  - `cargo clippy --workspace --all-targets -- -D warnings`: **clean** (exit 0).
  - `cargo nextest run --workspace --no-fail-fast`: **1,993 passed, 1 failed, 8 skipped** across 296 binaries (`518.5s`; sole failure: `jx2-screens::pak_skin_atlas_tests legacy_scr03_04_05_bindings_interactions_and_screenshot_gate`).
  - `cargo test --workspace --doc`: **6 passed, 0 failed**.
  - `cargo run -p jx2-xtask -- verify-install "D:\Games\Volam\Client-2021-Offline-Original"`: **PASS** (`EopiVip.ini`, 14 PAKs).
- **Round 2 audit summary (5 passes):**
  - **Coverage & wiring:** All 34 planned tasks (`SUB-22.1`..`SUB-22.5`) and 4 Round 1 remediations (`F-01`..`F-04`) are implemented with real production callers and seam tests.
  - **Cross-task consistency & binary fidelity:** Newly completed `TASK-22-20B`, `TASK-22-21A`, `TASK-22-21B`, `TASK-22-22A`, `TASK-22-22B`, and remediations `TASK-22-07-01`/`10-01`/`06-01`/`09-01` pass cross-task consistency, z-order (`ScreenLayer::Hud < Normal < Modal`), and binary fidelity checks; sole defect is `F-06` (`TASK-22-22-01`).
  - **Status & working tree:** Uncommitted Round 1 evidence updates (`docs/evidence/*.md`) and `docs/reviews/REVIEW-FEAT-22.md` remain in the working tree and should be committed before merge. Index counts updated from `38 / 38 / 0 / 0` (`476 / 476 / 0 / 0`) to `39 / 38 / 0 / 1` (`477 / 476 / 0 / 1`).
