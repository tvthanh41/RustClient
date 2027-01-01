# Evidence: UI Element Parity — Character (F3), Inventory (F4), Skills (F5) & Item Tooltips

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`EopiVip.ini` mount order); workspace `HEAD 0a38f025`
- **Date:** 2026-12-31
- **Confidence:** observed (headless WGPU renders of F3/F4/F5 via `render_f3_f4_f5_demo`, `f3_character_sheet_tests` 7/7 passing, direct PAK INI inspection, Rust source inspection)
- **Reproduce:**
  - `cargo test -p jx2-ui --test render_f3_f4_f5_demo -- --nocapture` (`4 passed, 0 failed`: F3 `0x3c652479` `420×490`, `quads=22, texts=5, batches=7, vertices=708`; F4 `0x2b542c79` `510×480`, `quads=22, texts=4, batches=8, vertices=372`; F5 `0x0a535919` `420×490`, `quads=24, texts=0, batches=1, vertices=144`; F3+F4 combined `1024×768`, `quads=284, texts=9, batches=14, vertices=2,520`)
  - `cargo test -p jx2-screens --test f3_character_sheet_tests -- --nocapture` (`7 passed, 0 failed`)
- **Used by:** `TASK-15-50-02`

## 1. Element Inventory (`17` rows: `15 MATCH`, `1 MISMATCH`, `0 MISSING`, `1 NOT_VERIFIED`)

| ElementID | Screen | Rust source | Legacy source | Status |
| :--- | :--- | :--- | :--- | :--- |
| `UI-CHR-01` | F3 Character Frame (`KUiPlayerInfoFrame`) | `crates/jx2-screens/src/host/world_huds.rs`, `crates/jx2-ui/src/item_screen/` | `\ui\第三版\角色属性界面框架.ini` (`0x7a35dec6`, `ui.pak`) | `MATCH` |
| `UI-CHR-02` | F3 Tab 0 Equipment & Attributes (`KUiEquip`) | `crates/jx2-screens/src/host/f3_character.rs`, `crates/jx2-ui/src/item_screen/` | `\ui\第三版\装备属性.ini` (`0x3c652479`, `ui.pak`) | `MATCH` |
| `UI-CHR-03` | F3 Tab 1 Character Details & Reborn (`KUiPlayerInfoPad`) | `crates/jx2-screens/src/host/f3_character.rs` | `\ui\第三版\角色属性界面_角色信息.ini` (`0xc75537f6`, `ui.pak`) | `MATCH` |
| `UI-CHR-04` | F3 Tab 2 Pet Roster & 3D Pet View (`KUiPetInfoPad`) | `crates/jx2-screens/src/host/f3_character.rs`, `crates/jx2-screens/src/role_preview.rs` | `\ui\第三版\角色属性界面_跟宠.ini` (`0x8c1b9a5e`, `ui.pak`) | `MATCH` |
| `UI-CHR-05` | F3 Tab 3 Master/Prentice (`KUiMasterPrenticePad`) | `crates/jx2-screens/src/host/f3_character.rs` | `\ui\第三版\角色属性界面_师徒.ini` (`0xe88e6ea9`, `ui.pak`) | `MATCH` |
| `UI-CHR-06` | F3 Tab 4 Marriage (`KUiMarriageInfo`) | `crates/jx2-screens/src/host/f3_character.rs` | `\ui\第三版\角色属性界面_婚姻.ini` (`0x7da8d02b`, `ui.pak`) | `MATCH` |
| `UI-CHR-07` | F3 3D Paperdoll (`KWndNpcView`) & Pet Preview | `crates/jx2-screens/src/role_preview.rs`, `crates/jx2-screens/src/host/f3_character.rs` | `z_unpacked.exe` `KWndNpcView`, `\ui\common\role_resource.ini` (`0x9080eb56`) | `MATCH` |
| `UI-CHR-08` | F4 Inventory & Item Protection (`KUiItem` / `KUiItemLockOp`) | `crates/jx2-screens/src/host/item_protection.rs:521`, `crates/jx2-ui/src/item_screen/binding.rs:806` | `\ui\第三版\物品栏.ini` (`0x4b7593bb`), `\ui\第三版\物品锁操作界面.ini` (`0xb0809fc5`) | `MISMATCH` |
| `UI-CHR-09` | F4 Extended Bag (`KUiExBag`) | `crates/jx2-ui/src/item_screen/`, `crates/jx2-screens/src/host/world_huds.rs` | `\ui\第三版\扩展包.ini` (`0x0fd2045a`, `ui.pak`) | `MATCH` |
| `UI-CHR-10` | F4 Bag Sort Prompt (`KUiInformation`) | `crates/jx2-screens/src/host/item_protection.rs` | `\ui\第三版\提示.ini` (`0x6c932e86`, `ui.pak`) | `MATCH` |
| `UI-CHR-11` | F5 Skill Frame (`KUiSkillFrame`) | `crates/jx2-screens/src/host/skill_screen/` | `\ui\第三版\技能界面框架.ini` (`0xc6f24499`, `ui.pak`) | `MATCH` |
| `UI-CHR-12` | F5 Tab 0 Fight Skills — 22 Route Trees (`KUiFightSkill`) | `crates/jx2-screens/src/host/skill_screen/` | `22` route INIs in `ui.pak` (e.g. `0x0a535919`) | `MATCH` |
| `UI-CHR-13` | F5 Tab 1 Life Skills (`KUiLiveSkill`) | `crates/jx2-screens/src/host/skill_screen/`, `crates/jx2-screens/src/host/crafting.rs` | `\ui\第三版\生活技能.ini` (`0x2af97e06`, `ui.pak`) | `MATCH` |
| `UI-CHR-14` | F5 Tab 2 Martial Book & SubBook (`KUiBook` / `KUiSubBook`) | `crates/jx2-screens/src/host/skill_screen/` | `\ui\第三版\秘籍.ini` (`0xe6150d9f`, `ui.pak`) | `MATCH` |
| `UI-CHR-15` | F5 Tab 3 Book Appendix (`KUiBookAppendix`) | `crates/jx2-screens/src/host/skill_screen/` | `\ui\第三版\m秘籍附页.ini` (`0xe4627a9b`, `ui.pak`) | `MATCH` |
| `UI-CHR-16` | Skill Tree Popup (`KUiSkillTree`) & Level Picker (`KUiSkillLevel`) | `crates/jx2-screens/src/host/skill_screen/` | `\ui\第三版\技能树.ini` (`0x49ed0636`), `\ui\第三版\技能等级选择.ini` (`0xbf2403f6`) | `MATCH` |
| `UI-CHR-17` | Item Tooltip Expiry Formatting (`KItem::GetDesc`) | `crates/jx2-ui/src/item_screen/tooltip.rs:702` | `z_unpacked.exe` `0x004b6f60` (`KItem::GetDesc`) | `NOT_VERIFIED` |

## 2. Detailed Findings & Measured Values

### `UI-CHR-08` (`MISMATCH`) — F4 Inventory `BtnLock` & `BtnViewLockItem` Unwired
- **Rust:** `crates/jx2-ui/src/item_screen/binding.rs:806` and `crates/jx2-screens/src/host/item_protection.rs:521` defer `BtnLock` cursor-click item-locking mode and `BtnViewLockItem` (`KUiItemLockOp` locked-item list toggle) without binding them to active click handlers.
- **Legacy:** `KUiItem` (`\ui\第三版\物品栏.ini`, `0x4b7593bb`) activates cursor lock-target mode on `BtnLock` (sending item lock/unlock on the next inventory slot click) and opens `KUiItemLockOp` (`0xb0809fc5`) on `BtnViewLockItem`.
- **Confidence:** `observed` (Rust source inspection + PAK INI control census).

### `UI-CHR-17` (`NOT_VERIFIED`) — Item Tooltip Expiry Timestamp Formatting
- **Rust:** `crates/jx2-ui/src/item_screen/tooltip.rs:702` formats `expire_time` with an unverified date/countdown string format (marked as unverified against legacy `KItem::GetDesc`).
- **Legacy:** `z_unpacked.exe` `KItem::GetDesc` (`0x004b6f60`) formats item expiry lines using localized string table entries.
- **Verification plan:** Disassemble/decompile `0x004b6f60` around the `expire_time` branch (`item+...`) in `z_unpacked.exe` and compare exact format tokens and timezone/countdown units against `tooltip.rs:702`.
- **Confidence:** `observed` (Rust source gap) / `NOT_VERIFIED` (legacy branch not yet disassembled).

### Headless WGPU Render Measurements (Supporting `UI-CHR-01`, `UI-CHR-02`, `UI-CHR-09`, `UI-CHR-12`)
- `render_f3_role_equip_0x3C652479.png` (`420×490`, `107,303` B): `quads=22, texts=5, batches=7, vertices=708`.
- `render_f4_bag_0x2B542C79.png` (`510×480`, `275,173` B): `quads=22, texts=4, batches=8, vertices=372`.
- `render_f5_skills_0x0A535919.png` (`420×490`, `221,674` B): `quads=24, texts=0, batches=1, vertices=144`.
- `render_f3_f4_combined_1024x768.png` (`1024×768`, `385,595` B): `quads=284, texts=9, batches=14, vertices=2,520`.
- `f3_character_sheet_tests`: `7 passed, 0 failed` verifying F3 attribute bindings, tab switches, and stat allocation.

## Addendum (2027-01-01) — Independent Re-Verification

Re-verification against `HEAD 0a38f025` confirms both findings with exact scope notes:
- **`UI-CHR-08` -> `VALID` (`TASK-15-50-09`):** `crates/jx2-ui/src/item_screen/binding.rs:806-810` explicitly disables `BtnLock` (noting `0x0` shipped rect) and `BtnViewLockItem` (`TODO(FEAT-14-15-02)`), and `crates/jx2-screens/src/host/item_protection.rs:521` defers cursor-click item locking and `C2S 0x54` ops `0x0d/0x0e` (`U-2`).
- **`UI-CHR-17` -> `VALID` (`TASK-15-50-14`):** `crates/jx2-ui/src/item_screen/tooltip.rs:700-709` prints raw `format!("Hết hạn: {ts}")` with `TODO(FEAT-14-15): verify exact legacy expiry formatting at 0x004b6f60`.

## Addendum (2027-01-01 — Task Review)

Independent code/binary review refines `UI-CHR-08` and `UI-CHR-17`:

- **`UI-CHR-08` (`TASK-15-50-09` moved to `R-19`):** `C2S 0x54` ops `0x0d`/`0x0e` are already verified as `OP_ALT_UNLOCK_SESSION`/`OP_ALT_SET_PASSWORD` (`crates/jx2-protocol/src/item/inventory.rs:1049-1050`, `docs/evidence/bag-and-skill-screen-actions.md:161-202`), **not** per-item cursor lock. Cursor mode `0x01000000`, `CoreShell(0x85)` (`BtnViewLockItem`), and `BtnLock`'s `0x0` rect in `update_c.pak` (`0xb0809fc5`) require RE in `R-19`.
- **`UI-CHR-17` (`TASK-15-50-14` unblocked):** Exact legacy expiry formatting verified at `z_unpacked.exe 0x004b72f2..0x004b73b7` / `0x9130a8` (Stage 1 Meta `0x004b6f60`, not `KItem::GetDesc` `0x004b4230`); see `docs/evidence/item-tooltip-formatting.md` Addendum (2027-01-01 — Task Review).
