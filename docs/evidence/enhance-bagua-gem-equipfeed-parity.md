# Evidence: Enhancement, Bagua/LingShi, Gem, EquipFeed/Evolution, Suit & WeaponEffect Parity

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `SO2GameSvrD_unpacked.bin` — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`
- **Date:** 2026-12-16
- **Confidence:** `observed` (binary VAs, `.rdata` string anchors, Rust source anchors, `rg` caller counts) / `derived` (server packet field layouts, intended runtime consumers) / `inferred` (table schema intent pending `TASK-14-13`)
- **Reproduce:** `objdump -d -M intel --start-address=0x... --stop-address=0x... C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`; `objdump -d -M intel --start-address=0x... --stop-address=0x... SO2GameSvrD_unpacked.bin`; `rg -n "EnhanceCatalog|ItemAttributeTables|EquipRecycleTable|WeaponEffectActive|expire_time|bagua_suit_id|equip_feed|item_knife_stone|surface\.txt" crates/`
- **Used by:** R-07, TASK-14-12-01, TASK-14-12-02, TASK-14-13-01, TASK-14-13-02, TASK-15-38-01, TASK-15-38-02, TASK-15-38-03, TASK-15-38-04

---

## Section 1 — Claim Validation Matrix (5 Claims from `R-07`)

| # | Claim (from `R-07.md`) | Verdict | Precision correction / anchor |
| :---: | :--- | :--- | :--- |
| 1 | `host/enhance.rs` unreachable; hardcoded `EnhanceItem2`/`StuffEpurate`; `EquipEvolution` alias; `WeaponEffectActive` | **Confirmed** (2 precision corrections) | `WeaponEffectActive` anchor moved to `host.rs:9861`; `EquipEvolution` aliased onto generic `C2S 0x26` |
| 2 | `EnhanceCatalog` loads 33 tables but reads only `equip_enhance`; 32 tables have 0 callers | **Partially Confirmed** (count correction) | Loads **38 VFS files into 33 struct fields**; **2 read methods / 8 files / 3 fields** (`enhance_step` + `gem_by_key`); **30 files / 30 fields** unread |
| 3 | `ItemAttributeTables` loads 6 armor/accessory enhance tables + `magicdesc.ini`, both accessors 0 callers | **Confirmed** | Duplicate VFS parsing of `magicdesc.ini` + all 7 `*_enhance.txt` between `ItemAttributeTables` and `EnhanceCatalog` |
| 4 | `expire_time`/`bagua_suit_id`/`EquipRecycleTable`/`ItemPermissionContext::from_item` | **Confirmed** (symbol correction) | Struct is `ResolvedItemAttributes`, not `ItemTooltipAttributes` |
| 5 | 8 `equip_feed` tables + `equip_evolution.txt` + 12 `\settings\item\*` tables unreferenced | **Partially Confirmed** | `equip_evolution.txt` is inside `equip_feed/` (8 total, not 8+1); `surface.txt` intentionally excluded; catalog §4.5 false positives `missle_res.txt` & `coin.txt` ARE loaded |

### Claim 1 — `host/enhance.rs` reachability, hardcoded packets, `EquipEvolution` alias, `WeaponEffectActive`

**Verdict: Confirmed** (`observed`), with two precision corrections.

**Reachability (`observed`):**
- `EnhanceUiState` (`crates/jx2-screens/src/host/enhance.rs`) is completely unreachable in live play:
  - `0` hotkeys in `DEFAULT_AUTOEXEC_LUA` (`crates/jx2-screens/src/script_bridge.rs:9-142`).
  - `0` HUD/UI triggers.
  - `ParityScreenModule::on_open_ui` is not implemented (inherits default `false` at `crates/jx2-screens/src/host.rs:522`), dropping all 14 enhance/Bagua/epurate/knife-stone `S2cOpenUiSync` IDs `0x00, 0x02..=0x05, 0x07..=0x09, 0x0b, 0x0c, 0x12..=0x15` (per `docs/evidence/server-driven-ui-and-s2c-multiplexers.md:119-143`).
  - Neither `TASK-15-31` (`R-03`) nor `TASK-15-36` (`R-05A`) wires `on_open_ui` or fixes packet parameters.

**Hardcoded parameters & alias (`observed`):**
- `ActiveEnhanceScreen::EnhanceItem2` sends `C2sItemEnhance2 { param: 1 }` (`crates/jx2-screens/src/host/enhance.rs:419-423`).
- `ActiveEnhanceScreen::EpurateStuff` sends `C2sStuffEpurate { param1: 1, param2: 0, param3: 0 }` (`enhance.rs:480-488`).
- `ActiveEnhanceScreen::EquipEvolution` is aliased into the `EnhanceItem | CommonEnhance | EquipEvolution` match arm sending generic `C2S 0x26` notify (`enhance.rs:402-418`).

**Server & Client RE (`observed` from `SO2GameSvrD_unpacked.bin` and `z_unpacked.exe`):**

| Opcode | Handler / Dispatch VA | Wire layout (`derived` from handler asm) | Rust status |
| :--- | :--- | :--- | :--- |
| `C2S 0x30` `C2S_ItemEnhance2` | `SO2GameSvrD 0x006691a4 -> 0x00c0a8ee` | `u8 enhance_type` at `+1`, validated `0..` and `0xc8..=0xce` (`200..=206`) | `C2sItemEnhance2 { param: 1 }` hardcoded (`enhance.rs:420`) |
| `C2S 0x33` `C2S_StuffEpurate` | `SO2GameSvrD 0x00669520 -> 0x007ce68a` | `3 * i8` (`movsx`) at `+1, +2, +3` | `C2sStuffEpurate { param1: 1, param2: 0, param3: 0 }` hardcoded (`enhance.rs:481-485`) |
| `C2S 0x32` `C2S_StoneEpurate` | `SO2GameSvrD 0x006694ca -> 0x007ce1b8` | `3 * u32` at `+1, +5, +9` | `C2sStoneEpurate { param1, param2, param3 }` wired (`enhance.rs:470-474`) |
| `C2S 0x58` `C2S_BaGuaSuit` | `SO2GameSvrD 0x0066b57a` | sub-cmd `+1` (`1`/`2`), param `+2`; calls `0xa95448`/`0xa95790`/`0xa95f74`/`0xa96004`/`0xa97404` | `C2sBaGuaSuit::Sub2` wired (`enhance.rs:497-500`) |
| `C2S 0x55/0x07` `CommonEnhance` | `SO2GameSvrD 0x006646ea -> 0x00bb2684` | `enhance_type: u32` at `+2` (`0..=0x0d` and `0x64..=0x65`), `param: u32` at `+6`; drives `common_enhance_ef_feed` / `common_enhance_ef_reset_grow` / `common_enhance_ef_reset_unlock` and CommonEnhance modes | Not yet coded (`TASK-05-20` codec, `TASK-15-38` consumer) |

**`WeaponEffectActive` correction (`observed`):**
- Anchor moved from `host.rs:9364` to `host.rs:9861` (`ScriptHostCommand::WeaponEffectActive` match arm at `crates/jx2-screens/src/host.rs:9857-9889`) -> `crates/jx2-screens/src/host/battlefield.rs:404-408` (local bool toggle only; `weapon_effect_active()` at `battlefield.rs:316` is `#[cfg(test)]` with `0` production callers).
- Legacy `z_unpacked.exe 0x00644280` (Lua table `0x008fc010`): queries equipped weapon via `GetGameData(0x18)` (`[esp+0x40]`), checks `OperationRequest(0x39, weapon_id, 5, 0)` and `OperationRequest(0x3a, weapon_id, 0, 0)`, then sends `OperationRequest(0x37, weapon_id, !active, 0)`.

### Claim 2 — `EnhanceCatalog` 33 tables vs 1 read

**Verdict: Partially Confirmed (count correction).**

- `EnhanceCatalog` (`crates/jx2-item/src/enhance.rs:9-55, 506-666`) loads **38 VFS table files** into **33 struct fields** (7 `*_enhance.txt` files map into the single `equip_enhance` map; `item_gem.txt` populates both `gems` and `gems_by_key`).
- Production code reads **2 methods / 8 files / 3 fields**, both inside unreachable `host/enhance.rs`:
  - `enhance_step` (`:669-672`) reads `equip_enhance` (7 files) at `crates/jx2-screens/src/host/enhance.rs:886`.
  - `gem_by_key` (`:684-687`) reads `gems` + `gems_by_key` (`\settings\item\gem\item_gem.txt`, 1 file) at `host/enhance.rs:295`.
- Strictly **30 files / 30 struct fields** have **0** production callers, plus 2 zero-caller helper methods: `enhance_step_by_kind` (`:675-681`) and `suit_name` (`:690-692`).
- See Section 2 for the full 38-file / 33-field ownership matrix.

### Claim 3 — `ItemAttributeTables` 6 armor/accessory enhance tables + `magicdesc.ini`

**Verdict: Confirmed** (`observed`).

- `ItemAttributeTables::from_vfs` (`crates/jx2-item/src/attributes.rs:68-164`) loads `weapon_enhance.txt` (required), the 6 armor/accessory enhance tables (`cap`, `cloth`, `shoe`, `cape`, `badge`, `foot`), and `\settings\magicdesc.ini` (optional).
- `equip_enhancement()` (`attributes.rs:145-157`) and `magic_desc()` (`attributes.rs:161-163`) have **0** production callers across `crates/*/src/**`.
- Duplicate VFS parsing of `\settings\magicdesc.ini` and all 7 `*_enhance.txt` tables exists between `ItemAttributeTables` (`attributes.rs:86-124`) and `EnhanceCatalog` (`enhance.rs:548-562, 642-644`). Consolidation is owned by `TASK-14-12`.

### Claim 4 — `expire_time`, `bagua_suit_id`, `EquipRecycleTable`, `ItemPermissionContext::from_item`

**Verdict: Confirmed (symbol correction: `ResolvedItemAttributes`, not `ItemTooltipAttributes`)** (`observed`).

- `ResolvedItemAttributes` (`crates/jx2-item/src/attributes.rs:471-490`) fields `expire_time` (`:478`), `has_expire_flag` (`:479`), and `bagua_suit_id` (`:486`) have **0** production readers.
- `EquipRecycleTable` (`crates/jx2-item/src/permissions.rs:44`) has **0** callers in `jx2-ui`/`jx2-app`/`host.rs`; its only production loads/calls are inside unreachable `host/enhance.rs:127, 167, 452`.
- `ItemPermissionContext::from_item` (`permissions.rs:278-293`) leaves `player_state_ae`, `item_flag_c00`, and `can_split` as `None`; `from_item_with_recycle_table` (`:297-306`) and `with_recycle_table` (`:310-319`) have **0** production callers.
- All tooltip entrypoints pass `permission_ctx: None` (`crates/jx2-ui/src/item_screen.rs:3428`, `crates/jx2-screens/src/host.rs:6982`).

### Claim 5 — 8 `equip_feed` tables + 12 `\settings\item\*` display/rule tables

**Verdict: Partially Confirmed** (`observed`).

- All **8** `\settings\item\equip_feed\*.txt` tables (`equip_evolution.txt` lives inside `equip_feed/`, not as a separate 9th file) and all **12** `\settings\item\*` display/rule tables have **0** references in `crates/**`.
- All are verified as active client strings in `z_unpacked.exe` `.rdata` (`0x0086143c..0x00879510`).
- `surface.txt` (`0x008744c4`) is intentionally excluded (`TASK-14-01-02`, `crates/jx2-item/src/catalog.rs:279`).
- Catalog §4.5 false positives: `missle_res.txt` **IS** loaded (`crates/jx2-combat/src/data/missile_def.rs:9, 216`) and `coin.txt` **IS** loaded (`crates/jx2-item/src/shop_catalog.rs:25, 436`).

---

## Section 2 — Complete `EnhanceCatalog` (38 Files / 33 Fields) & `ItemAttributeTables` Ownership Matrix

### 2.1 `EnhanceCatalog` — 38 VFS files / 33 struct fields (`crates/jx2-item/src/enhance.rs`)

| # | Struct field(s) | VFS path(s) | Files | Production caller(s) | Status |
| :---: | :--- | :--- | :---: | :--- | :--- |
| 1 | `equip_enhance` | `\settings\item\enhance\{weapon,cap,cloth,shoe,cape,badge,foot}_enhance.txt` | 7 | `enhance_step` (`enhance.rs:669`) <- `host/enhance.rs:886` | Read (unreachable screen) |
| 2 | `lucky_enhance` | `\settings\item\enhance\lucky_enhance.txt` | 1 | 0 | Unread |
| 3 | `armory_advance` | `\settings\item\enhance\armory_advance.txt` | 1 | 0 | Unread |
| 4 | `armory_level` | `\settings\item\enhance\armory_level.txt` | 1 | 0 | Unread |
| 5 | `armory_quality` | `\settings\item\enhance\armory_quality.txt` | 1 | 0 | Unread |
| 6 | `armory_rebuild` | `\settings\item\enhance\armory_rebuild.txt` | 1 | 0 | Unread |
| 7 | `cut_block_level` | `\settings\item\enhance\cut_block_level.txt` | 1 | 0 | Unread |
| 8 | `pet_sword_level` | `\settings\item\enhance\pet_sword_level.txt` | 1 | 0 | Unread |
| 9 | `ba_gua_attr_active` | `\settings\item\ba_gua_attr_active.txt` | 1 | 0 | Unread |
| 10 | `ba_gua_suits` | `\settings\item\ba_gua_suit.txt` | 1 | 0 | Unread |
| 11 | `ba_gua_raw_stones` | `\settings\item\ba_gua_suit_raw_stone.txt` | 1 | 0 | Unread |
| 12 | `ba_gua_scatter` | `\settings\item\ba_gua_suit_scatter.txt` | 1 | 0 | Unread |
| 13 | `ba_gua_take_out_rates` | `\settings\item\ba_gua_suit_take_out_rate.txt` | 1 | 0 | Unread |
| 14 | `lingshi_attrs` | `\settings\item\lingshiattr.txt` | 1 | 0 | Unread |
| 15 | `stonelim` | `\settings\item\stonelim.txt` | 1 | 0 | Unread |
| 16 | `epurate_odds` | `\settings\item\epurate_odds.txt` | 1 | 0 | Unread |
| 17 | `epurate_types` | `\settings\item\epurate_type.txt` | 1 | 0 | Unread |
| 18 | `twin_diagrams` | `\settings\item\twin_diagram.txt` | 1 | 0 | Unread |
| 19–20 | `gems` + `gems_by_key` | `\settings\item\gem\item_gem.txt` | 1 | `gem_by_key` (`enhance.rs:684`) <- `host/enhance.rs:295` | Read (unreachable screen) |
| 21 | `common_enhance_gem` | `\settings\item\gem\common_enhance_gem.txt` | 1 | 0 | Unread |
| 22 | `common_enhance_embroidery` | `\settings\item\common_enhance_embroidery.txt` | 1 | 0 | Unread |
| 23 | `common_enhance_unbind` | `\settings\item\common_enhance_unbind.txt` | 1 | 0 | Unread |
| 24 | `attr_transforms` | `\settings\item\attrtransform.txt` | 1 | 0 | Unread |
| 25 | `suit_names` | `\settings\item\suit_name.txt` | 1 | 0 (`suit_name` `:690` has 0 prod callers) | Unread |
| 26 | `suit_attributes` | `\settings\item\suit_attribute.txt` | 1 | 0 | Unread |
| 27 | `magic_desc` | `\settings\magicdesc.ini` | 1 | 0 | Unread (duplicated in `ItemAttributeTables`) |
| 28 | `legacy_weapon_effects` | `\settings\item\weapon_effect.txt` | 1 | 0 | Unread |
| 29 | `weapon_effects` | `\settings\weaponeffect\weapon_effect.txt` | 1 | 0 | Unread |
| 30 | `weapon_effect_active_info` | `\settings\weaponeffect\weapon_effect_active_info.txt` | 1 | 0 | Unread |
| 31 | `weapon_effect_attributes` | `\settings\weaponeffect\weapon_effect_attribute.txt` | 1 | 0 | Unread |
| 32 | `weapon_effect_matches` | `\settings\weaponeffect\weapon_effect_attribute_match_table.txt` | 1 | 0 | Unread |
| 33 | `weapon_effect_displays` | `\settings\weaponeffect\weapon_effect_display_info.txt` | 1 | 0 | Unread |

**Totals:** 38 files, 33 fields; **8 files / 3 fields** read by 2 methods (`enhance_step`, `gem_by_key`), **30 files / 30 fields** with 0 production callers; helper methods `enhance_step_by_kind` (`:675-681`) and `suit_name` (`:690-692`) also have 0 production callers.

### 2.2 `ItemAttributeTables` — 8 files / 4 fields (`crates/jx2-item/src/attributes.rs:68-164`)

| Struct field | VFS path | Files | Production caller(s) | Duplicate of `EnhanceCatalog`? |
| :--- | :--- | :---: | :--- | :---: |
| `item_attributes` | `\settings\item\item_attribute.txt` (`ITEM_ATTRIBUTE_TABLE_PATH`) | 1 | `resolve_item_attributes` (via `ItemAttributeTables`) | No |
| `weapon_enhance` | `\settings\item\enhance\weapon_enhance.txt` | 1 | `weapon_enhancement` / `calc_weapon_enhanced_damage` | Yes (`equip_enhance` Weapon) |
| `armor_enhance` | `\settings\item\enhance\{cap,cloth,shoe,cape,badge,foot}_enhance.txt` | 6 | `equip_enhancement` (`:145`, 0 prod callers) | Yes (`equip_enhance` 6 kinds) |
| `magic_desc` | `\settings\magicdesc.ini` | 1 | `magic_desc` (`:161`, 0 prod callers) | Yes (`EnhanceCatalog::magic_desc`) |

**Total duplicate parsing:** `\settings\magicdesc.ini` + all 7 `*_enhance.txt` tables. `TASK-14-12` consolidates ownership so `ItemAttributeTables::equip_enhancement()` and `magic_desc()` route to a single loader.

---

## Section 3 — Unreferenced `equip_feed` (8) & `\settings\item\*` (12) Table Inventory

All 20 tables have `0` references in `crates/**` (`observed` via `rg`); every entry is present as a client string in `z_unpacked.exe` `.rdata` (`observed`). Schema details for each table are owned by `TASK-14-13`; runtime consumers are owned by `TASK-15-38` (unless noted).

### 3.1 `\settings\item\equip_feed\*.txt` — 8 tables

| # | Table | `.rdata` VA (`z_unpacked.exe`) | Rust refs | Intended runtime consumer |
| :---: | :--- | :---: | :---: | :--- |
| 1 | `\settings\item\equip_feed\equip_evolution.txt` | `0x0086351c` | 0 | `ActiveEnhanceScreen::EquipEvolution` (`TASK-15-38`) |
| 2 | `\settings\item\equip_feed\common_enhance_ef_feed.txt` | `0x00878e78` | 0 | `C2S 0x55/0x07` `common_enhance_ef_feed` (`TASK-05-20` codec, `TASK-15-38`) |
| 3 | `\settings\item\equip_feed\common_enhance_ef_reset_unlock.txt` | `0x008790c4` | 0 | `C2S 0x55/0x07` `common_enhance_ef_reset_unlock` (`TASK-15-38`) |
| 4 | `\settings\item\equip_feed\common_enhance_ef_reset_grow.txt` | `0x00879138` | 0 | `C2S 0x55/0x07` `common_enhance_ef_reset_grow` (`TASK-15-38`) |
| 5 | `\settings\item\equip_feed\equip_feed_grow.txt` | `0x008793e8` | 0 | EquipFeed progression (`TASK-15-38`) |
| 6 | `\settings\item\equip_feed\equip_feed_unlock.txt` | `0x0087944c` | 0 | EquipFeed progression (`TASK-15-38`) |
| 7 | `\settings\item\equip_feed\equip_feed_exp.txt` | `0x008794b0` | 0 | EquipFeed progression (`TASK-15-38`) |
| 8 | `\settings\item\equip_feed\equip_feed_attr_group.txt` | `0x00879510` | 0 | EquipFeed progression (`TASK-15-38`) |

Note: `equip_evolution.txt` is inside `\settings\item\equip_feed\` and is counted within the 8 tables (catalog's "8 + `equip_evolution.txt`" double-counted it).

### 3.2 `\settings\item\*` display/rule tables — 12 tables (+ 1 excluded)

| # | Table | `.rdata` VA (`z_unpacked.exe`) | Rust refs | Intended runtime consumer |
| :---: | :--- | :---: | :---: | :--- |
| 1 | `\settings\item\abrade_rate.ini` | `0x0087462c` | 0 | Durability/abrade rules (`TASK-14-13` loader) |
| 2 | `\settings\item\addendasfx.txt` | — (not re-anchored in R-07) | 0 | Book appendix SFX (`TASK-14-13` loader) |
| 3 | `\settings\item\book_appendix.txt` | — (not re-anchored in R-07) | 0 | Book appendix catalog (`TASK-14-13` loader) |
| 4 | `\settings\item\fu_info.txt` | — (not re-anchored in R-07) | 0 | Talisman/Fu item info (`TASK-14-13` loader) |
| 5 | `\settings\item\item_attr_match.txt` | `0x008765b0` | 0 | Attribute match rules (`TASK-14-13` loader) |
| 6 | `\settings\item\item_effect.txt` | `0x0086143c` | 0 | Item effect rules (`TASK-14-13` loader) |
| 7 | `\settings\item\item_extend_display.txt` | — (not re-anchored in R-07) | 0 | Extended item display (`TASK-14-13` loader) |
| 8 | `\settings\item\item_inhesion_attr.txt` | `0x008764ac` | 0 | Item adhesion/inlay attribute (`TASK-14-13` loader) |
| 9 | `\settings\item\item_knife_stone.txt` | `0x008777b2` | 0 | Knife-stone `UI 0x14` `磨刀石.ini` (`TASK-15-38`) |
| 10 | `\settings\item\item_setting.ini` | `0x0087490c` | 0 | Global item setting (`TASK-14-13` loader) |
| 11 | `\settings\item\itemattr_ext.txt` | `0x00874ae4` | 0 | Extended item attributes (`TASK-14-13` loader) |
| 12 | `\settings\item\itemvalue.txt` | `0x00874aa0` | 0 | Item value/sell price (`TASK-14-13` loader) |
| — | `\settings\item\surface.txt` | `0x008744c4` | 0 (intentional) | **Excluded** by `TASK-14-01-02` (`crates/jx2-item/src/catalog.rs:279`) |

---

## Section 4 — Cross-Task Handoffs

| Subject | Owning task / research | Notes |
| :--- | :--- | :--- |
| PAK widget replacement of `enhance.rs` synthetic screens | `TASK-15-36` (`R-05A`) | Layout/skin replacement only; does not wire `on_open_ui` or packet params |
| 3D weapon glow rendering (`DecorateModelInfo.ini`) | `R-15A` | `TASK-15-38` sends `OperationRequest(0x37, weapon_id, !active, 0)`; render pipeline consumes active state |
| Crafting systems | `R-08A` | Out of scope for `R-07` |
| `S2cOpenUiSync` authoritative ID constants (`0x00..=0x15`) | `TASK-05-15` (`R-03`) | Prerequisite for `TASK-15-38` `on_open_ui` routing |
| Lua `Open(...)` target parsing | `TASK-16-07` (`R-03`) | Prerequisite for `TASK-15-38` `handle_open_target` / `DoScript` routing |
| `C2S 0x55/0x07` CommonEnhance codec | `TASK-05-20` (`R-06B`) | Prerequisite for `TASK-15-38` CommonEnhance consumer |
