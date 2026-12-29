# Evidence: Host Submodules & Shared UI Helpers

- **Source Artifact(s):** 11 audited files under `crates/jx2-screens/src/host/*.rs` (exact byte sizes, line counts, and full SHA-256 hashes in §1).
- **Baseline Commit:** `79681bd39797fcdd40226f5d02b527ba169f97f0`
- **Date:** 2026-12-29
- **Confidence:** **Observed** (file hashes, line counts, verbatim duplication anchors, caller fan-in counts, `U-24-1` orphan audit); **Derived** (resulting submodule sizes and test ratios); **Recommended** (`host/ui_helpers.rs` interface and split plans).
- **Reproduce:** `Get-ChildItem crates/jx2-screens/src/host/*.rs | ForEach-Object { ... Get-FileHash -Algorithm SHA256 }`; `Select-String -Path crates/jx2-screens/src/host/*.rs -Pattern 'fn (push_text|clipped_rect|find_section_ci|format_copper|topmost_screen_matching|hide_section|reparent_section|set_section_class|set_widget_visible|set_widget_edit)\b|enum PartyHudMenuAction'`.
- **Used by:** `TASK-24-01` through `TASK-24-05`

---

## 1. Audited `host/*.rs` Module Inventory (**Observed**)

| File | Prod | Inline test | Total | Bytes | SHA-256 | Refactor scope |
| :--- | ---: | ---: | ---: | ---: | :--- | :--- |
| `host/skill_screen.rs` | 5,047 *(5,048 cfg)* | 716 *(715 cfg)* | 5,763 | 204,923 | `bd3f1c5ce0d87ec1ffbda618700c936c528a8f6906d490801a0cc60e8217399e` | Folder split (`TASK-24-02`) |
| `host/guild.rs` | 3,429 | 227 | 3,656 | 130,409 | `cf8c4104200d8b74263504055436022ae07a4c1a4dab0a183476a67459977c56` | Folder split (`TASK-24-03`) |
| `host/party.rs` | 2,371 | 213 | 2,584 | 83,796 | `59d264c8be3b300a33f2b74991b8625b28f6617a064fc4429f3c0d69715c51cf` | Folder split (`TASK-24-04`) |
| `host/storage.rs` | 2,068 | 122 | 2,190 | 71,102 | `5d60a59f161cf6882c4abbcce354ee2f29f17c2be147f071b091f0c9f9b14280` | Helper dedup only (`TASK-24-05`) |
| `host/enhance.rs` | 1,882 | 1,316 (41.2%) | 3,198 | 131,254 | `eab186a551b64aae86decaa1575e57fd4c6b13a7142916f38f6b3a439c15feb5` | 42L helper extract (`TASK-24-01`); split excluded |
| `host/chat.rs` | 1,878 | 481 | 2,359 | 84,208 | `cb936de103c5ee9b46f41684f76419cf540ef8979a81066587ae17029b86f4de` | Helper dedup only (`TASK-24-05`) |
| `host/stall.rs` | 1,804 | 0 | 1,804 | 60,607 | `1ddbfec1c918e2a903754940e1d231c74dc593bd9da6c10a312a767635cbdbba` | Helper dedup only (`TASK-24-05`) |
| `host/trade.rs` | 1,735 | 265 | 2,000 | 63,148 | `dc74707705323c8f97906f98186274bba94d1202cbd2106ca2d4ccda1f5df1b5` | Shared helper extract (`TASK-24-01`) |
| `host/shop.rs` | 1,604 | 392 | 1,996 | 70,049 | `e5db3f5e6d1ffeae059850a4ec21c63bd8b1a7b817fb953792abfeb602644b5d` | Helper dedup only (`TASK-24-05`) |
| `host/ib_shop.rs` | 1,415 | 483 | 1,898 | 73,711 | `fc6c13a1d6e6ca547ebeddc52c45f3ca983b8f2179b403e1987326e3400b9035` | Split excluded (`ParityScreenModule`) |
| `host/crafting.rs` | 1,263 | 1,077 (46.0%) | 2,340 | 93,310 | `6456426599f8c8cd00cefcd2d707f9b642fe22c8009f90b32da8ab789eb550b8` | Split excluded (`ParityScreenModule`) |

Inline test burden explains why `enhance.rs` (`1,316 / 3,198 = 41.2%` test) and `crafting.rs` (`1,077 / 2,340 = 46.0%` test) appear large by total line count despite cohesive production bodies.

---

## 2. Verbatim Duplication Census & `host/ui_helpers.rs` Contract (**Observed**)

| Helper | Occurrences | Exact sites (`host/*.rs`) |
| :--- | :---: | :--- |
| `push_text` | `9×` | `chat.rs:676`, `guild.rs:743`, `item_protection.rs:450`, `party.rs:866`, `quest_log.rs:601`, `shop.rs:535`, `stall.rs:511`, `storage.rs:504`, `trade.rs:754` |
| `clipped_rect` | `7×` | `guild.rs:737`, `item_protection.rs:444`, `party.rs:400`, `shop.rs:529`, `stall.rs:489`, `storage.rs:498`, `trade.rs:748` |
| `find_section_ci` | `6×` | `chat.rs:130`, `guild.rs:190`, `mail.rs:89`, `quest_log.rs:188`, `skill_screen.rs:127`, `world_huds.rs:322` |
| `format_copper` (+ variants) | `3×` + `2` | `shop.rs:507`, `storage.rs:457`, `trade.rs:719`; `stall.rs:456` (`format_copper_i32`), `stall.rs:462` (`format_copper_u32`) |
| `topmost_screen_matching` | `2×` | `shop.rs:1334`, `storage.rs:1369` |
| Section helpers | `3` kinds | `hide_section` (`crafting.rs:837`, `enhance.rs:1204`), `reparent_section` (`crafting.rs:850`, `enhance.rs:1217`), `set_section_class` (`enhance.rs:1194`, `pop_large_msg.rs:53`) |
| Widget helpers | dupes | `set_widget_visible` (`party.rs:226`, `trade.rs:140`), `set_widget_edit` (`guild.rs:212`, `mail.rs:165`, `trade.rs:179`) |

High fan-in shared-helper origins:
- `trade.rs:L42–245` (`~204` L): `27+` caller fan-in across `host/*.rs`.
- `enhance.rs:L1140–1181` (`~42` L): `16+` caller fan-in across `host/*.rs`.

**Target `host/ui_helpers.rs` (`~320` L, `TASK-24-01`):**
- Consolidates `push_text`, `clipped_rect`, `find_section_ci`, `format_copper` (plus `i32`/`u32` adapters), `topmost_screen_matching`, `hide_section`, `reparent_section`, `set_section_class`, `set_widget_visible`, `set_widget_edit`, and extracted helpers from `trade.rs:L42–245` and `enhance.rs:L1140–1181`.
- Transitional compatibility shims in `trade.rs` and `enhance.rs`: `pub(crate) use super::ui_helpers::{...};` (removed in `TASK-24-05` after all callers switch directly to `super::ui_helpers::*`).

---

## 3. Folder-Split Symbol Movement Maps (**Derived**, `0` `host.rs` Diff)

### 3.1 `host/skill_screen/` (`TASK-24-02` — 9 prod + `tests.rs`)

`f5_hit.rs` is split out from `f5_panel.rs` so both stay `<= 1,000` L.

| Submodule | Est. lines | Primary contents |
| :--- | ---: | :--- |
| `mod.rs` | ~335 | `SkillUiState`, `BookAppendixUiState`, public entrypoints & re-exports |
| `f5_layout.rs` | ~525 | F5 INI section discovery, tab/row geometry, `find_section_ci` (switched to `ui_helpers`) |
| `f5_panel.rs` | ~980 | F5 skill tree sync, draw, and state projection |
| `f5_hit.rs` | ~545 | F5 hit-testing, click/scroll handling, level picker dispatch |
| `f5_book.rs` | ~730 | Equipped book panel, practice/page sync & draw |
| `book_appendix.rs` | ~455 | `KUiBookAppendix` overlay & appendix attribute rows |
| `quickbar.rs` | ~880 | `KUiQuickBar` expand/lock, drag/drop, slot sync & draw |
| `skill_bar.rs` | ~480 | `KUiSkillBar` & `KUiSkillTree` left/right picker |
| `tooltips.rs` | ~355 | Skill/book hover tooltip builders |
| `tests.rs` | ~720 (test) | Inline tests moved from `skill_screen.rs` |

### 3.2 `host/guild/` (`TASK-24-03` — 6 prod + `tests.rs`)

| Submodule | Est. lines | Primary contents |
| :--- | ---: | :--- |
| `mod.rs` | ~605 | `GuildUiState`, public entrypoints & re-exports |
| `layout.rs` | ~385 | Guild INI section lookup, geometry & edit helpers |
| `sub_overlay.rs` | ~575 | `GuildSubOverlay` (`tongtotem`, sub-windows) |
| `tong_subscreen.rs` | ~210 | Secondary tong sub-screen dispatch |
| `legacy_panel.rs` | ~735 | Legacy PAK-backed `KUiTongManageMain` sync/draw/input |
| `synthetic_panel.rs` | ~960 | Synthetic fallback panel sync/draw/input |
| `tests.rs` | ~230 (test) | Inline tests moved from `guild.rs` |

### 3.3 `host/party/` (`TASK-24-04` — 6 prod + `tests.rs`)

| Submodule | Est. lines | Primary contents |
| :--- | ---: | :--- |
| `mod.rs` | ~235 | `PartyUiState`, public entrypoints & re-exports |
| `layout.rs` | ~215 | Party INI layout & visibility helpers |
| `hud.rs` | ~505 | Party member HUD bars & clicks |
| `panel_legacy.rs` | ~450 | Legacy PAK-backed `KUiTeamManage` |
| `panel_synthetic.rs` | ~870 | Synthetic fallback party panel |
| `hud_menu.rs` | ~175 | Isolates `U-24-1` orphaned `PartyHudMenuAction` + menu fns |
| `tests.rs` | ~215 (test) | Inline tests moved from `party.rs` |

---

## 4. Open Unknowns

- **`U-24-1` (isolated in `host/party/hud_menu.rs`, removal deferred):** `158` L in `host/party.rs:L2214–2371` (`open_party_hud_menu`, `party_hud_menu_items`, `party_hud_menu_rects`, `draw_party_hud_menu_overlay`, `handle_party_hud_menu_click`) plus `PartyHudMenuAction` (`L299`) have **0 production callers** and **1 inline test** (`party_hud_menu_opens_draws_and_dispatches_leader_actions`, `L2388`). Whether to wire into the party HUD or delete is deferred; `TASK-24-04` isolates it in `hud_menu.rs` without changing behavior.

---

## 5. Integration Test Target Mappings (`crates/jx2-screens/tests/`)

| Module | Representative test targets |
| :--- | :--- |
| `host/skill_screen` | `skill_screen_tests.rs` (4,108 L — oversized, not split here), `f5_*`, `quickbar_*`, `book_appendix_*` |
| `host/guild` | `guild_*`, `tong_*`, `parity_social_*` |
| `host/party` | `party_*`, `team_*`, `player_interact_*` |
| `host/ui_helpers` (via `trade`/`enhance`/`chat`/`stall`/`shop`/`storage`) | `trade_*`, `enhance_*`, `chat_*`, `stall_*`, `shop_*`, `storage_*`, `crafting_*` |

---

## Addendum 2026-12-29 — TASK-24-05 Non-Verbatim Local Helper Disposition

### Decision (TASK-24-05)
During `TASK-24-05` Step 3 / `Done when` sweep #3, four local helper functions in `crates/jx2-screens/src/host/` were found to differ in signature or behavior from canonical `host/ui_helpers.rs`:
1. `host/item_protection.rs:444` `clipped_rect(root, panel_clip, geom: (i32, i32, i32, i32))` — identical math to `ui_helpers::clipped_rect`, differing only by tuple argument vs 4 scalars.
2. `host/item_protection.rs:450` `push_text(..., &str, ..., h_align: u8)` — passes `h_align` (`0` or `1`) into `UiTextCmd` vs canonical `h_align: 0`.
3. `host/quest_log.rs:595` `push_text(..., multiline: bool)` — sets `multiline` on `UiTextCmd` vs canonical `multiline: false`.
4. `host/mail.rs:160` `set_widget_edit(..., numeric: bool)` — sets `"Type"="1"` for numeric fields without clearing `HIDDEN` or reflowing vs canonical `"Password"="1"` + unhide/reflow.
5. `host/meridian.rs:157` `pub(crate) fn push_overlay_text(...)` — sets `row_space: 0` (sole caller at `meridian.rs:920`) vs canonical `row_space: 2`.

**Chosen option:** Keep 100% behavior preservation (per `FEAT-24` §1/§5 and `TASK-24-05` `STOP` #1 / `Do NOT touch`) without widening `host/ui_helpers.rs`:
- Unpack `item_protection.rs` `clipped_rect` tuple call sites (`geom.0, geom.1, geom.2, geom.3`) and import canonical `ui_helpers::clipped_rect` directly.
- Rename the four behavior-differing local helpers in place so they remain local with distinct non-colliding names (`push_aligned_text` in `item_protection.rs`, `push_multiline_text` in `quest_log.rs`, `set_mail_widget_edit` in `mail.rs`, and `push_meridian_overlay_text` in `meridian.rs`).

**Alternatives considered:**
- Replace the four differing helpers with `ui_helpers.rs` functions: rejected because it would alter text alignment, multiline wrapping, numeric `"Type"="1"` input behavior, or overlay row spacing, violating `STOP` #1 and `Do NOT touch`.
- Leave local `fn push_text` / `fn set_widget_edit` / `fn push_overlay_text` untouched and waive `Done when` sweep #3: rejected because renaming local helpers achieves zero behavior change while satisfying the `Done when` sweep (`ui_helpers.rs` is the sole definition of those canonical names) without modifying `ui_helpers.rs`.

**Rationale:** Local renames and tuple unpacking are strictly mechanical, zero-behavior-change edits that preserve every existing call site's runtime semantics and keep `host/ui_helpers.rs` untouched (`TASK-24-01` boundary).
