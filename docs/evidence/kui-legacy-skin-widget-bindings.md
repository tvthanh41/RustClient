# Evidence: KUi legacy layout and sprite audit

- **Date:** 2026-12-01.
- **Artifacts:** The canonical `z_unpacked.exe`, `ui.pak`, and `update_c.pak` from the [priority screen inventory](kui-type-and-config-inventory.md#reproduction) and [archive census](kui-layout-archive-inventory.md). The `Shiina.dll` identity matches the [bag and skill evidence](bag-and-skill-screen-actions.md).
- **Confidence:** Observed for decoded archive records, parser and sprite-source results, and native instructions. Derived for the lookup that would follow from a specified package order. Runtime package selections and widget activation remain open.
- **Used by:** [TASK-15-24](../tasks/FEAT-15/Task-15-24.md), [TASK-15-24-01](../tasks/FEAT-15/Task-15-24-01.md) through [TASK-15-24-06](../tasks/FEAT-15/Task-15-24-06.md).

## Layout and sprite coverage

An archive probe inspected 29 distinct layout hashes across all 13 screen groups, including the secondary chat layout found in U-6. It decoded 43 archive entries. All 43 completed `parse_layout` and `UiTree::from_layout` with zero severe parser warnings. Eight entries emitted 17 warnings in total. Nine of the 14 base/update pairs differ in the set of section names or parser-assigned classes.

Each archive cell gives the payload offset, the parser-selected root and its declared width × height, the explicitly typed section count over the total section count, and the decoded frame-zero count over the count of distinct hashes referenced by explicit `Image=` values ending in `.spr`. A dash in a dimension means the layout supplies no parseable value for that axis. The probe resolved 338 of 346 per-entry sprite references under this definition. State-specific frames, fields other than `Image`, and atlas packing remain unmeasured.

| Group | Layout hash | `ui.pak` | `update_c.pak` |
| --- | --- | --- | --- |
| SCR-01 | `0x7676fac8` | `0x00084e1a` · `Main` 750×550 · 0/22 · 10/10 | `0x43b1e181` · `Main` 750×550 · 0/22 · 10/10 |
| SCR-01 | `0x46ef3b3b` | `0x0008563c` · `Init` 800×400 · 0/29 · 0/0 | `0x43c0e9ec` · `Init` 800×600 · 0/27 · 0/0 |
| SCR-02 | `0xfb1b47c4` | `0x0008b0f1` · `SelRole` 800×1024 · 6/53 · 11/11 | `0x4a508369` · `SelRole` 800×1024 · 5/53 · 12/12 |
| SCR-02 | `0xa88348cf` | `0x0007ccd9` · `NewPlayer` 800×1024 · 5/41 · 11/11 | `0x4a3d40b4` · `NewPlayer` 800×1024 · 4/43 · 12/12 |
| SCR-03 | `0x3c652479` | `0x0005f581` · `Main` 360×400 · 51/76 · 21/22 | `0x54cdb4f4` · `Main` 530×500 · 56/82 · 22/26 |
| SCR-03 | `0x7a35dec6` | `0x0005ddec` · `MainHead` 380×500 · 11/12 · 4/4 | `0x45bc1330` · `MainHead` 380×500 · 14/15 · 4/4 |
| SCR-04 | `0x4b7593bb` | `0x0005d71b` · `MainHead` 228×400 · 12/30 · 11/11 | `0x4530f067` · `MainHead` 228×400 · 12/31 · 11/11 |
| SCR-04 | `0x0fd2045a` | `0x0005d249` · `MainHead` 223×310 · 8/20 · 8/8 | `0x288e1311` · `MainHead` 223×310 · 8/23 · 11/11 |
| SCR-05 | `0xc6f24499` | `0x0005ce86` · `MainHead` 232×421 · 11/11 · 4/4 | `0x05bfece8` · `MainHead` 460×391 · 10/10 · 4/4 |
| SCR-05 | `0xdb793830` | `0x0007519c` · `Main` 220×324 · 7/11 · 2/2 | — |
| SCR-05 | `0xedd10ced` | `0x000796a1` · `SkillBox_Jump` —×— · 1/1 · 0/0 | — |
| SCR-05 | `0x49ed0636` | `0x00079a7f` · `Main` —×— · 0/1 · 0/0 | — |
| SCR-06 | `0xa1b1d57c` | `0x00067573` · `wndMain` 150×170 · 8/19 · 13/13 | — |
| SCR-06 | `0x7d4f1e51` | `0x00067045` · `wndMain` 274×294 · 13/25 · 18/18 | — |
| SCR-07 | `0xbeade0c7` | `0x00066a27` · `WorldMap` 800×600 · 15/35 · 8/11 | — |
| SCR-08 | `0x30cd8627` | `0x000621ce` · `ImgMain` 560×354 · 2/5 · 3/3 | — |
| SCR-08 | `0x617a4d01` | `0x00061d95` · `ImgMain_Page` 552×346 · 10/23 · 3/3 | — |
| SCR-09 | `0x181bce67` | `0x0007fdce` · `Main` 313×0 · 1/61 · 5/5 | `0x43a25b8e` · `Main` 313×0 · 1/61 · 5/5 |
| SCR-09 | `0x701d2957` | `0x00088299` · `Main` 145×361 · 9/14 · 9/9 | `0x43b1dd46` · `Main` 145×361 · 9/14 · 9/9 |
| SCR-10 | `0xb2b0d28a` | `0x0004b014` · `Main` 165×225 · 1/7 · 2/2 | `0x43b20dd0` · `Main` 165×225 · 1/7 · 2/2 |
| SCR-10 | `0xa6e77a63` | `0x000875cf` · `Main` 232×391 · 35/41 · 12/12 | `0x43b20092` · `Main` 232×391 · 35/41 · 12/12 |
| SCR-11 | `0x69104ac6` | `0x00084241` · `Main` 281×411 · 3/33 · 6/6 | `0x458a60a7` · `Main` 281×411 · 3/36 · 7/7 |
| SCR-11 | `0x6b461df4` | `0x0007b918` · `Main` 232×391 · 1/11 · 6/6 | — |
| SCR-11 | `0x7bc72b99` | `0x0007b5f1` · `Main` 232×391 · 1/10 · 6/6 | — |
| SCR-12 | `0xff78f807` | `0x0008dd6d` · `Main` 285×386 · 34/41 · 10/10 | — |
| SCR-12 | `0x0fd376e4` | `0x0008d9fc` · `Main` 126×228 · 0/28 · 1/1 | — |
| SCR-12 | `0xf428b83a` | `0x00069b8f` · `Main` 600×453 · 6/8 · 4/4 | — |
| SCR-13 | `0xd869935d` | `0x00062b4a` · `Main` —×— · 16/31 · 17/17 | — |
| SCR-13 | `0x8bffef9a` | `0x000521e7` · `Main` 232×391 · 9/19 · 12/12 | — |

The login layout at `0x7676fac8` contains `Left_1024` and `Top_1024` in both archives. The update adds `Left_1280` and `Top_1280`. Role select has both pairs in the base copy and only the 1280 pair in the update. Role creation has the 1280 pair in the base copy and neither in the update. These are observed key names. The archive probe did not measure how the client applies them to display modes.

### Binding samples and parser gaps

These section names come from the archives. Where `._WndType` is absent, the parser supplies `WndWindow`. A default class records parser behavior, and the legacy widget class still has to be traced at its initializer.

| Group | Selected sections and conditions |
| --- | --- |
| SCR-01 | `Account`, `Password`, `Login`, and `Cancel` are present in both login copies. The login and login-background INIs have zero explicit widget types. The background uses the separate `Init` root and has zero explicit `Image=.spr` hits under this probe. |
| SCR-02 | `RoleIndex0`–`RoleIndex2` are `WndLabeledBtn` and `ScrollUp`/`ScrollDown` are `WndButton` in both role-select copies. `Ok` and `New` exist in role select. Role creation uses `Name` and `OK`. `Name` has no explicit widget type. |
| SCR-03 | `EquipPad` is `WndImage`. The separate frame has `BtnClose` as `WndButton` under `MainHead`. Both equipment copies report unresolved `ImgBook` and `BookTxt` parents (`Book`) and an unresolved `ImgObjectBoxAnqi` parent (`EquiptPad`). The update adds controls including `btnArtifact`, `btnCloseAttr2`, and `btnOpenAttr2`. |
| SCR-04 | `ItemBox` names `Main` as its parent in both main inventory copies, and neither resolves it. In the extension, `ItemBox` names `MainHead`. `TxtPageIndex` names missing `Fanye` in both main copies and the base extension. `BtnExBag` is `WndButton` in all four copies. |
| SCR-05 | The frame's `MainHead` is `WndImage` and `BtnClose` is `WndButton` in both archives. The no-route and movement pads each declare `SkillBox_Jump`. The QuickBar layout identity remains to be established separately. |
| SCR-06 | Both minimap layouts have `btnWorldMap` and `btnLargeMap` as `WndButton`. The compact layout has duplicate section `10` at line 170 and the larger layout has duplicate section `12` at line 189. |
| SCR-07 | The separate world map declares `btnWorldMap` as `WndButton`. `BtnViewMode_Normal_x`, `BtnViewMode_Enemy_x`, `BtnViewMode_Dropitem_x`, and `BtnViewMode_Showplace_x` name missing parent `WndMain`. The regional map shares the SCR-06 layouts under the [screen ledger](kui-type-and-config-inventory.md#screen-ledger). |
| SCR-08 | The main layout declares `ImgMain` as `WndImage`. The system-task page declares `ListIndex_Scroll_Btn` and `ScrollIndex_Btn` as `WndButton`. |
| SCR-09 | The left message pad declares `TabButton` as `WndLabeledBtn` in both archives. The separate chat centre declares `CloseBtn` as `WndButton` and `BtnFriend`, `BtnEnemy`, and `BtnReject` as `WndLabeledBtn`. See U-5 and U-6 below. |
| SCR-10 | `Options`, `ExitToSelGame`, and `ExitGame` in the Esc layout have no explicit type. The options layout declares `BtnWindowMode`, `BtnFullScreenMode`, `BtnMusicUp`, and `BtnSoundUp` as `WndButton` and `BtnOk`/`BtnCancel` as `WndLabeledBtn`. The identifiers alone leave the Rust settings contract open. |
| SCR-11 | Trade declares `BtnClose` and `BtnHelp` as `WndButton`. The stall management and buyer layouts have one explicitly typed section each, so the rest of their widget classes require initializer evidence. |
| SCR-12 | Team management declares `BtnBuildTeam` and `BtnInvite` as `WndLabeledBtn`. The team overview has zero explicit widget types. The guild main layout declares `BtnClose` as `WndButton` and `BtnTongMainPad_0`–`BtnTongMainPad_3` as `WndLabeledBtn`. The older guild manager is U-7. |
| SCR-13 | Storage and merchant both contain `ItemBox` with no explicit type. Storage declares `BtnSortOut` as `WndButton` and the merchant declares `BtnHelp` as `WndButton`. The modal layout and action bindings remain outside these two indexed windows. |

### Sprite and icon lookup

- **Layout sprites.** The current `PakSpriteSource::from_data_dir` excludes `update_c.pak` from its five archive names. The equipment update's `btnArtifact` hash `0x093ccca8` occurs in `update_c.pak` at index record `0x5650b244` and payload `0x5485983a`, outside the source's current mounts. The other distinct misses in this probe were equipment `0xdb5910d3`, `0xbf913d5a`, and `0x8149a2a5`, and world map `0x9d26451b`, `0x5fa38ded`, and `0x1c0b81c7`. The independent index scan returned zero matches for those six hashes in the 15 files inspected. This result covers direct hashes of the recorded `Image` bytes.
- **Item icons.** `ItemTemplate::resource_path` stores the raw bytes from one-based column 19, consistent with the [item table evidence](item-template-catalog.md). In the sampled tables, `PakSpriteSource::contains` matched `1656/1704` weapon, `2249/2737` cloth, `2614/3554` ring, and `326/342` usable rows whose column 19 ends in `.spr`. These are row counts and index membership checks. The separate `surface.txt` schema is covered in the item table evidence.
- **Skill icons.** The decoded `skills.txt` had 61 columns, no `Ui` or `Icon` header, and zero cells ending in `.spr`. The separate `skill_res.txt` had 44 columns and `Icon` at one-based column 37. It had 786 `.spr` values. Direct hashing and adding one leading backslash each produced zero matches in the current sprite source. The values include bare filenames. The resource prefix and the mapping from skill IDs to renderable sprite keys still need verification. The native table openers are recorded in [skill definition evidence](skill-data-and-level-resolution.md#skill-definition-loading).

## Native loader probes

In the measured executable regions, the file offset is `VA − 0x00400000`. In the `Shiina.dll` `.text` ranges below, it is `VA − 0x10000c00`. The REA section-header record is `ev_b60246779ce0be25d3d9fe7fbe5ce474ba8287d78e6c347abf4ab427ef90339d`.

| Probe | Static finding | Remaining verification |
| --- | --- | --- |
| U-5 | `0x006678c1` tests byte `[eax+0x1ddd]`. Zero selects the right-hand literal at `0x0088da98`, and nonzero selects the left at `0x0088daac`. Both branches converge on the same INI open at `0x006678ef`. A zero return jumps to cleanup at `0x0066791b`. The computed right-hand hash `0xd0d93fcd` is absent from all 15 scanned indexes. The constructed loose path was absent under the client root and its `UserData` directory. | Observe both branches in a running offline profile. Capture the actual theme path, active resolver mode, and return value. |
| U-6 | `0x006844e0` obtains the theme at `0x00684620` and calls `0x00684250` at `0x0068462a`. The helper checks global `0x00bb90e8`, formats the GBK literal at `0x0088f7bc` (`%s\聊天主窗口.ini`), and opens the result at `0x006842bd`. A nonzero handle is passed to `0x00683c30`. The expanded path gives `0x701d2957`, which the index scanner found in `ui.pak`, `update_c.pak`, and `shiina.pak`. Both audit copies parse and all nine measured sprite references decode. | The static layout identity is established. The live global condition and selected archive are covered by U-8. |
| U-7 | `0x006ed7ac` pushes the literal at `0x00894eb0` and opens the formatted path at `0x006ed7d6`. A zero result jumps to cleanup at `0x006edde2`. The old manager hash `0xa77e2617` is absent from the 15 scanned indexes, and the probed loose paths were absent. The guild main hash in SCR-12 is a separate route. | Invoke the named older manager in a controlled offline profile and capture the theme, resulting path, and returned handle. |
| U-8 | The captured thunk at `0x0085f198` contains `0x100c6820`, the `Shiina.dll` export for `g_OpenIniFile`. Its resolver at `0x100c3f10` conditionally orders disk and archive lookups using `0x101fbcdc`. The PAK lookup at `0x100ccaa0` walks the loaded array from index zero and returns on the first hit. The local `package.ini` lists `update_c.pak` at slot 2 and `Ui.pak` at slot 6. The independent scan confirms the shared login hash `0x7676fac8` and base-only `0xff78f807` under those configured mounts. | Capture the loaded package order, resolver mode, and selected source for both hashes and the right-chat miss. The static file lists and archive algorithm establish the predicted order for that configuration. |

## Reproduction

1. Verify the artifact hashes and run `cargo test -p jx2-ui --test real_ui_pak_tests`. Take the distinct layout hashes from the linked screen ledger and add `0x701d2957`. Open the two archives individually with `PakArchive::open`. For each present `find_entry`, read with `read_entry`, parse with `parse_layout`, and build with `UiTree::from_layout`. Compare section-name/class pairs across copies and count parser warnings using `LayoutWarning::is_severe`.
2. In each parsed layout, enumerate `WidgetDef::explicit` entries whose key is `Image` and whose value ends in `.spr`. Preserve the raw path bytes and deduplicate by `hash_bytes` within an archive entry. Probe `PakSpriteSource::contains` and `frame(SpriteKey::from_path_bytes(path, 0))` for each hash.
3. Independently read each local PAK's little-endian entry count at file byte 4 and index start at byte 8. Scan the first DWORD of every 16-byte index record. This scan covered 129,077 records in 15 files. Decode the NUL-terminated GBK literals at the indicated executable VAs and check the constructed paths under the client root and `UserData`. Use `objdump -d -M intel` with the given VA bounds and `objdump -p` for the DLL export.
4. For table checks, mount `update_c.pak`, `settings_c.pak`, and `settings.pak` in that order with `Vfs` in `FindFileMode::PakFirst`, then read the bytes with `jx2_data::load_tab_bytes_from_vfs`. Split headers and cells by tabs, count the `.spr` suffixes, and test hashes with the same sprite source.

## Addendum (2026-12-01) — Startup profile, loader outcomes, and skill icons

The results below supersede the runtime questions in U-5 through U-8 and the skill-icon prefix gap above for the pinned install. The original two-archive measurements remain applicable to their explicit fixture.

### Package order and theme

- **Observed in the executable.** REA/Ghidra `ev_1e93d64ac8c86a696aed93e731aa41524132b763efbbf6ab5c888ecff52065a9` and `objdump` at `0x00401f1b..0x00401f74` show startup passing `\EoPiVIP.ini`, `Package`, and `0` to thunk `0x0085f188`, which resolves to `Shiina.dll` VA `0x100c3e30`. On success, `0x00401f6e` calls `g_SetFindFileMode(0)` through `0x0085f184`. Under mode zero, `g_OpenFile` at `0x100c3f10` tries the loose-file branch followed by the mounted PAK branch when both open arguments are zero. The PAK list reader at `0x100cccb0` reads numbered INI keys in ascending order, appends successful opens at `0x100cce80`, skips failed archive opens, and terminates at the first absent or empty key. `0x100ccaa0` searches the resulting array in insertion order.
- **Observed in the installed files.** `EoPiVIP.ini` SHA-256 `3b61152f65699c73b0e781fc4ccfa94046b617c288de44d73eb919b8beedcd83` and `shiina.pak` SHA-256 `d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b`. Slots 0, 2, 3, and 8 name `shiina.pak`, `update.pak`, `update_c.pak`, and `ui.pak` respectively. Slots 4 and 15 refer to absent archive files. A disk-first replay of the 14 present mounts selected `shiina.pak` for `\Ui\Setting.ini` (`0x6fcaa162`, payload `0x017aaae8`). The root has no loose copy at that virtual path. The selected `[Theme] 0_Path` bytes are `b5 da c8 fd b0 e6` (`第三版`).
- **The local resource check preserves the startup package list.** `0x006583a0` reads `[LocalResourceCheck] CRCcode` and `FileName` from the same settings handle and passes zero for both optional override arguments at `0x0065841a`. `0x00658250` can replace the root or mount an alternate INI when those arguments are supplied. On the traced call they are both zero. The selected file `0xccfceaf7` is in `shiina.pak` at payload `0x01ee2988`. Its 1,341 bytes give CRC-32 `3473522042`, equal to the configured value. The integrity function reaches `Shiina.dll!Misc_CRC32` at `0x100d26c0` through `0x007a9eba` and IAT `0x0085f040`. REA records `ev_4c930b1a57b177b6044acc329ad019ad43e0bd35887d8f4e4b8192dc7f04baf8` and `ev_bb6ea462ed29a221eb3a1d1feb33b91f5c855e2f7bac186cc1d8851207eb37ef` corroborate the call and optional branches.

| Probe | Result for the installed startup profile |
| --- | --- |
| U-5 | World assembly calls the chat-pad constructor at `0x00669dc9`. `0x00667e44` writes `1` to the selector at `+0x1ddd` before `0x00669ac7` calls the first layout loader. The startup and refresh loaders at `0x00669265` and `0x006678c1` choose the left layout (`0x181bce67`, `shiina.pak`) when the selector is in its initialized state. An executable scan for the field displacement found those two reads and the constructor write. For the zero selector, both loaders make one open of `0xd0d93fcd` and skip layout initialization on a null handle. The themed right-hand file misses all installed PAK indexes and both probed loose paths. REA `ev_1e023d4dd4819b34932f6943d2967ae93a94ec5090b69e5d29da6f9b6e492bc7` and `ev_0a7916feec5492ae22ba5b59981d178f65460dc8caaa728e7283e14faaf3c346`. |
| U-6 | When the secondary chat centre exists, the layout lookup at `0x006842bd` resolves `0x701d2957` from `shiina.pak`. This path is separate from the two message-pad variants. |
| U-7 | The named guild dispatch at `0x0064b58f` reaches the older manager opener at `0x006efc50` where its creation conditions hold. Its initializer gets the same theme at `0x006ef456`, then calls `0x006ed760`. The old layout hash `0xa77e2617` misses all installed PAK indexes and both probed loose paths. The null branch at `0x006ed7e7` skips widget initialization. The parent continues to its registration call at `0x006ef468` without substituting the guild-main layout. REA `ev_a5451d30da6bef107114d6ae0d0435a6cc6a55ca3f6cc9a70c640ff0f82dd21c` and `ev_14c70d3a7df7583e84a833964e5bda3888925806d22847e435d3b461d2d59cf1`. |
| U-8 | With the real package list, login `0x7676fac8` comes from slot 0 `shiina.pak` (payload `0x017dfeed`), party management `0xff78f807` from slot 8 `ui.pak` (payload `0x0008dd6d`), and the right-chat probe misses. `update_c.pak` precedes `ui.pak` in the two-archive fixture, and both follow `shiina.pak` in the startup profile. |

### Slot bindings and skill icons

- **QuickBar.** `0x0067b072` references `主界面-快捷栏.ini` and opens the themed path at `0x0067b09e`. It hashes to `0xf6ac8088`, selected from `shiina.pak` index record `0x024b42ca` and payload `0x0247e56c`. The INI parses with 21 sections, six explicit types, and zero warnings. The initializer binds `SubBar`, `BarPageNum`, `BarLock`, `BarUnlock`, `BarBox_0`, and `BarSpecialNum_0`. The separate upper-bar literal at `0x0088ed1c` hashes to `0x5942a580` and missed the scanned indexes. REA `ev_ce7417d82197026803160f64aa45b611190050ad5059a642d1c0fccabd739e7c`.
- **Login controls.** The login initializer binds `Account` to `this+0x1c8`, `Password` to `this+0x300`, `Login` to `this+0x618`, and `Cancel` to `this+0x844`. Constructor calls at `0x006619e0` and `0x006619f0` set vtables `0x0088a98c` and `0x0088ccd4`, whose RTTI names identify `KWndEditLenT` specializations. The calls at `0x00661a00` and `0x00661a10` set vtable `0x00897654`, whose RTTI name is `KWndButton`. These native bindings explain the untyped login sections. REA `ev_732232d71ccbb0dc1395952177bef8512bc70e79943da57705914fb0fc58fbdb`. For each vtable, read the complete-object locator pointer at `vtable−4`, the type descriptor pointer at `locator+12`, and its name at `descriptor+8`.
- **Skill icon source.** Startup selects `skill_res.txt` from `shiina.pak` at payload `0x021a8b9c`. After the project's table loader applies the profile's selected transformation, the result is 704,011 bytes, with `ID` in column 1 and `Icon` in column 37. The loader at `0x00463433..0x0046346c` looks up the decimal skill ID and stores the raw `Icon` field at resource-record offset `+0x5b4`. At `0x004669b9..0x004669d2` the renderer concatenates the raw field with `\uimage\技能图标\` from VA `0x008651e4`. The prefix in hex is `5c75696d6167655cbcbcc4dccdbcb1ea5c`. All 837 rows with a `.spr` value indexed and decoded frame zero when measured with both the five-archive sprite source and the 14 present startup archives. IDs 1 and 3 give `0xc4f6715e` and `0x4d6b3b36` respectively, independently located in `uimage.pak`. REA `ev_75766dab1c839bce035363d72b3fdfd8ff8efce7b536cbd55fa9a40b240b248f` and `ev_20330f702c2bff6f77f67b6d0c6fb365fd790327ef64c15234e2a0a54f91bd25`.
- **Empty skill icon field.** The zero-length branch at `0x004669dd` copies the literal at `0x00865200`. It hashes to `0xf2acbb6d`, which missed the startup source and the independent scan of all 15 local PAK indexes. The fallback path is established. Its rendered appearance is unmeasured.

The active-profile parser replay covered all 29 earlier hash rows plus the QuickBar. All 30 selected entries built a widget tree with zero severe warnings. Eleven non-severe warnings persisted in five entries. This replay covers package selection and parser behavior. The original audit still needs full per-screen widget and action binding coverage.

To reproduce, pin the profile file and `shiina.pak` identities above, add present archives in numbered `[Package]` order to `Vfs` in `DiskFirst` mode, and resolve `\Ui\Setting.ini`. Check the first hit for each hash with `PakArchive::find_entry` and repeat the independent raw index scan. Use the native GBK prefix bytes with `SpriteKey::from_path_bytes` and call `frame` for each `skill_res.txt` icon row. Inspect `Shiina.dll` `0x100cccb0..0x100ccef3` and `0x100ccaa0..0x100ccae7` for the native list and search loops. The REA DLL section-header record is `ev_7d21d7121bf0ef6ba3c26e954a301dcd36176fb7460e80f4af48d9ac31196490`.
