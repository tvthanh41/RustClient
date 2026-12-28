# Evidence: Character Progression Systems Parity (`Pet`, `Meridian`, `Fair`, `LeftPearl`, `Momentum`, `Collection`, `Charm`, `Gu`)

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`ui.pak`, `settings.pak`, `settings_c.pak`, `shiina.pak`, `update_c.pak`); workspace HEAD `f7cc155`.
- **Date:** `2026-12-16`
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, RTTI vtable/INI recovery, PAK hash scans across all 15 PAKs, and Rust source inspection).
- **Reproduce:** `objdump -d -M intel` on `KCoreShell` (`vtbl 0x00860d84`: `GetGameData 0x0040eb70 / jt 0x004146f4`, `OperationRequest 0x00417780 / jt 0x0041ca88`, `vtbl+0x50 0x0041e560 / jt 0x00421668`), `S2C 0x34` tag `0x32` (`0x004e7cf6 -> KPlayerMomentum::SetMomentum 0x005aa600 -> CDC 0x0f @ 0x00632f45 -> KUiMomentum::OpenWindow 0x0070a620`), `KPlayerMeridian` (`0x0051da00..0x0051e0b0`), `KPlayerCollection` (`S2C 0x92 0x005cb820..0x005cba50`, `C2S 0x64 0x00507f80..0x00508160`), `S2C 0xa4` (`KPlayerCharm 0x0053d2d0 -> 0x0053cf60/0x0053d060/0x0053d120 -> CDC 0xc0`), `KFairManager` (`0x005b10f0`), `C2S 0x26` (`0x0050bd80`), `C2S 0x55` (`0x0050bdf0`), plus `g_FileNameHash` scan across all 15 PAKs.
- **Used by:** `R-11`, `TASK-11-10-01`, `TASK-11-10-02`, `TASK-11-10-03`, `TASK-14-16-01`, `TASK-14-16-02`, `TASK-14-16-03`, `TASK-14-16-04`, `TASK-15-41-01`, `TASK-15-41-02`, `TASK-15-41-03`.

---

## Claim Validation Summary (`R-11`)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 1 — Pet has no S2C roster/state machine or client AI; 9 pet tables unreferenced | **Partially Confirmed / Corrected** | Roster is `KPlayerTask` (`S2C 0x50`: `2560, 1535, 2912, 2861..2911`) + passive skill `0x75c5` (already wired at `game_session.rs:3775`, 6 F3 C2S ops wired); missing `KUiPetBook`/`KUiPetCompose` + 7 Pet tables (catalog §4.5's "9" = 7 Pet + 2 Gu) |
| 2 — Meridian sends 0 C2S, Chat `BtnMeridian` unhandled, reads `0x92`/task fallback | **Confirmed / Partially Corrected** | `meridian.rs` sends 0 C2S, `SCRIPT_CHAT_TOGGLE_MERIDIAN`/`handle_chat_script_action` have 0 callers in `host.rs`; Meridian does **not** use `S2C 0x92`/`0x9b` — reads `KPlayerTask 2933/2934` + node slots `0x51dc30`, sends `C2S 0x26/0x65` via `GetGameData 0x7c` (`0x413350`) |
| 3 — Fair no dedicated state/UI; LeftPearl `Bag`/`Filter` unreachable, rules minimal | **Confirmed** | `KFairManager` (`0x5b10f0`) reads `KPlayerTask 3510/3230` + `GetGameData 0x89` + `C2S 0x55/0x06`; `KUiLeftPearlBag` (`0x2b542c79`) opens `KUiLeftPearlBagFilter` (`0x17b746ac`) at `0x739000..0x73a100`; 6 `\settings\item\left_pearl\*.txt` tables only row-counted in `LeftPearlCatalog` |
| 4 — Momentum has no state storage or S2C sync | **Confirmed** | `S2C 0x34` tag `0x32` (`50`) at `0x004e78d6 -> 0x004e965c -> 0x004e7cf6` (`u32` at `+0x02`) -> `KPlayer+0x6678` `KPlayerMomentum::SetMomentum` (`0x005aa600`) -> `CDC 0x0f` (`0x005aa686`); `validator.rs` checks remain unwired |
| 5 — Collection only via F3 Tab 2, hardcodes `sub_cmd=0`/`tail_32=0`, no S2C/container | **Confirmed / Corrected** | `S2C 0x92` (`0x005cb900`, `KPlayer+0x13658 + (slot << 10)`, `<= 0x400` B/slot) is exclusively `KPlayerCollection`; `C2S 0x64` has 4 subs `0x00..0x03` (`0x507f80..0x50815e`); Rust hardcodes `sub_cmd: 0`/`tail_32: [0; 32]` and misreads `0x92` `category 4/5` |
| 6 — Charm/Gu/progression tables unreferenced / 0% implemented | **Confirmed / Corrected** | `S2C 0xa4` is `KPlayerCharm` (`0x0053d2d0`, not `reborn_attr_tails`); `C2S 0x26/0x33`; no `KUiGu*` RTTI screen; `0x6890f23a` (`m魅力-排名.ini`) is `KUiCharmRank`; all 20 tables referenced in `z_unpacked.exe` and present in PAKs with 0 hits in `crates/**/*.rs` |

---

## 1. `U-GAP-5` Progression Protocol Matrix (Resolved)

| System | S2C / State Input | Legacy Storage & Handler | C2S Emit / Query | Rust Seam & Refutation |
| :--- | :--- | :--- | :--- | :--- |
| **Momentum** (`Sát khí`) | `S2C 0x34` tag `0x32` (`50`): `0x004e78d6 -> 0x004e965c -> 0x004e7cf6`, `u32` at `+0x02` | `KPlayer+0x6678` `KPlayerMomentum::SetMomentum` (`0x005aa600`, stores `[this+0x4]`); notifies `CDC 0x0f` (`0x005aa686`) | None (server-driven); `0x00632f45` opens `KUiMomentum::OpenWindow` (`0x0070a620`, `\ui\第三版\杀气值界面.ini` `0x4023ae09`) when `> 0`, closes (`0x0070a070`) when `== 0` (`0x00632f6a`) | `S2C 0x34` tag `0x32` unhandled in `sync.rs`; `validator.rs:58,520,614` checks unwired (`TASK-13-22` owns `validator.rs`; add state + cast-context seam in `TASK-11-10`) |
| **Meridian** | `KPlayerTask` (`S2C 0x50`): `2933` (`0xb75`, level @ `0x0051da00`), `2934` (`0xb76`, ZhenQi @ `0x0051dd80`), node task slots `2947..=2950` (`0xb83..=0xb86`, table `0x876170`, `0x0051dc30` `1..=4` via `0x0048bb70`) | `KPlayerMeridian` (`KPlayer+0x13650`), queries `GetGameData 0x76/0x77/0x78` (`0x0051e020/0x0051e050/0x0051dfc0`); `0x51dd10`/`0x51dd60` helpers | `GetGameData 0x7c` (`0x00413350`): `C2S 0x26` sub `0x65` (`0x0050bd80(0x65, (arg1 << 16) \| arg2)`) | NOT `S2C 0x92`/`0x9b`; `meridian.rs:324,701,714` wrong reads to remove |
| **Fair** | `KPlayerTask` `3510` (`0xdb6`) & `3230` (`0xc9e`) via `vtbl+0x2c 0x12`; `GetGameData 0x89` (`0x004139e7`, copies `[eax+0x36d2dc]`) | `KFairManager` (`0x005b10f0`), `KUiFair` (`0x8984b8`), `KUiFairHelp` (`0x89fdc8`); tables `\settings\fair.txt` (`0x735a4e64`), `\settings\fair_star.txt` (`0xe5ae34dd`) | `OperationRequest 0xc8` (`0x0041c836`): `C2S 0x55` sub `0x06` (`0x0050bdf0(0x06, p1, p2)`, 10 B) | No Fair domain state or UI; `script_bridge.rs:249` `"fair"` and `meridian.rs:586` `LevelUpFairBtn` wrongly route to `OpenTarget::Meridian` |
| **Collection** | `S2C 0x92` (`0x004ed8e0 -> 0x005cb900`, `[KPlayer+0x13658 + (slot << 10)]`, `<= 0x400` B per slot, `KPlayerCollection` at `KPlayer+0x13658`) | `0x005cb820..0x005cba50` slot byte/len helpers; `0x005cb280/0x005cb42c/0x005cb4fe/0x005cb67a` C2S callers | `C2S 0x64` (`0x00507f80..0x0050815e`, fixed 40 B): `0x00` Collect (`0x00507f80`, caller `0x005cb280`, `mode`, `target_id`, `extra_flag`, optional 32 B `tail_32` when `mode == 1`; 12 B copied); `0x01` Withdraw (`0x00508000`, caller `0x005cb42c`, `mode`, `target_id`, optional `tail_32` when `mode == 1`; 12 B copied); `0x02` Exhibit/Convert (`0x00508080`, callers `0x0056836f`/`0x005cb4fe`, `mode`, `target_id`); `0x03` Rename/Tag (`0x005080e0`, caller `0x005cb67a`, `mode`, `target_id`, 32 B NUL-term string) | `S2C 0x92` is **exclusively** Collection (refutes `meridian.rs`/`left_pearl.rs` speculative `0x92`/`0x9b` reads; `S2C 0x9b` is `(name:[u8;66], tag:u16)` per `R-06A`); `collection.rs:522-527` hardcodes `sub_cmd: 0`/`tail_32: [0; 32]` |
| **Charm** | `S2C 0xa4` (`0x004ee390 -> 0x0053d2d0`, 29 B): 5 category scores (`+0x01..+0x14`, clamped `0..=99_999_999` at `0x0053cf60`), total charm (`+0x15`, clamped `0..=99_999_999` at `0x0053d060`), charm rank/level (`+0x19`, clamped `0..=9_999` at `0x0053d120`) | `KPlayerCharm`; notifies `CDC 0xc0` (`0x0053d35f`); tables `\settings\player\charm_level.txt` (`0xac2b50b0`), `\settings\player\charm_rank.txt` (`0x2dc7a126`) | `OperationRequest 0x96` (`0x0041ba11`): `C2S 0x26` sub `0x33` (`0x0050bd80(0x33, param)`, e.g. `0x59`) | Refutes Rust `world.rs:2226` `local_reborn_attr_tails` mislabelling and `sync.rs:567-585` 3-value+tail truncation; `script_bridge.rs:257` `"charm"` wrongly routes to `OpenTarget::ParadeItem` |
| **Pet** | `KPlayerTask` (`S2C 0x50`: `2560, 1535, 2912, 2861..2911`) + passive skill `0x75c5` (already wired `game_session.rs:3775`, 6 F3 C2S ops wired) | `KPlayerPet` (`KPlayer+0x13648`); `KUiPetBook` (`GetGameData 0x70` `0x00412bd2`, `OperationRequest 0xb7` `0x0041c62f -> 0x00504620`, `vtbl+0x50 0x1c` `0x0041f4c0`); `KUiPetCompose` (`GetGameData 0x71` `0x00412c83 -> 0x0051c0c0`, `vtbl+0x50 0x1d` `0x0041f4fa -> 0x00572150`) | Roster C2S already wired; Pet book/compose UI & 7 Pet config tables missing | Claim 1 lists 7 pet tables (catalog §4.5 counts 7 Pet + 2 Gu = 9); Pet roster S2C already implemented |
| **LeftPearl** | Existing `ROOM_PEARL_BAG = 24` + `C2S 0x6b/0x6c/0x6d` + equip rules already present | `KUiLeftPearlMain` (`0x899c40`), `KUiLeftPearlBag` (`0x2b542c79`, opens `KUiLeftPearlBagFilter` `0x17b746ac` at `0x00739000..0x0073a100`) | `C2S 0x6b/0x6c/0x6d` existing | Gaps: `KUiLeftPearlBag`/`Filter` reachability from `KUiLeftPearlMain` + full parsing of 6 `\settings\item\left_pearl\*.txt` tables (replacing row-count-only `LeftPearlCatalog`) |
| **Gu** | No `KUiGu*` RTTI screen exists in `z_unpacked.exe` | `gu_setting.ini` & `gu_matrix_title.txt` loaded at startup (`0x00557390`, caller `0x004cd22d`) for Gu item/matrix metadata | None | 2 Gu config tables unreferenced in Rust (`TASK-14-16`) |

### 1.1 Progression Packet Wire Layouts

| Packet | Wire layout | Notes |
| :--- | :--- | :--- |
| `S2C 0x34` tag `0x32` | `[tag:u8=0x32, value:u32]` (`u32` at `+0x02` of tag entry) | `0x004e7cf6` pushes `[pkt+0x02]` into `KPlayer+0x6678` `SetMomentum` (`0x005aa600`) |
| `S2C 0x92` | `category/slot:u8` + `data_len:i16` + `data[1024]` (`<= 0x400` B copied) | `0x005cb900` stores at `KPlayer+0x13658 + (slot << 10)` |
| `S2C 0xa4` | 29 B: `opcode(1)` + `categories: [u32; 5]` (`+0x01..+0x14`) + `total: u32` (`+0x15`) + `rank: u32` (`+0x19`) | `0x0053d2d0` clamps `0..=99_999_999` (`0x05f5e0ff`) for categories/total, `0..=9_999` (`0x270f`) for rank; `CDC 0xc0` |
| `C2S 0x64` | 40 B fixed: `opcode(1)=0x64`, `sub_cmd(1)`, `mode(1)`, `target_id(u32)` at `+0x03`, `extra_flag(1)` at `+0x07`, `tail_32([u8;32])` at `+0x08..+0x27` | `0x507f80`/`0x508000` copy 12 B into `tail_32` when `mode == 1`; `0x508080` leaves tail zero; `0x5080e0` copies 32 B NUL-terminated string |
| `C2S 0x26/0x65` | 6 B: `[0x26, 0x65, param:u32]`, `param = (arg1 << 16) \| arg2` | `GetGameData 0x7c` (`0x00413350`) -> `0x0050bd80(0x65, combined)` |
| `C2S 0x26/0x33` | 6 B: `[0x26, 0x33, param:u32]` | `OperationRequest 0x96` (`0x0041ba11`) -> `0x0050bd80(0x33, param)` (Charm, e.g. `0x59`) |
| `C2S 0x55/0x06` | 10 B: `[0x55, 0x06, p1:u32, p2:u32]` | `OperationRequest 0xc8` (`0x0041c836`) -> `0x0050bdf0(0x06, p1, p2)` (Fair) |

---

## 2. Complete 14-INI Progression UI Census (RTTI Vtable, INI Path, `g_FileNameHash`, PAK Presence)

All 14 progression INIs verified present in `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak`:

| # | VFS INI path | `g_FileNameHash` | RTTI class / vtable | PAK archives (bytes) |
| :-: | :--- | :---: | :--- | :--- |
| 1 | `\ui\第三版\fair.ini` | `0x8be35454` | `KUiFair` (`.?AVKUiFair@@` `0x8fead8`, vtbl `0x8984b8`) | `shiina.pak` 12989, `ui.pak` 12989, `update_c.pak` 12422 |
| 2 | `\ui\第三版\fair_help.ini` | `0x76d0c09b` | `KUiFairHelp` (`.?AVKUiFairHelp@@` `0x900eb4`, vtbl `0x89fdc8`) | `ui.pak` 1953, `update_c.pak` 1962 |
| 3 | `\ui\第三版\杀气值界面.ini` | `0x4023ae09` | `KUiMomentum` (`.?AVKUiMomentum@@` `0x8fe5b0`, vtbl `0x896afc`) | `ui.pak` 286, `update_c.pak` 284 |
| 4 | `\ui\第三版\m魅力-框架.ini` | `0xddac3226` | `KUiCharmFrame` (`.?AVKUiCharmFrame@@` `0x8fd4a8`, vtbl `0x890534`) | `ui.pak` 2879 |
| 5 | `\ui\第三版\m魅力-总览.ini` | `0x9a1382f9` | `KUiCharmMain` (`.?AVKUiCharmMain@@` `0x8ffaf4`, vtbl `0x89c7a4`) | `ui.pak` 7815 |
| 6 | `\ui\第三版\m魅力-排名.ini` | `0x6890f23a` | `KUiCharmRank` (`.?AVKUiCharmRank@@` `0x8ffb20`, vtbl `0x89c94c`; `KUiCharmPage` `0x8ffad8` is abstract base) | `ui.pak` 6726, `update_c.pak` 6708 |
| 7 | `\ui\第三版\宠物修书.ini` | `0xd9093900` | `KUiPetBook` (`.?AVKUiPetBook@@` `0x8fd6d4`, vtbl `0x8915ac`) | `ui.pak` 3074 |
| 8 | `\ui\第三版\宠物合成.ini` | `0x409f07a1` | `KUiPetCompose` (`.?AVKUiPetCompose@@` `0x8febb4`, vtbl `0x898b1c`) | `ui.pak` 3440 |
| 9 | `\ui\第三版\经脉界面.ini` | `0xe044acb4` | `KUiMeridian` (`.?AVKUiMeridian@@` `0x8fd6b8`, vtbl `0x89126c`) | `ui.pak` 3896, `update_c.pak` 3937 |
| 10 | `\ui\第三版\c沧海遗珠.ini` | `0xe1bf0ad9` | `KUiLeftPearlMain` (`.?AVKUiLeftPearlMain@@` `0x8fee4c`, vtbl `0x899c40`) | `shiina.pak` 41572, `ui.pak` 41572, `update_c.pak` 40848 |
| 11 | `\ui\第三版\c沧海遗珠背包.ini` | `0x2b542c79` | `KUiLeftPearlBag` (`.?AVKUiLeftPearlBag@@` `0x8ff0f4`, vtbl `0x89a2cc`) | `ui.pak` 5640, `update_c.pak` 5640 |
| 12 | `\ui\第三版\c沧海遗珠背包筛选器.ini` | `0x17b746ac` | `KUiLeftPearlBagFilter` (`.?AVKUiLeftPearlBagFilter@@` `0x9010ec`, vtbl `0x8a0330`) | `ui.pak` 8338, `update_c.pak` 8592 |
| 13 | `\ui\第三版\收藏系统-展示页面.ini` | `0xb63938da` | `KUiCollectionFrame` (`0x8fd744`, vtbl `0x8919ec`) / `KUiCollectionExhibit` (`0x8ffd6c`, vtbl `0x89d5bc`) | `ui.pak` 4906 |
| 14 | `\ui\第三版\收藏系统-收录界面.ini` | `0x2634656e` | `KUiCollectionCollect` (`0x8ffd90`, vtbl `0x89d62c`) | `ui.pak` 2003 |

**Note on `R-05A` correction:** `0x6890f23a` (`m魅力-排名.ini`) binds to `KUiCharmRank`, while `KUiCharmPage` (`0x8ffad8`) is the abstract base class (no separate vtable/INI).

### 2.1 Confirmed Rust UI Wiring Bugs

| Defect | Location | Legacy contract | Owner |
| :--- | :--- | :--- | :--- |
| `SCRIPT_CHAT_TOGGLE_MERIDIAN` / `BtnMeridian` unreachable | `crates/jx2-screens/src/host/chat.rs:46,242,471-518`; `handle_chat_script_action` has 0 callers in `host.rs` (`chat.rs:292,306,470` `TODO(FEAT-23-STAGE2)`) | Chat `BtnMeridian` opens `KUiMeridian` (`\ui\第三版\经脉界面.ini` `0xe044acb4`) | `TASK-15-41-01` |
| `"fair"` routed to Meridian | `crates/jx2-screens/src/script_bridge.rs:249` (`("fair", OpenTarget::Meridian)`) | Fair opens `KUiFair` (`\ui\第三版\fair.ini` `0x8be35454`) | `TASK-15-41-01` |
| `LevelUpFairBtn` routed to Meridian | `crates/jx2-screens/src/host/meridian.rs:586` (`SCRIPT_F3_LEVEL_UP_FAIR => self.handle_open_target(OpenTarget::Meridian, "Fair", ctx)`) | F3 `LevelUpFairBtn` opens `KUiFair` | `TASK-15-41-01` |
| `"charm"` routed to `OpenTarget::ParadeItem` | `crates/jx2-screens/src/script_bridge.rs:257` (`("charm", OpenTarget::ParadeItem)`) | Charm opens `KUiCharmFrame` (`\ui\第三版\m魅力-框架.ini` `0xddac3226`) | `TASK-15-41-01` |

---

## 3. Complete 20-Table Config Census (7 Pet + 2 Fair + 2 Charm + 2 Gu + 7 Progression/Rank)

All 20 tables verified present in `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` AND referenced in `z_unpacked.exe` (`.rdata` VA + loader xref + loader/startup caller), with **0 hits** in `crates/**/*.rs` (the 4 `xvx_rank` hits in `arena.rs:27,119,149,322` are the unrelated UI hash `LEGACY_XVX_RANK_HASH` for `\ui\第三版\XvX-各种排名.ini`, not `\settings\player\xvx_rank.txt`).

| # | Category | VFS path | `g_FileNameHash` | PAK archives & byte sizes | `.rdata` VA | Loader xref (func) | Startup / caller VA |
| :-: | :--- | :--- | :---: | :--- | :---: | :---: | :---: |
| 1 | Pet | `\settings\item\pet_feed.txt` | `0x78bfb7dd` | `settings.pak` 167, `settings_c.pak` 167, `shiina.pak` 165 | `0x88674c` | `0x5b96c5` (`0x5b9680`) | `0x49942a` |
| 2 | Pet | `\settings\item\pet_feed_interactive.txt` | `0x9de42b4f` | `settings.pak` 358, `settings_c.pak` 358, `shiina.pak` 356 | `0x8867b0` | `0x5b9969` (`0x5b9680`) | `0x49942a` |
| 3 | Pet | `\settings\item\pet_level_up.txt` | `0xee853607` | `settings.pak` 8395, `settings_c.pak` 8395, `shiina.pak` 8393 | `0x88672c` | `0x5b6fac` (`0x5b6f70`) | `0x49943c` |
| 4 | Pet | `\settings\item\pet_settings.ini` | `0x6b950cdb` | `settings.pak` 1133, `settings_c.pak` 1133, `shiina.pak` 1133 | `0x886218` | `0x5a98f4` (`0x5a98d0`; also `0x5a99cd/0x5a9a12/0x5a9a40`) | `0x4b2b44`, `0x4b2b71` |
| 5 | Pet | `\settings\player\pet\pet_book_consume_speed.txt` | `0x67e3932f` | `settings.pak` 60, `settings_c.pak` 60, `shiina.pak` 60 | `0x863e30` | `0x44b8ec` (`0x44b8b0`) | `0x44b7ab` |
| 6 | Pet | `\settings\player\pet\pet_compose_rate.txt` | `0xecd29c89` | `settings.pak` 597, `settings_c.pak` 603, `shiina.pak` 597, `update_c.pak` 603 | `0x863f30` | `0x44bf6f` (`0x44bf30`) | `0x44b7fb` |
| 7 | Pet | `\settings\player\pet\pet_compose_rate_level.txt` | `0xffc70afe` | `settings.pak` 787, `settings_c.pak` 805, `shiina.pak` 787, `update_c.pak` 805 | `0x863f74` | `0x44c212` (`0x44c1d0`) | `0x44b823` |
| 8 | Fair | `\settings\fair.txt` | `0x735a4e64` | `settings.pak` 9340, `settings_c.pak` 17032, `shiina.pak` 9340, `update_c.pak` 17032 | `0x8864d4` | `0x5b1146` (`0x5b10f0` `KFairManager`) | `0x492b2d` (in `0x4926a0`, caller `0x406775`), `0x72118d` (`KUiFair`) |
| 9 | Fair | `\settings\fair_star.txt` | `0xe5ae34dd` | `settings.pak` 9321, `settings_c.pak` 42015, `shiina.pak` 9321, `update_c.pak` 42015 | `0x8864bc` | `0x5b1131` (`0x5b10f0` `KFairManager`) | `0x492b2d` (in `0x4926a0`, caller `0x406775`), `0x72118d` (`KUiFair`) |
| 10 | Charm | `\settings\player\charm_level.txt` | `0xac2b50b0` | `settings.pak` 451, `settings_c.pak` 451, `shiina.pak` 451 | `0x861a8c` | `0x434f50` (`0x434f10`) | `0x434e9a` |
| 11 | Charm | `\settings\player\charm_rank.txt` | `0x2dc7a126` | `settings.pak` 1119, `settings_c.pak` 1119, `shiina.pak` 1119 | `0x8f7564` | `0x434a89` (also `0x434aa0`; `0x434a50`) | `0x404648` |
| 12 | Gu | `\settings\item\gu_setting.ini` | `0xa50c1a0c` | `settings.pak` 724, `settings_c.pak` 724, `shiina.pak` 724 | `0x876f80` | `0x5573e2` (`0x557390`) | `0x4cd22d` |
| 13 | Gu | `\settings\item\gu_matrix_title.txt` | `0x171518ca` | `settings.pak` 122 | `0x877178` | `0x5576bb` (`0x557390`) | `0x4cd22d` |
| 14 | Progression/Rank | `\settings\player\faction_bounce.txt` | `0x84f762fc` | `settings.pak` 41500, `settings_c.pak` 41500, `shiina.pak` 41500 | `0x872e88` | `0x4929f3` (`0x4926a0`) | `0x406775` |
| 15 | Progression/Rank | `\settings\player\life_level_inc.txt` | `0x2e8dac0f` | `settings.pak` 3718, `settings_c.pak` 3718, `shiina.pak` 3718 | `0x873000` | `0x492e46` (`0x4926a0`) | `0x406775` |
| 16 | Progression/Rank | `\settings\player\muti_exp_info.txt` | `0xbb325747` | `settings.pak` 1097, `settings_c.pak` 1097, `shiina.pak` 1097 | `0x8603dc` | `0x403e54` (`0x403e00`) | `0x4042fa` |
| 17 | Progression/Rank | `\settings\player\reputation.txt` | `0x6d556177` | `settings.pak` 294, `settings_c.pak` 294, `shiina.pak` 294 | `0x872e68` | `0x492965` (`0x4926a0`) | `0x406775` |
| 18 | Progression/Rank | `\settings\player\reputationlevellimit.txt` | `0x2f31d345` | `settings.pak` 2336, `settings_c.pak` 2336, `shiina.pak` 2336 | `0x873024` | `0x49316a` (`0x4926a0`) | `0x406775` |
| 19 | Progression/Rank | `\settings\player\route_uniform.txt` | `0xa2a60a28` | `settings.pak` 379, `settings_c.pak` 379, `shiina.pak` 509 | `0x872eac` | `0x492af6` (`0x4926a0`) | `0x406775` |
| 20 | Progression/Rank | `\settings\player\xvx_rank.txt` | `0x8b18ca53` | `settings.pak` 259, `settings_c.pak` 259, `shiina.pak` 259 | `0x8f7948` | `0x44177a` (also `0x441791`; `0x441750`) | `0x4045bc` |

### 3.1 LeftPearl 6-Table Sub-Catalog (`\settings\item\left_pearl\*.txt`)

Already read as row-count-only by `LeftPearlCatalog::load_from_vfs` (`crates/jx2-screens/src/host/left_pearl.rs:29-35,64-118`); full schema parsing moves to `TASK-14-16`:

| # | VFS path | Current Rust behavior | `TASK-14-16` requirement |
| :-: | :--- | :--- | :--- |
| 1 | `\settings\item\left_pearl\left_pearl_suit.txt` | `suit_count` only | Parse suit IDs / bonuses / rules |
| 2 | `\settings\item\left_pearl\left_pearl_attr.txt` | `attr_count` only | Parse attribute IDs / values |
| 3 | `\settings\item\left_pearl\left_pearl_quench.txt` | `quench_steps` only | Parse quench step costs / rates |
| 4 | `\settings\item\left_pearl\left_pearl_quenchmaxnum.txt` | `max_quench_by_level` map | Parse level-indexed quench caps |
| 5 | `\settings\item\left_pearl\left_pearl_disassembly.txt` | `disassembly_rows` only | Parse disassembly rules / outputs |
| 6 | `\settings\item\left_pearl\left_pearl_disassembly_whitelist.txt` | `whitelist` ID set | Parse whitelist rules |

---

## Addendum (2026-12-17) — Momentum Opcode & Charm Clamping Verification

1. **Momentum wire opcode (`S2C 0x32` sub `0x32`, not `S2C 0x34` tag `0x32`):** The VAs cited in §1/§1.1 (`0x004e78d6 -> 0x004e965c -> 0x004e7cf6`, `u32` at `+0x02`) belong to **`KProtocolProcess[0x32]`** (`0x004e7850`, `S2cPlayerAttrSync`, fixed 6 bytes `[0x32, attr_id: u8, value: i32]` with jump table `0x004e9594`: `0x004e9594 + 4 * 0x32 = 0x004e965c -> 0x004e7cf6`; cross-referenced in `combat-learned-skill-sync.md` and `ibshop-end-to-end-parity.md`). `S2C 0x34` (`S2cNpcTagValueSync`, `0x004eab50 -> 0x005087b0`, jump table `0x50a644`) carries `u16` pairs where tag `0x32` is already a confirmed base-stat slot (`0x2f..=0x33`).
2. **Charm signed clamping (`S2C 0xa4`):** `0x0053d2d0 -> 0x0053cf60/0x0053d060/0x0053d120` reads signed `i32` little-endian values and clamps negative values to `0` (`clamp(0, 0x05f5_e0ff)` for categories/total; `clamp(0, 9_999)` for rank), matching existing `crates/jx2-world/tests/network_sync_tests.rs` (`-5i32 -> 0`).

---

## Addendum (2026-12-18) — Verified 22-Table PAK Schemas, AES Encryption & Empty-Cell Quirks

Inspection of the 22 progression config tables in `D:\Games\Volam\Client-2021-Offline-Original\data\{update_c,settings_c,settings,shiina}.pak` established the following schema and packaging details for `TASK-14-16-01..04`:

1. **LeftPearl AES encryption & PAK precedence (`\settings\item\left_pearl\*.txt`):**
   - 5 of 6 tables (`left_pearl_suit.txt`, `left_pearl_quench.txt`, `left_pearl_quenchmaxnum.txt`, `left_pearl_disassembly.txt`, `left_pearl_disassembly_whitelist.txt`) are AES-256-CBC encrypted via `xx_config.ini` in `update_c.pak`; only `left_pearl_attr.txt` (`0xd4e507fb`) is plaintext.
   - `settings_c.pak` and `settings.pak` contain a plaintext copy of `left_pearl_disassembly_whitelist.txt` while `xx_config.ini` flags its path for AES decryption, so `update_c.pak` must be mounted first (ahead of `settings_c.pak` and `settings.pak`) for `jx2_data::load_tab_bytes_from_vfs` to decrypt it cleanly.
2. **LeftPearl composite values, extended columns & wildcards:**
   - `left_pearl_attr.txt` (`0xd4e507fb`): 45/102 data rows (360 level cells) contain non-`i32` composite values in `Value1..Value8` — `attr_id = 25, 26` use pipe-delimited triples (e.g., `920|930|1000`, `1060|1070|500`) and `attr_id = 60..=102` use semicolon-delimited pairs (e.g., `10;10`, `50000;20000`, `100;40`, `20;10`). Parsers must preserve these values losslessly as strings.
   - `left_pearl_suit.txt`: cols `0..=8` store `SuitID`, `Name` (TCVN3), `Permutation` (comma-separated with trailing comma), `SuitLv`, `ColorTag`, `AttrID1`, `AttrLv1`, `AttrID2`, `AttrLv2`; cols `9..54` (`AttrID3_*`/`AttrLv3_*`/`AttrID4`/`AttrLv4`, populated on 75/200 rows) are extended bonus columns outside the base suit lookup.
   - `left_pearl_quench.txt`: 8 tier triplets `(MoneyNeed, ItemNeed "g;d;p;count", SuccessRate)` where partially populated tiers may leave individual numeric cells blank (default `0`).
   - `left_pearl_disassembly_whitelist.txt`: col `2` (`Particular`) includes `-1` wildcard rows (e.g., `0 | 122 | -1`) matching any particular ID for `(genre, detail)`.
3. **Pet & Gu header, empty-cell & archive quirks:**
   - `pet_feed_interactive.txt` (`0x9de42b4f`): all 4 data rows (`ID = 0..=3`) have empty `""` cells in col `5` (`EffectWaitTime`) and col `7` (`SoundWaitTime`); empty numeric cells default to `0`.
   - `pet_compose_rate.txt` (`0xecd29c89`) and `pet_compose_rate_level.txt` (`0xffc70afe`): both have **2** header rows (column names + `10000based` scale row).
   - `gu_matrix_title.txt` (`0x171518ca`): present only in `settings.pak` (absent from `update_c.pak`, `settings_c.pak`, and `shiina.pak`).
4. **Progression/Rank header & empty-cell quirks:**
   - `reputation.txt` (`0x6d556177`): **0 header rows** — every non-empty line at 0-based index `rank` (`0..=15`) is a TCVN3 rank title.
   - `reputationlevellimit.txt` (`0x2f31d345`): 24/99 data rows have empty cap cells — levels `76..=80` leave col `2` (`MaxFactionReputation`) blank, and levels `81..=99` leave both col `1` (`MaxReputation`) and col `2` (`MaxFactionReputation`) blank.
5. **TCVN3 raw-byte splitting:** Vietnamese string columns in these TSV tables use TCVN3 bytes (`0x80..=0xFF`); split raw `load_tab_bytes_from_vfs` `&[u8]` on `b'\n'` and `b'\t'` before decoding text cells with `tcvn3_to_utf8` (never run `String::from_utf8_lossy` on the whole buffer).


---

## Addendum (2026-12-26) — Correction: `S2C 0xa4` Charm Has 3 Value Slots, Not 5 (Superseded Layout)

- **Correction:** Earlier claims in §1 / §1.1 of this file that `S2C 0xa4` (`KPlayerCharm`, `0x0053d2d0`) carries **5** category scores across `+0x01..+0x14` are **disproven** by direct disassembly of `z_unpacked.exe` (`0x0053d313` loops `0..3`, `0x0053d5c0` rejects `idx >= 3`, `0x0053d3e4` exports only 3 slots) and superseded by `s2c-opcode-and-opaque-tail-parity.md` §1 Claim 5 and **Addendum (2026-12-26)**.
- **Resolved state (Option (a)):** `S2cPlayerCharmSync` fields are `values: [i32; 3]`, `reserved: [u8; 8]` (`+0x0d..+0x14`, skipped by the binary), `charm: i32` (`+0x15` total charm), and `tail_value: i32` (`+0x19` rank). `categories()` / `CharmState::categories` remain `[u32; 5]` only as a temporary compatibility shim with `[3..5] == 0`. See `s2c-opcode-and-opaque-tail-parity.md` Addendum (2026-12-26) for the full decision and future UI review notes.
## 2026-12-28 Addendum — TASK-15-41-01: `ScriptHostCommand::OpenWindow` `args` field in toolbar chat dispatch

- **Decision:** In `crates/jx2-screens/src/host.rs` (`SCRIPT_CHAT_TOGGLE_FRIENDS | SCRIPT_CHAT_TOGGLE_MERIDIAN` arm), construct `ScriptHostCommand::OpenWindow { target: target.to_owned(), args: Vec::new() }` to match the live struct definition (`host.rs:10857`, `10882`, `12018`).
- **Alternatives considered:** (1) pass non-empty Lua args (none exist for `BtnHaoYou`/`BtnMeridian` toolbar script tokens); (2) omit `args` (fails `cargo check` with `E0063`).
- **Rationale:** `ScriptHostCommand::OpenWindow` was extended with `args: Vec<String>` by earlier `TASK-15-31-01` work; every target-only dispatch in `host.rs` passes `args: Vec::new()`.

## 2026-12-28 Addendum — TASK-15-41-01: `KUiFair` attribute column mapping (`txtAttrValue_0..14`)

- **Decision:** `FairUiState::sync_fair_widgets` populates `txtAttrValue_0..14` by combining `view.level_row.get(idx + 2)` and `view.star_row.get(idx + 1)` (`"{base} + {extra}"` when both are present, or the single present value).
- **Alternatives considered:** (1) align both rows at index 0 (`levels.get(idx)` / `stars.get(idx)`); (2) use only `level_row` columns 2..16; (3) leave `txtAttrValue_*` empty.
- **Rationale:** `view.level_row` columns 0..1 carry the level header/count and `view.star_row` column 0 carries the star header/count (already surfaced in `txtLv`), so shifting to `idx + 2` / `idx + 1` maps the 15 attribute rows (`txtAttrValue_0..14`) to their numeric entries without repeating headers; `txtAttrValue_15` stays clear.
