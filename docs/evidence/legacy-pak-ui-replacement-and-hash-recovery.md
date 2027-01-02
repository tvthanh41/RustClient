# Evidence: Legacy PAK UI Replacement & `U-GAP-3` Hash Recovery

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; all `15` `data/*.pak` archives (`124,422` unique hashes; loose `ui/` absent); workspace HEAD `04f904f` on `feat/FEAT-23-full-legacy-parity` (zero Rust drift from `5d01fb7`)
- **Date:** 2026-12-16
- **Confidence:** observed (15-PAK hash verification + `z_unpacked.exe` GBK path string scan + RTTI/vtable census + `crates/jx2-screens` source audit); derived (per-module seam partition and activity priority tiering)
- **Reproduce:**
  - `U-GAP-3` hash recovery: compute `g_FileNameHash` (`jx2_vfs::hash_bytes`) on exact GBK `\ui\第三版\*.ini` path strings from `z_unpacked.exe` and look up each hash across all `15` `data/*.pak` archives and the loose `ui/` directory.
  - RE Rule 8 double-negation: confirm exact GBK path literals in `z_unpacked.exe` (ASCII + UTF-16LE + GBK scan), verify their computed `g_FileNameHash`, and confirm `0` matches across all `15` shipped PAKs (`124,422` entries) and loose `ui/`.
  - RTTI/vtable anchors: inspect `.\?AVKUi*@@` type descriptors and vtables in `z_unpacked.exe` (e.g., `KUiFollowInfo` `vt=0x0088c434`, `KUiCountDown` `vt=0x0088c7a4`, `KUiHelper` `vt=0x0088d74c`, `KUiHelper2` `vt=0x0089574c`, `KUiTrusteeship` `vt=0x00892e04`, `KUiCdkeyActivity` `vt=0x008902d8`).
  - Source scan: inspect `crates/jx2-screens/src/host/{alerts,arena,battlefield,bounty,collection,crafting,enhance,friends,help,ib_shop,left_pearl,mail,meridian,parade_item}.rs`, `crates/jx2-screens/src/npc_dialog_panel.rs`, and `crates/jx2-screens/src/equip_shop_panel.rs`.
- **Used by:** R-05A, TASK-15-34-01, TASK-15-34-02, TASK-15-34-03, TASK-15-35-01, TASK-15-35-02, TASK-15-35-03, TASK-15-36-01, TASK-15-36-02, TASK-15-36-03, TASK-15-36-04, TASK-15-36-05, TASK-15-37-01, TASK-15-37-02, TASK-15-37-03

---

## 1. `U-GAP-3` Complete Hash Recovery & Double-Negation Audit

### 1.1 Fabricated Hashes Recovered to Real Shipped PAK INIs (`7/7` Resolved)

| Source Constant | Fabricated Hash | Recovered Hash | Legacy GBK Path | Archive | Legacy Class (`vt`) | Owning Task |
| :--- | :---: | :---: | :--- | :--- | :--- | :--- |
| `alerts.rs:22` `LEGACY_CARRY_ALERT_HASH` | `0x710a_3301` | `0x2be1_a9ab` | `\ui\第三版\负重警报.ini` | `ui.pak` | `KUiCarryAlert` | `TASK-15-29` (`R-02`) |
| `alerts.rs:23` `LEGACY_EQUIP_REPAIR_ALERT_HASH` | `0x710a_3302` | `0xc406_d7c3` | `\ui\第三版\修理警报.ini` | `ui.pak` | `KUiEquipmentRepairAlert` | `TASK-15-29` (`R-02`) |
| `alerts.rs:24` `LEGACY_FOLLOW_INFO_HASH` | `0x710a_3303` | `0x9910_4a54` | `\ui\第三版\提示3.ini` | `shiina.pak` | `KUiFollowInfo` (`vt=0x0088c434`) | `TASK-15-34` |
| `alerts.rs:25` `LEGACY_COUNTDOWN_HASH` | `0x710a_3304` | `0x9d31_33c1` | `\ui\第三版\倒计时.ini` | `ui.pak` | `KUiCountDown` (`vt=0x0088c7a4`) | `TASK-15-34` |
| `help.rs:20` `LEGACY_HELPER_HASH` | `0x5d92_10a1` | `0xba19_49a7` | `\ui\第三版\简单帮助界面.ini` | `ui.pak` | `KUiHelper` (`vt=0x0088d74c`) | `TASK-15-34` |
| `help.rs:21` `LEGACY_HELPER2_HASH` | `0x5d92_10a2` | `0xf8f5_17a8` | `\ui\第三版\详细帮助界面.ini` | `ui.pak` | `KUiHelper2` (`vt=0x0089574c`) | `TASK-15-34` |
| `help.rs:22` `LEGACY_TRUSTEESHIP_HASH` | `0x6b21_4401` | `0x97e4_70c1` | `\ui\第三版\离线托管.ini` | `ui.pak` | `KUiTrusteeship` (`vt=0x00892e04`) | `TASK-15-34` |

**Bonus recovered sibling layouts:**

| Constant / Use | Hash | Legacy GBK Path | Archive | Legacy Class (`vt`) | Owning Task |
| :--- | :---: | :--- | :--- | :--- | :--- |
| `alerts.rs` `LEGACY_FOLLOW_INFO2_HASH` | `0xd89b_d846` | `\ui\第三版\提示2小.ini` | `shiina.pak` | `KUiFollowInfo2` | `TASK-15-34` |
| `alerts.rs` `LEGACY_FOLLOW_INFO_REPAIR_HASH` | `0xc772_07d1` | `\ui\第三版\修理提示.ini` | `shiina.pak` | `KUiFollowInfoRepair` | `TASK-15-34` |
| `help.rs` `LEGACY_CDKEY_ACTIVITY_HASH` | `0x7cb7_808d` | `\ui\第三版\cdkey.ini` | `ui.pak` | `KUiCdkeyActivity` (`vt=0x008902d8`) | `TASK-15-34` |

`KUiCountDown` `0x9d31_33c1` was already declared as `LEGACY_COUNTDOWN_DIALOG_HASH` in `npc_dialog_panel.rs:29`, duplicating the fabricated `0x710a_3304` in `alerts.rs`.

### 1.2 Absent Hashes Confirmed Genuinely Absent from All 15 Shipped PAKs (`8/8` Double-Negation)

Verified via RE Rule 8 double-negation (exact GBK path strings in `z_unpacked.exe` + computed `g_FileNameHash` + scan of all `15` `data/*.pak` archives and loose `ui/`):

| Source Constant | Hash | Legacy GBK Path | Status | Owning Task |
| :--- | :---: | :--- | :---: | :--- |
| `arena.rs:28` `LEGACY_NVN_HALL_HASH` | `0x0ac7_fe49` | `\ui\第三版\nvnhall.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `arena.rs:29` `LEGACY_NVN_CREATE_ROOM_HASH` | `0x90c7_9dbc` | `\ui\第三版\nvncreateroom.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `arena.rs:30` `LEGACY_NVN_INPUT_ROOM_HASH` | `0x49f4_c93f` | `\ui\第三版\nvninputroom.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `arena.rs:31` `LEGACY_NVN_ROOM_HASH` | `0x8866_39f0` | `\ui\第三版\nvnroom.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| bonus NVN list INI | `0x67fe_82c4` | `\ui\第三版\nvnroomlist.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `bounty.rs:24` `LEGACY_KILLER_ALL_TASK_HASH` | `0x347a_d87a` | `\ui\第三版\通缉接收任务主界面.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `bounty.rs:25` `LEGACY_KILLER_CREATE_TASK_HASH` | `0x83b1_ce10` | `\ui\第三版\通缉创建任务编辑框.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `bounty.rs:26` `LEGACY_KILLER_OWN_TASK_HASH` | `0x3b32_1436` | `\ui\第三版\通缉查看任务编辑框.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |
| `bounty.rs:31` `LEGACY_DICE_WEAVE_BINGO_HASH` | `0xc887_4358` | `\ui\第三版\动感色子老虎机.ini` | `ABSENT` | `TASK-15-37` (minimal fallback retained) |

---

## 2. 14-Module Synthetic Overlay & Seam Inventory

All `14` `ParityScreenModule` implementations in `crates/jx2-screens/src/host/` unconditionally call `prepend_panel_background` / `prepend_panel_and_edit_backgrounds` / `append_solid_box` / `push_overlay_text` in `draw_screen_overlay`, obscuring PAK widgets and bypassing native controls. `alerts.rs` and `help.rs` never implement `load_layouts()` at all.

| Module (`crates/jx2-screens/src/host/`) | PAK Hash Status | Synthetic Overlay / Defect Anchors | Seam / Ownership Split |
| :--- | :--- | :--- | :--- |
| `alerts.rs` | `0x710a_3301..04` fabricated; real `0x2be1_a9ab`, `0xc406_d7c3`, `0x9910_4a54` (`+0xd89b_d846`, `0xc772_07d1`), `0x9d31_33c1` | No `load_layouts()`; `ALERTS_PANEL_INI` (`0x4A58_3732`); `draw_screen_overlay` (`442-545`) paints `prepend_panel_background` + `push_overlay_text` | Carry/Repair HUDs -> `TASK-15-29` (`R-02`); countdown state -> `TASK-15-32` (`R-03`); FollowInfo/CountDown real PAK + `load_layouts()` -> `TASK-15-34` |
| `help.rs` | `0x5d92_10a1`, `0x5d92_10a2`, `0x6b21_4401` fabricated; real `0xba19_49a7`, `0xf8f5_17a8`, `0x97e4_70c1`, `+0x7cb7_808d` | No `load_layouts()`; `HELP_PANEL_INI` (`0x4A58_3731`); `draw_screen_overlay` (`366-455`) paints `prepend_panel_and_edit_backgrounds` + 4 hardcoded `HELP_TOPICS` | `BntJiaoHu10`/Options `BtnHelp` swallow at `host.rs:10959` -> `TASK-15-27`/`TASK-15-33`; real PAK layouts + `load_layouts()` -> `TASK-15-34` |
| `parade_item.rs` | `0x6900_0935` (`\ui\第三版\看对方玩家装备.ini`) | `draw_screen_overlay` (`289-370`) paints `prepend_panel_background` + `append_solid_box` + `push_overlay_text`; never renders `ROOM_PARADE_EQUIP` slot icons/tooltips | `selected_entity()` fix (`79-84`) -> `TASK-15-27`; overlay removal + equip icons/tooltips on `WndObjectBox` -> `TASK-15-35`; 3D preview (`RoleImg`) -> `R-15B` |
| `friends.rs` | `0x701d_2957` (`\ui\第三版\好友界面.ini`) | `draw_screen_overlay` (`600-739`) paints `prepend_panel_background` + `append_solid_box` + `push_overlay_text` over `MemberList` | Native `MemberList`/scroll/tree controls -> `TASK-15-35`; `S2C 0x3e`/`C2S 0x72` wire -> `R-12A` |
| `mail.rs` | `0xde6a_8fb0`, `0x4e33_16fa`, `0x8815_6f48`, `0xe996_ef01`, `0x04fe_6191` | Opens only `POST_OFFICE_FRAME`, never mounts `InBox`/`OutBox`/`MailList`/`Mail`; `draw_screen_overlay` (`480-638`) overlay; `0` compose `WndEdit` boxes; `set_compose_draft` gated `#[cfg(test)]` (`92-114`) | Mount sub-layouts + real `WndEdit` compose fields + remove `#[cfg(test)]` gate -> `TASK-15-35`; `S2C 0xa6` -> `R-12A` |
| `crafting.rs` | 6 real hashes (`0x082c_4d08`, `0x0d8e_fa20`, `0xd034_c259`, `0x2af9_7e06`, `0xc992_b1b5`, `0x7f02_2fda`) | `crafting.rs:206` `ActiveCraftScreen::BaguaCompose => (BAGUA_COMPOSE_PANEL_HASH, BAGUA_COMPOSE_PANEL_HASH)` passes synthetic hash twice, never opening `LEGACY_BAGUA_COMPOSE_ENH_HASH` (`0x14f2_0c20`, `\ui\第三版\八卦-合成.ini`); `draw_screen_overlay` (`532-624`) paints `prepend_panel_background` + `append_solid_box` + `push_overlay_text` | Fix `BaguaCompose` to open `0x14f2_0c20` + remove overlay + bind native PAK widgets -> `TASK-15-36`; recipe/gather tables -> `R-08A` |
| `enhance.rs` | 9 real hashes (`0x7148_31e1`, `0x45e0_ac01`, `0xd062_61fd`, `0x14f2_0c20`, `0x879f_478f`, `0x8505_556f`, `0x5306_c99a`, `0xaee1_f46d`, `0xb9cd_b1a2`) | `draw_screen_overlay` (`813-954`) paints `prepend_panel_background` + `append_solid_box` + `push_overlay_text`; no native item drag-drop slots | Remove overlay + bind native PAK lists/grids/slots -> `TASK-15-36`; 32 unwired tables -> `R-07` |
| `collection.rs` | 3 real hashes (`0xb223_21f7`, `0xb639_38da`, `0x2634_656e`) | Composed layout loaded, but `draw_screen_overlay` (`865-974`) paints `prepend_panel_background` + `append_solid_box` + synthetic `< Prev`/`Next >`/`Collect (0x64)` boxes (`957-973`) | Remove overlay + synthetic boxes + bind native PAK list/grid/buttons -> `TASK-15-36`; collection S2C -> `R-11` |
| `left_pearl.rs` | 3 real hashes (`0xe1bf_0ad9`, `0x2b54_2c79`, `0x17b7_46ac`) | Loads `LEGACY_LEFT_PEARL_FILTER_HASH` (`0x17b7_46ac`, `\ui\第三版\c沧海遗珠背包筛选器.ini`) in `load_layouts` but never opens it; `draw_screen_overlay` (`398-505`) overlay | Open `0x17b7_46ac` + remove overlay + bind native bag/filter widgets -> `TASK-15-36`; pearl catalog -> `R-11` |
| `meridian.rs` | `0xe044_acb4` (`\ui\第三版\经脉界面.ini`) | `draw_screen_overlay` (`778-935`) paints `prepend_panel_background` + `append_solid_box` + `push_overlay_text` (incl. F3 pet bar `787-830`); no acupoint node graph | Remove overlay + bind native PAK acupoint widgets -> `TASK-15-36`; meridian C2S/S2C -> `R-11` |
| `arena.rs` | 14 present PAK INIs; 4 absent NVN INIs (`0x0ac7_fe49`, `0x90c7_9dbc`, `0x49f4_c93f`, `0x8866_39f0`) | `bind_arena_widgets` (`203-243`) creates synthetic fallback buttons; `draw_screen_overlay` (`528-578`) paints `prepend_panel_background` + `push_overlay_text` | Remove overlays/fallback buttons on 14 present INIs; retain minimal fallback only for 4 absent NVN INIs -> `TASK-15-37`; `C2S 0x68` -> `R-06B` |
| `battlefield.rs` | 5 present PAK INIs (`0x9e10_4c32`, `0xb549_79da`, `0xfa9f_9d33`, `0x7866_f90c`, `0x4740_1c31`) | `bind_battlefield_widgets` (`179-214`) synthetic fallback buttons; `draw_screen_overlay` (`530-604`) paints `prepend_panel_background` + `push_overlay_text` | Remove overlays/fallback buttons + bind native PAK lists -> `TASK-15-37` |
| `bounty.rs` | 4 present PAK INIs; 4 absent Killer/Dice INIs (`0x347a_d87a`, `0x83b1_ce10`, `0x3b32_1436`, `0xc887_4358`) | `bind_bounty_widgets` (`176-217`) synthetic fallback buttons; `draw_screen_overlay` (`505-553`) paints `prepend_panel_background` + `push_overlay_text` | Remove overlays/fallback buttons on 4 present INIs; retain minimal fallback only for 4 absent Killer/Dice INIs -> `TASK-15-37`; `C2S 0x6a`/`0x52` -> `R-06B` |
| `ib_shop.rs` | 5 real hashes (`0x17d5_67eb` opened instead of `0x7049_267f`; `0xe5a4_fab7`, `0xe497_f5d8` never opened) | `draw_screen_overlay` (`527-615`) synthetic overlay; standalone `IB_OTHER_TYPE` instead of `IB_FRAME` | Already tasked `TASK-15-26` (`R-01`) |

### 2.1 Bonus Finding — Synthetic Fallback Hash Collision (`0x4A58_352B`)

- `crates/jx2-screens/src/npc_dialog_panel.rs:21`: `pub const COUNTDOWN_DIALOG_HASH: u32 = 0x4A58_352B;`
- `crates/jx2-screens/src/equip_shop_panel.rs:18`: `pub const EQUIP_SHOP_PANEL_HASH: u32 = 0x4A58_352B;`
- Both synthetic fallback layouts collide on the same hash `0x4A58_352B`, causing cross-screen ownership/hit-test ambiguity if both fallback layouts are loaded. `TASK-15-34` re-homes `COUNTDOWN_DIALOG_HASH` to non-colliding `0x4A58_352C` and wires the real `LEGACY_COUNTDOWN_DIALOG_HASH` (`0x9d31_33c1`).

---

## 3. Claim 5 — Unimplemented Activity / System `KUi*` Census (`31` Classes)

Audited against `z_unpacked.exe` RTTI (`.\?AVKUi*@@`) and all `15` shipped PAKs. Hashes listed below are the recovered 32-bit hashes from this pass; `—` marks RTTI-confirmed classes whose layout hash was not separately itemized in this 31-class pass (tracked by domain owner).

| # | `KUi*` Class | RTTI / vtable | `.ini` Path | 32-bit Hash | PAK Archive / Status | Tier | Domain Owner |
| ---: | :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| 1 | `KUiCharmFrame` | RTTI confirmed | — | `0xddac_3226` | `ui.pak` (present) | P1 | `R-11` |
| 2 | `KUiCharmMain` | RTTI confirmed | — | `0x9a13_82f9` | `ui.pak` (present) | P1 | `R-11` |
| 3 | `KUiCharmPage` | RTTI confirmed | — | `0x6890_f23a` | `ui.pak` (present) | P1 | `R-11` |
| 4 | `KUiCharmRank` | RTTI confirmed | — | — | RTTI confirmed (Charm family) | P1 | `R-11` |
| 5 | `KUiYunBiao` | RTTI confirmed | — | `0xd01a_279c` | `ui.pak` (present) | P1 | `R-13` |
| 6 | `KUiLargeMsg` | RTTI confirmed | — | `0x75dd_6f86` | `ui.pak` (present) | P2 | `R-13` |
| 7 | `KUiPopFrame` | RTTI confirmed | — | `0x3c63_d8e0` | `ui.pak` (present) | P2 | `R-13` |
| 8 | `KUiPopPage` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 9 | `KUiStateChess` | RTTI confirmed | — | `0x3fe8_b771` | `ui.pak` (present) | P1 | `R-13` |
| 10 | `KUiMessageBox` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 11 | `KUiInformation2` | RTTI confirmed | `\ui\第三版\提示2.ini` | `0x9e4a_9744` | `ui.pak` (present) | P1 | `R-13` |
| 12 | `KUiMidDlgMsgWnd` | RTTI confirmed | `\ui\第三版\提示2小.ini` | `0xd89b_d846` | `shiina.pak` (present) | P1 | `R-13` |
| 13 | `KUiFloatMsgWnd` | RTTI confirmed | — | `0xc754_fae4` | `ui.pak` (present) | P2 | `R-13` |
| 14 | `KUiInformationTimeCount` | RTTI confirmed | — | `0x9bfd_2164`, `0x874e_3551` | `ui.pak` (present) | P2 | `R-13` |
| 15 | `KUiTimeGuage` | RTTI confirmed | `\ui\第三版\提示.ini` | `0x6c93_2e86` | `ui.pak` (present) | P2 | `R-13` |
| 16 | `KUiInteractiveBox` | RTTI confirmed | — | `0xce71_3405`, `0x5a8f_1093` | `ui.pak` (present) | P1 | `R-13` |
| 17 | `KUiFollowCountDown` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 18 | `KUiStrengthRank` | RTTI confirmed | — | `0xeee4_eec9`, `0xc815_a842` | `ui.pak` (present) | P2 | `R-11` |
| 19 | `KUiFaceSelector` | RTTI confirmed | — | `0xd210_026c`, `0x02a3_9b43` | `ui.pak` (present) | P2 | `R-11` |
| 20 | `KUiCdkeyActivity` | `vt=0x008902d8` | `\ui\第三版\cdkey.ini` | `0x7cb7_808d` | `ui.pak` (present) | P1 | `TASK-15-34` |
| 21 | `KUiFyjh` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-11` |
| 22 | `KUiOtherPlane` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-11` |
| 23 | `KUiRegAward` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 24 | `KUiRegDialog` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 25 | `KUi3EElf` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-15A` |
| 26 | `KUiSprElf` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-15B` |
| 27 | `KUiMissionAward` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-13` |
| 28 | `KUiLuckyBox` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-08A` |
| 29 | `KUiWorldmapButton` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-14` |
| 30 | `KUiFlashButton` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-14` |
| 31 | `KUiAnchor` | RTTI confirmed | — | — | RTTI confirmed | P2 | `R-10` |

**Census notes:** `KUiCharm*` (4 classes) map to `R-11`; `KUiYunBiao` and `KUiLargeMsg` map to `R-13`; `KUiCdkeyActivity` (`0x7cb7_808d`, `\ui\第三版\cdkey.ini`, `vt=0x008902d8`) is consumed by `TASK-15-34`'s `help.rs` replacement; all other activity/system classes are scheduled under their domain owners (`R-11`, `R-13`, `R-15A/B`, `R-08A`, `R-14`, `R-10`) rather than duplicate `FEAT-15` overlay tasks.


## 2026-12-28 TASK-15-34-03 Help test fixtures

The disk-only help fixture returned `None` from `WorldSimulation::new` even with both UI archives installed. The tests now mount `update_c.pak` and `NPC_FIXTURE_ARCHIVE_PRECEDENCE` as in `options_stage2_wiring`. Keeping the early return would silently skip packet and widget assertions.

A `git grep -inE '0x4A58_3731|0x5d92_10a2' -- crates` sweep identified two additional isolated loaders. The F4 and interactive bar click tests now register the shipped simple and detailed layouts respectively and assert the specific destination hash. Loading just those documents preserves the tests' isolated UI stacks. Entering a full world would introduce unrelated HUDs into their hit tests. Normalization is verified in `host::help` and production loading in `system_huds_parity_tests`.

Only trusteeship has a status destination (`txtSomeInfo`) in these bindings. Retaining the old shared overlay messages would display a submitted activation code in trusteeship when switching panels. Keep `status_line` scoped to trusteeship, preserve CD-key packet behavior, and omit the old overlay feedback instead of inventing a CD-key status widget.

## Addendum (2027-01-01 — Task Review)

Correction to §3 #9 (`KUiStateChess`). **Confidence:** observed (`z_unpacked.exe` disassembly + `jx2_vfs::hash_bytes` check against shipped PAKs).

- `0x3fe8_b771` (`ui.pak`, 2,614 B) is an unrelated rich-text UI INI (`"Ta là nội dung chính"`, `<embedpic>`), **not** `KUiStateChess` (confirmed by `crates/jx2-ui/tests/real_ui_pak_tests.rs:148-187`, `widgets_real_tests.rs:217-245`, `shell_tests.rs:25`, and `crates/jx2-text/tests/tcvn3_tests.rs:232`).
- Disassembly of `KUiStateChess::Initialize` (`z_unpacked.exe 0x006a2fc0..0x006a3065`) appends `0x00890b78` (`山河社稷图.ini`, GBK); exact hash of `\ui\第三版\山河社稷图.ini` is **`0x6135_72f2`** (present in `ui.pak` 13,632 B and `update_c.pak` 13,673 B).
- `KUiStateChess::LoadScheme` (`0x006a2d10..0x006a2e60`) initializes `ImgMain`, `ChessDaily` (`KWndChessBoard`), `BtnClose`, and `[Settings]` (`MsgPrize`, `Msg_%d`).
- `KWndChessBoard::Init` (`0x00762fad..0x00763140`) delegates to `KWndImage::Init` (`0x00690ed0`) and composes child widgets (`ImgBoard`, `WndChessInfo`, `BgInfo`, `ImgPiece`, `BtnDice`, `MdlDice`, `TxtRound`, `TxtTipMsg`, `TxtTipPrize`, `TxtPrizeExp`, `TxtBagCout`, `TxtPrizeEx`, `TxtPrizeCountEx`).
- **Used by:** [R-21](../tasks/RESEARCH/R-21.md), [R-21B](../tasks/RESEARCH/R-21B.md)

## Addendum (2027-01-02 — R-21B)

Corrections to §3 #9, #13, #14, #15, and #18 (`z_unpacked.exe` SHA-256 `83ba1862…`, `HEAD e42c8f5b`). **Confidence:** `observed`.

- **§3 #9 (`KUiStateChess`):** Confirmed `\ui\第三版\山河社稷图.ini` (`0x6135_72F2`); opened by `Open("chess")` (`0x008FBBA0[0x3A]`, `0x0064BDD3`) and `KUiInteractiveBar` `BntStateChess` (`0x00674DE5`); protocol fully resolved (`C2S 0x26/0x54..0x5F,0x65`, `S2C 0x9F`, `S2C 0x32/0x49..0x4B`).
- **§3 #13 (`KUiFloatMsgWnd`):** Path confirmed as `\ui\第三版\漂浮消息.ini` (`0xC754_FAE4`, `0x00651518`); triggered via `GDCNI 0x28` (`nParam == 3`, `S2C 0x42` IDs `1500..=1598`).
- **§3 #14 (`KUiInformationTimeCount`):** Loads **only** `\ui\第三版\提示4.ini` (`0x9BFD_2164`, `0x00655D84`, `update_c.pak` / `shiina.pak`; absent from `ui.pak`), NOT `0x874E_3551`. Triggered exclusively by `KUiSys` 15 s logout countdown (`C2S 0x26/0x1B` start, `0x1C` cancel).
- **§3 #15 (`KUiTimeGuage`):** Loads `\ui\第三版\时间进度提示.ini` (`0x874E_3551`, `0x00656150`, `vt 0x0088C9B4`, singleton `0x00BAC5B4`), **not** `\ui\第三版\提示.ini` (`0x6C93_2E86`).
- **§3 #18 (`KUiStrengthRank`):** Loads `\ui\第三版\排名.ini` (`0xEEE4_EEC9`, `0x006F28A4`) and `\ui\排名ID.ini` (`0xC815_A842`, `0x006F1FCC`, `update_c.pak`); toggled directly by `KUiRoleStatus::BtnRank` (`0x0067FB9E`); wired via `C2S 0x47`, `S2C 0x61`, `S2C 0x32/0x24`.
- **Used by:** [R-21B](../tasks/RESEARCH/R-21B.md), [TASK-05-24](../tasks/FEAT-05/Task-05-24.md), [TASK-18-13](../tasks/FEAT-18/Task-18-13.md), [TASK-15-55](../tasks/FEAT-15/Task-15-55.md), [TASK-15-56](../tasks/FEAT-15/Task-15-56.md), [TASK-15-57](../tasks/FEAT-15/Task-15-57.md), [TASK-15-58](../tasks/FEAT-15/Task-15-58.md)
