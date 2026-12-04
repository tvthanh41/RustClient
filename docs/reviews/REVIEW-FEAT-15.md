# Feature Review: FEAT-15 KUi UI Screens
- **Date:** 2026-12-03
- **Scope:** `crates/jx2-screens` and FEAT-15 seams in `jx2-app`, `jx2-combat`, `jx2-item`, `jx2-protocol`, `jx2-quest`, `jx2-social`, `jx2-ui`, `jx2-vfs`, `jx2-world` (`TASK-15-01`..`TASK-15-24-24`, branch `feat/FEAT-15-ui-screens` at `8fcd028`)
- **Verdict:** Pass with remediation
- **Merge recommendation:** Do not merge to `main` until `F-01`..`F-04` close (`TASK-15-22-07` has been re-homed to `FEAT-16` as `TASK-16-05`).

## Triage
| Finding | Severity | Evidence | Disposition |
| :--- | :--- | :--- | :--- |
| F-01 | High | `crates/jx2-screens/src/main.rs` (`load_world_bootstrap`, `client_data_candidates`); `docs/evidence/kui-legacy-skin-widget-bindings.md` Addendum 2026-12-01 (`\EoPiVIP.ini`); `docs/evidence/skill-data-and-level-resolution.md` (package.ini omits `shiina.pak`, `update.pak`, `settings.pak`, `maps.pak`, `script.pak`) | TASK-15-12-03 |
| F-02 | High | `crates/jx2-screens/src/options.rs` (`bind_legacy_system_menu_widgets`: `ExitToSelGame`), `crates/jx2-screens/src/host.rs` (`handle_system_and_options_actions` `SCRIPT_EXIT_TO_SEL_GAME`, `GameTransportEvent::Disconnected`) | TASK-15-24-25 |
| F-03 | Medium | `crates/jx2-screens/src/host/chat.rs` (`bind_legacy_chat_widgets`: `BtnRoleInfo`/`BtnDaoJu`/`BtnSkill`/`BtnRenWu`/`BtnXiTong` bound with `None`), `crates/jx2-screens/src/host.rs` (`handle_world_ui_scripts`); `docs/evidence/kui-legacy-skin-widget-bindings.md` (`SCR-09`, `0x0c294e41`) | TASK-15-24-26 |
| F-04 | Medium | `crates/jx2-screens/src/host.rs` (`should_hide_party_hud` omits Trade, F5 Skills, F11 Quest Log, and World Map); `docs/evidence/kui-legacy-skin-widget-bindings.md` (`0x69104ac6`, `0xc6f24499`, `0x30cd8627`, `0xbeade0c7` vs `0x0fd376e4`); `crates/jx2-screens/src/host/trade.rs` (`TRADE_PANEL_HASH` `140,56,520x380` vs Party HUD `16,44,216x140`) | TASK-15-24-27 |
| F-05 | Doc/comment-only | `docs/tasks/FEAT-15/Task-15-19-01.md:3` and `Task-15-19-02.md:3` retained `- **Status:** [ ] Planned` despite `[x] Completed` in `INDEX.md` and completed `Done when` logs | Fixed in-review |

**Closure (2026-12-04):** Findings F-01 (`TASK-15-12-03`), F-02 (`TASK-15-24-25`), F-03 (`TASK-15-24-26`), and F-04 (`TASK-15-24-27`) are completed and review-passed; FEAT-15 is cleared for merge to `main`.

## Notes

- **Audit Pass 1 (Coverage):** All 13 priority screen groups (`SCR-01`..`SCR-13`) and their legacy `ui.pak`/`shiina.pak`/`update_c.pak` layouts, `.spr`/`.jpg` rendering, and fallback headless tests are implemented and verified across `TASK-15-01`..`TASK-15-24-24`. The former `TASK-15-22-07` (F5 skill learning confirmation) has been re-homed to `FEAT-16` as [TASK-16-05](../tasks/FEAT-16/Task-16-05.md) (blocked on `TASK-16-01` and `U-4` in `docs/evidence/bag-and-skill-screen-actions.md`), leaving `F-01`..`F-04` as the only open items on `FEAT-15`.
- **Audit Pass 2 (End-to-End Wiring):** `main.rs -> ScreenHost -> DawnUiShell -> GameSession` connects Login, Role Select/Create, GameServer handoff, F3/F4/F5/QuickBar, Minimap/Regional/World Map, F11 Quest Log (`QuestCatalog` anchored to `TODO(FEAT-16-04)` + `U-2`), Chat, Party, Guild, Trade, Stall, Storage, Merchant Shop, System Menu, and Options. Two production wiring seams broke across tasks: `F-01` (`main.rs::load_world_bootstrap` fails when `JX2_DATA_DIR` points at `data/` and hardcodes `package.ini` instead of `EopiVip.ini`) and `F-03` (legacy `KUiPlayerBar` bottom HUD shortcuts for F3/F4/F5/F11/Esc have no scripts).
- **Audit Pass 3 (Cross-Task Consistency):** `GameSession` owns authoritative world/item/quest/social/economy state; `DawnUiShell` owns screen z-order, focus, and modal floor. `F-02` (`ExitToSelGame` disconnects without leaving the world shell) and `F-04` (`should_hide_party_hud` misses Trade/F5/F11/World Map) are cross-task lifecycle/visibility seams.
- **Audit Pass 4 (Binary Fidelity):** `DawnUiShell::handle_with` consumes keys under modal/focused-edit states, protecting F3/F4/F5/F11/P/Tab/G hotkeys; `EopiVip.ini` precedence is implemented for UI PAKs (`open_legacy_sprite_source`) but diverged from `load_world_bootstrap` (`F-01`).
- **Audit Pass 5 (Status Truth):** Fresh verification on `feat/FEAT-15-ui-screens` (`8fcd028`): `cargo fmt --check` exit 0, `cargo clippy --workspace --all-targets -- -D warnings` exit 0, `cargo test --workspace` exit 0 (`1,550 passed, 0 failed, 8 ignored` across `244` suites). All 24 cited evidence files in `docs/evidence/` exist. Zero `TODO(FEAT-15...)` markers in `crates/`. `Task-15-02.md` has 1 unchecked manual interactive GUI smoke box (`cargo run -p jx2-screens`); headless WGPU screenshot gates passed across all 13 screen groups.
