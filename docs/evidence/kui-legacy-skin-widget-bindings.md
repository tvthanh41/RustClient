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


## Addendum (2026-12-02) — Complete 13-group widget bindings, sprite catalog, and TASK-15-24-01..06 prerequisite contracts

This addendum completes the 13-group widget-binding, resolution-override, parent/sub-panel, and sprite/image catalog audit across all **51 audited legacy layouts** (30 primary/child layouts + 21 newly verified sub-panels/modals) plus the **23 `SCR-05` route skill trees**, and records the verified layout-hash and binding contracts and explicit open gates (`U-2`, `U-9`, `U-10`) for `TASK-15-24-01` through `TASK-15-24-06`.

- **Confidence:** Observed for all decoded PAK layout entries, `EoPiVIP.ini` / `update_c.pak` / `ui.pak` comparisons, `PakSpriteSource` / 14-PAK index hits, and `z_unpacked.exe` disassembly (`KWndWindow::Init`, `KWndImage::Init`, and `KUi*` constructors / `LoadScheme` functions). Derived for Rust screen-host mapping contracts.
- **Registry check:** Zero unknown `._WndType` values occur across all 51 audited layouts against `crates/jx2-ui/src/widgets/registry.rs`.

### Archive precedence, parser gaps, and resolution override mechanics (Observed)

1. **Archive precedence (`shiina.pak` > `update.pak` > `update_c.pak` > `ui.pak`):** Under the pinned `EoPiVIP.ini` mount order (`0:shiina.pak`, `2:update.pak`, `3:update_c.pak`, `8:ui.pak`), `shiina.pak` wins whenever present. Across the 13 audited layouts where `shiina.pak` and `update_c.pak` differ (`0x7676fac8`, `0x46ef3b3b`, `0xfb1b47c4`, `0x3c652479`, `0x7a35dec6`, `0xc75537f6`, `0x4b7593bb`, `0xf6ac8088`, `0x181bce67`, `0xf9a4d907`, `0xb2b0d28a`, `0xa6e77a63`, `0x9e4a9744`), 12 of 13 `shiina.pak` entries are byte-for-byte identical to `ui.pak`; only `0xb2b0d28a` (`ESC打开的界面.ini`) differs by 1 byte (`shiina.pak` 1,858 B vs `ui.pak` 1,859 B vs `update_c.pak` 1,847 B). Conversely, all 22 non-default `SCR-05` route skill trees present in `shiina.pak` differ from `ui.pak` (updated `SkillNum` counts, e.g., `0xfe3e39f6` has `SkillNum=15` in `shiina.pak` vs `12` in `ui.pak`).
2. **Untyped layout loader gap:** `LayoutLoader::from_pak` (`crates/jx2-ui/src/shell/loader.rs:32`) drops every archive entry where `doc.stats().typed == 0`. That filter silently drops 4 primary layouts: `0x7676fac8` (Login, 0/22), `0x46ef3b3b` (LoginBg, 0/29), `0x49ed0636` (SkillTree, 0/1), and `0x0fd376e4` (TeamOverview, 0/28). `TASK-15-24-01` must load registered legacy hashes directly via `PakArchive::read_file_by_hash` / `parse_layout` without filtering `typed == 0`.
3. **Sprite mount gap:** `PakSpriteSource::PAK_NAMES` (`crates/jx2-ui/src/render/sprites.rs:62`) mounts only 5 archives (`uimage.pak`, `image.pak`, `spr.pak`, `ui.pak`, `resource.pak`), omitting `shiina.pak`, `update.pak`, and `update_c.pak`. This misses `update_c.pak`-only `btnArtifact` (`0x093ccca8`) and `shiina.pak` overrides.
4. **Native `KWnd*` class overrides:** Many required interactive widgets either omit `._WndType` (defaulting to non-interactive `WndClass::WndWindow` in `parse_layout`) OR declare `._WndType=WndText` in the INI while instantiated in C++ as `KWndEditLenT` or `KWndList` (notably `EditCount`/`TxtGold`/`TxtSilver`/`TxtCoin` in `KUiTradeConfirm*` modals, `Password`/`NewPassword`/`NewPassConfirm` in `KUiSetNewPassword`, and `ListMember`/`ListNearby` in `KUiTeamManage`).
5. **Resolution override mechanics (`z_unpacked.exe` `KWndWindow::Init` `0x0063a8b0..0x0063ab31`, `KWndImage::Init` `0x00691070`):**
   - **Property-suffix stage (`0x0063a94e..0x0063a9f5`):** Queries active viewport `(width, height)` via `0x006386d0`. When `width == 1024 (0x400)`, overrides `Left`/`Top` from `Left_1024` (`0x0088ab68`) / `Top_1024` (`0x0088ab5c`); when `width == 1280 (0x500)`, from `Left_1280` (`0x0088ab50`) / `Top_1280` (`0x0088ab44`); when `width == 1920 (0x780)`, from `Left_1920` (`0x0088ab38`) / `Top_1920` (`0x0088ab2c`).
   - **Section-suffix + `AutoAglin` stage (`0x0063a9f5..0x0063ab31`):** When `AutoAglin != 0` (`0x0088ab20`), maps display mode `1` (`height == 768` or `709`), `2` (`width == 1280`), or `3` (`height == 1080` or `999`), applies `XAglinType` (`0x0088ab14`) / `YAglinType` (`0x0088ab08`) scaling relative to `800×600` via `0x00639f90`, and formats `"%s_%02d"` (`0x0088aa94`) to override `Left`/`Top` from `[<section>_01]`, `[<section>_02]`, or `[<section>_03]`. `KWndImage::Init` (`0x00691044..0x00691096`) also reads `"Image"` from `[<section>_01..03]` under the same `AutoAglin` mode.

---

### Complete per-group widget bindings, parent/sub-panel relationships, and resolution overrides (`SCR-01`–`SCR-13` + Shared Modals)

#### `SCR-01` — Login, Login Background, and Realm Select (`TASK-15-24-02`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x7676fac8` | `登陆.ini` | `shiina.pak` (`== ui.pak`) | Same sections; `Image18` adds `1280`/`1920` keys | `Main_SRD` (`Main` 750×550) | Standalone login window (`KUiLogin`) | `Image18` has `Left_1024`/`Top_1024` (`update_c` adds `Left/Top_1280`, `Left/Top_1920`). 0/22 typed. |
| `0x46ef3b3b` | `登陆过程背景窗口.ini` | `shiina.pak` (`== ui.pak`) | Swaps `.jpg` assets; drops `Login6_02`/`03` | `Init` (800×400; `uc` 800×600) | Background behind login/role screens (`KUiLoginBackGround`) | Uses `_01`/`_02`/`_03` sections for 1024/1280/1920 `.jpg` backgrounds (**`U-9`**). 0/29 typed. |
| `0x2a89b2eb` | `选服务器.ini` | `shiina.pak` (`== update_c` `== ui`) | Identical across all 3 | `Main` (789×600) | Realm/server selection (`KUiSelServer`), opened from `btnBackSvrSel` | No resolution suffixes. 3/13 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x7676fac8` | `Main` / `Main_SRD` | *(implicit)* | `KWndWindow` (`+0x1c8` / `KUiLogin` `0x006619a0`, `0x00661ec0`) | `25,26,750×550` | Login root backdrop |
| `0x7676fac8` | `Account` | *(implicit)* | `KWndEditLenT<32>` (`+0x1c8`) | `367,370,115×17` | `AccountEdit` |
| `0x7676fac8` | `Password` | *(implicit)* | `KWndEditLenT<512>` (`+0x300`) | `367,397,115×16` | `PasswordEdit` |
| `0x7676fac8` | `Login` | *(implicit)* | `KWndButton` (`+0x618`) | `204,514,169×23` | `LoginSubmit` |
| `0x7676fac8` | `Cancel` | *(implicit)* | `KWndButton` (`+0x844`) | `379,514,169×23` | Cancel / back |
| `0x7676fac8` | `Remember` / `Remember_SRD` | *(implicit)* | `KWndButton` (`+0xa70`) | `356,420,15×15` | Remember-account toggle |
| `0x7676fac8` | `MiniKeyboard` / `MiniKeyboard_SRD` | *(implicit)* | `KWndButton` (`+0xec8`) | `446,420,15×15` | Virtual keyboard toggle |
| `0x7676fac8` | `btnBackSvrSel` | *(implicit)* | `KWndButton` (`+0x24e8`) | `304,330,140×19` | Open `KUiSelServer` (`0x2a89b2eb`) |
| `0x7676fac8` | `LastSelList` | *(implicit)* | `KWndList` (`+0x23ac`) | `298,120,200×210` | Recent realm list |
| `0x7676fac8` | `SelItemImage` | *(implicit)* | `KWndImage` (`+0x2084`) | `-,-,184×25` | Realm list selection highlight |
| `0x7676fac8` | `Image18` | *(implicit)* | `KWndImage` (`+0x2218`) | `-23,-23,200×120` | Age rating `.jpg` (**`U-9`**) |
| `0x7676fac8` | `txtRememberBtn` / `txtMiniKeyboardBtn` | *(implicit)* | `KWndLabeledButton` (`+0x1884` / `+0x1af8`) | `301,416,50×15` / `412,416,38×15` | Checkbox labels |
| `0x46ef3b3b` | `Init`, `Login`..`Login6` (+ `_01..03`) | *(implicit)* | `KUiLoginBackGround` (`0x006591e0`, `0x0065961d`) | `0,0,800×400` / `800×600` | Full-screen `.jpg` backdrop (**`U-9`**) |
| `0x46ef3b3b` | `VersionText` | *(implicit)* | `KWndText` | `720,10,80×24` | Client version label |
| `0x2a89b2eb` | `Main` | *(implicit)* | `KUiSelServer` (`0x00660970`, `0x00660b00`) | `5,5,789×600` | Realm-select root |
| `0x2a89b2eb` | `RegionList`, `NewList`, `ServerList` | *(implicit)* | `KWndList` (`+0x308`, `+0x1d0`, `+0x440`) | `10,130,556×420` / `20,40,750×50` / `587,160,187×380` | Region / featured / realm lists |
| `0x2a89b2eb` | `SelRegionText` | `WndText` | `KWndTextLenT<32>` (`+0x70c`) | `580,131,186×14` | Selected region header |
| `0x2a89b2eb` | `SelItemImage` | *(implicit)* | `KWndImage` (`+0x578`) | `-,-,184×25` | Highlight sprite |
| `0x2a89b2eb` | `Scroll` / `Scroll_Btn` | *(implicit)* | `KWndScrollBar` (`+0x898`) | `0,0,0×0` / `0,0,7×9` | Realm list scrollbar |
| `0x2a89b2eb` | `Login`, `Cancel` | *(implicit)* | `KWndButton` (`+0xc78`, `+0xea4`) | `192,561,169×23` / `380,561,169×23` | Confirm realm / back |
| `0x2a89b2eb` | `BtnNextPage`, `BtnPreviousPage` | `WndLabeledBtn` | `KWndLabeledButton` (`+0x1304`, `+0x1578`) | `483,523,76×19` / `395,523,76×19` | Page controls |

#### `SCR-02` — Role Select and Role Create (`TASK-15-24-02`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0xfb1b47c4` | `选游戏存档人物.ini` | `shiina.pak` (`== ui.pak`) | Drops `SelRole` & `LifeTime` `Left/Top_*`, `ImgBg`, `SelRole_01`, `RoleTransfer0..2`; adds `LifeTime_02/03`, `btnAgreeMent`, `txtAgreeMent`, `btnYHXY` | `SelRole` (800×1024) | Standalone (`KUiSelPlayer`); reads `\ui\common\role_resource.ini` (`0x9080eb56`) | `SelRole`, `LifeTime`, `VirtualBtn` have `Left/Top_1024/1280/1920` (`shiina`/`ui`); `Ok_01..03`, `ModelPos_01..03`, `LifeTime_01..03` |
| `0xa88348cf` | `新建角色.ini` | `update_c.pak` (`== ui.pak`) | Identical | `NewPlayer` (800×1024) | Opened from `KUiSelPlayer` (`New`) (`KUiNewPlayer`); reads `0x9080eb56` | `_01..03` on `imgbackname`, `Name`, `ModelPos`, `btnTurnLeft`, `btnTurnRight`, `LifeTime` |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0xfb1b47c4` | `SelRole` | *(implicit)* | `KWndWindow` (`KUiSelPlayer` `0x0065d980`, `0x0065e900`) | `0,166,800×1024` | Role-select root |
| `0xfb1b47c4` | `Player0`..`Player2` | *(implicit)* | `KWndButton[3]` (`+0x1ca0`) | `660,38/112/186,123×74` | Role card click targets |
| `0xfb1b47c4` | `Name0..2`, `Level0..2`, `LoginOrDeleteTime0..2`, `Freeze0..2` | *(implicit)* | `KWndTextLenT<32>[]` (`+0xac4`) | Inside `Player0..2` | Role row text fields |
| `0xfb1b47c4` | `RoleIndex0`..`RoleIndex2` | `WndLabeledBtn` | `KWndLabeledButton` | `662,34/107/182,15×15` | Role index radio buttons |
| `0xfb1b47c4` | `ScrollUp`, `ScrollDown` | `WndButton` | `KWndButton` (`+0x2e00`, `+0x302c`) | `706,273,15×15` / `728,273,15×15` | Scroll role list |
| `0xfb1b47c4` | `Ok`, `Cancel`, `New`, `Del`, `Transfer` | *(implicit)* | `KWndButton` (`+0x2324`, `+0x2550`, `+0x277c`, `+0x29a8`, `+0x2bd4`) | `293,387,169×23` / `663,373/290/314/338,122×20` | Enter / Back / Create / Delete / Transfer |
| `0xfb1b47c4` | `btnTurnLeft`, `btnTurnRight`, `VirtualBtn` | *(implicit)* | `KWndButton` (`+0x3484`, `+0x36b0`, `+0x3258`) | `245/500,500,17×26` / `300,-93,160×400` | 3D preview rotation (**`U-2`**) |
| `0xfb1b47c4` | `ModelPos` (+ `_01..03`), `ImgHover`, `ImgSelected`, `LifeTime`, `PicFrame` | *(implicit)* | `KWndImage` (`+0x4d20`, `+0x4eb4`), `KWndTextLenT<250>` (`+0x464`), `KWndPicFrameShadow` (`+0x57c4`) | `365,240` / `0,0,123×74` / `20,-150,600×18` | Preview anchor (**`U-2`**), hover/selection frames, status text |
| `0xa88348cf` | `NewPlayer`, `ImgBorder`, `imgbackname` (+ `_01..03`) | `WndImage` (`imgbackname`) / *(implicit)* | `KWndImage` (`KUiNewPlayer` `0x0065bfb0`, `0x0065c7c0`; `+0x1194`, `+0x18b8`) | `0,0,800×1024` / `7,155,800×1024` / `270,555,180×21` | Create-role root & frames |
| `0xa88348cf` | `Name` (+ `_01..03`) | *(implicit)* | `KWndEditLenT<32>` (`+0x1328`) | `320,559,120×14` | Role-name input |
| `0xa88348cf` | `OK`, `Cancel` | *(implicit)* | `KWndButton` (`+0x1460`, `+0x168c`) | `665,513,122×20` / `665,541,122×20` | Confirm create / back |
| `0xa88348cf` | `ManNormal`, `ManStrong`, `WomanSexy`, `WomanAmoretto` | *(implicit)* | `KWndButton[]` (`+0x20d4`) | `664,188/263/338/414,124×74` | Body-type selector (`0..3`) |
| `0xa88348cf` | `btnTurnLeft`, `btnTurnRight`, `VirtualBtn`, `ModelPos` (+ `_01..03`), `OnSelBgImg`, `LifeTime`, `PicFrame` | *(implicit)* | `KWndButton` (`+0x1c78`, `+0x1ea4`, `+0x1a4c`), `KWndImage` (`+0x650`), `KWndTextLenT<250>` (`+0x494`), `KWndPicFrameShadow` (`+0x2e9c`) | `376/350,526,15×15` / `300,100,160×400` / `365,240` | Preview controls (**`U-2`**), tooltip frame |

#### `SCR-03` — F3 Equipment, Attributes, and Basic Info (`TASK-15-24-03`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x7a35dec6` | `主界面-玩家信息分页-公用底图.ini` | `shiina.pak` (`== ui.pak`) | Adds `MainHead_01..03` | `MainHead` (380×500) | Parent frame (`KUiPlayerInfoFrame`) hosting `KUiEquipPad` & `KUiPlayerInfoPad` | `update_c` adds `MainHead_01..03`. 11/12 typed (`shiina`). |
| `0x3c652479` | `主界面-玩家信息分页-属性装备.ini` | `shiina.pak` (`== ui.pak`) | Root expands `360×400` → `530×500`; adds `btnIncuse`, `btnArtifact`, `AttributePad2`, `btnCloseAttr2`, `btnOpenAttr2`, `TextAttrs2` | `Main` (360×400; `uc` 530×500) | Tab child inside `0x7a35dec6` (`KUiEquipPad`) | `RoleDetail_01`. Dangling parents: `ImgBook`/`BookTxt` → `Book`; `ImgObjectBoxAnqi` → `EquiptPad`. `Obj_13..16` absent in INI. |
| `0xc75537f6` | `主界面-玩家信息分页-基本.ini` | `shiina.pak` (`== ui.pak`) | Same sections; 2-byte diff | `Main` (0×0, sprite-sized) | Sibling tab inside `0x7a35dec6` (`KUiPlayerInfoPad`, resolves `U-3` layout source) | `txtCharm` typo `Top=415;363`. Uses `#Image=` (commented out) on `btnCharmDetail` / `____btnFightTeam`. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x7a35dec6` | `MainHead`, `WndTitle`, `WndSubTitle`, `WndLabel` | `WndImage` / *(imp)* / `WndText` | `KUiPlayerInfoFrame` (`0x00706f00`, `0x007067e0`) | `1,55,380×500` / `0,8,340×16` | Frame backdrop & title |
| `0x7a35dec6` | `BtnClose`, `BtnHelp`, `BtnInfoPad_0..5` | `WndButton` / `WndLabeledBtn` | `KWndButton`, `KWndLabeledButton` | `357,5,23×19` / `337,5,17×17` / `5..309,31,75×20` | Close, help, page tabs |
| `0x3c652479` | `Main`, `EquipPad`, `PageUnderwear` | `WndImage` / *(implicit)* | `KUiEquipPad` (`0x00737004`, `0x00735800`/`0x00736840`) | `10,57,360×400` / `0,0,360×374` | Equipment pad container |
| `0x3c652479` | `Obj_0..12`, `Obj_17..28` (`._Parent=PageUnderwear`), `Obj_Effect_21..23` | `WndWindow` / `WndImageEffect` | `KWndObjectBox[]` (`+0x414`), `KWndImageEffect` (`+0x5e64`) | `36×36` or `32×32` slots | Equipment slot boxes (`25` slots in INI) |
| `0x3c652479` | `AttributePad` (+ `uc` `AttributePad2`) | *(implicit)* | `KWndImage` (`+0x210c`) | `368,-58,178×506` | Stat-allocation sub-panel |
| `0x3c652479` | `TextAttrs` (+ `uc` `TextAttrs2`), `TxtCurLevelExp`, `TxtNextLevelExp` | `WndText` | `KWndText` (`+0x210`, `+0x88c`) | `18,13,180×12` / `18,388/406,255×14` | Stat values & EXP labels |
| `0x3c652479` | `AddAttrBtns`, `DecAttrBtns`, `BtnAttribPointModifyOK`, `BtnAttribPointModifyCancel` | `WndButton` / *(imp Cancel)* | `KWndButton` | `124,320,13×13` / `139,270,13×13` / `135/113,410,22×15` | Stat +/- and Confirm/Cancel |
| `0x3c652479` | `LevelUpBtn`, `LevelUpFairBtn`, `btnLeftPearl`, `Bntzouzuang`, `Bntyouzuang`, `BtnForceUnlock`, `BtnItemUnlocking`, `PetView` | `WndLabeledBtn` / `WndButton` / `WndNpcView` | `KWndLabeledButton` (`+0x181c..`), `KWndButton` (`+0x13b4`, `+0x15e0`), `KWndNpcView` (`+0x60e8`) | Various | Level-up, rotate model, lock indicators, pet view |
| `0x3c652479` | `imgElement_0..4`, `txtElementAttack_0..4`, `txtElementDefend_0..4` | *(implicit)* | `KWndImage`, `KWndText` (`+0x7bc`) | `80..260,314,16×16` | Five-element icons & values |
| `0xc75537f6` | `Main`, `SelfPic`, `Name`, `Level`, `Reputation`, `Faction`, `Tong`, `TongTitle`, `PKValue`, `TitleList` | `WndImage` / `WndText` / *(imp)* / `WndList` | `KUiPlayerInfoPad` (`0x00787750`, `0x007875b0`) | `0,53,0×0` (sprite) | Character identity & title selector |

#### `SCR-04` — F4 Inventory, Extension Bag, and Item Lock Selector (`TASK-15-24-03`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x4b7593bb` | `主界面-物品栏.ini` | `shiina.pak` (`== ui.pak`) | Adds `MainHead_03` | `MainHead` (228×400) | Primary inventory (`KUiItem`) | Dangling parents: `ItemBox` → `Main`; `TxtPageIndex` → `Fanye`. `CloseBtn` & `BtnHelp` have `0×0` dims (sprite-sized). |
| `0x0fd2045a` | `主界面-物品栏-扩展.ini` | `update_c.pak` (`== ui.pak`) | Identical | `MainHead` (223×310) | Extension bag sub-panel (`KUiItem` `0x006c2126`) | `ItemBox` → `MainHead`. Adds `BtnPrevPage`, `BtnNextPage`, `ItemBoxbg`. |
| `0xb0809fc5` | `物品锁定选择.ini` | `update_c.pak` (`== ui.pak`) | Identical | `Main` (199×104) | Lock-action selector modal (`KUiItemLockOp`, opened by `BtnLock` at `0x006c2385`) | Sort confirmation uses shared `0x6c932e86` (`提示.ini`). |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x4b7593bb` | `MainHead`, `ImgDitu0..4`, `WndTitle` | *(imp)* / `WndImage` | `KUiItem` (`0x006c2ef0`, `0x006bff50`/`0x006c2050`) | `571,160,228×400` | Bag frame & button slots |
| `0x4b7593bb` | `ItemBox` | *(implicit)* | `KWndObjectMatrix` (`+0x435c`, `0x006c007f`) | `12,68,205×246` | Bag grid (`ShadowFileName` `0x3d25426e`) |
| `0x4b7593bb` | `CloseBtn`, `BtnHelp`, `SortOutItem`, `OpenStatusBtn`, `MakeStallBtn`, `BtnSeparateItem`, `BtnExBag`, `BtnLock`, `BtnPassword` | *(imp)* / `WndButton` (`BtnExBag`) | `KWndButton` (`+0x4514`, `+0x4740`, `+0x2c54`, `+0x2a28`, `+0x2e80`, `+0x30ac`, `+0x32d8`, `+0x3e74`, `+0x40a0`) | `23×26` toolbar buttons (`34` top) | Close, help, sort, F3, stall, split, ext-bag, lock, password |
| `0x4b7593bb` | `TxtWeight`, `TxtGold`, `TxtSilver`, `TxtCopper`, `txtLowYinPiao`, `txtJinJuan`, `txtYinJuan`, `TxtExBagID`, `TxtPageIndex` | `WndText` / *(imp)* | `KWndText` (`+0x1a0..+0x1b98`) | `y=320..380` | Weight, currencies, ext-bag page |
| `0x0fd2045a` | `MainHead`, `ItemBox`, `ItemBoxbg`, `BtnPrevPage`, `BtnNextPage`, `TxtPageIndex`, `BtnExBag`, `CloseBtn` | *(imp)* / `WndButton` / `WndText` | `KUiItem` extension controls | `223×310` / `12,34,205×246` | Extension bag grid & paging |
| `0xb0809fc5` | `Main`, `BtnLock`, `BtnUnlock`, `BtnViewLockItem`, `BtnConfirmUnlock`, `BtnClose`, `ShowInfo` | `WndImage` / `WndLabeledBtn` / `WndButton` / `WndText` | `KUiItemLockOp` (`0x006c1bf0`, `+0x220..+0xe1c`) | `223,149,199×104` | Item protection selector modal |

#### `SCR-05` — F5 Skills, Route Skill Trees, and QuickBar HUD (`TASK-15-24-03`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0xc6f24499` | `主界面-技能分页-公用底图.ini` | `update_c.pak` (`== ui.pak`) | Root `232×421` (`ui`) → `460×391` (`update_c`); removes 1 unnamed section | `MainHead` (460×391) | Parent frame (`KUiSkillFrame`) hosting `KUiSkillTreePad` | 10/10 typed. |
| `0xdb793830` (+22 routes) | `技能树_无路线.ini` (+ 22 route INIs in [bag-and-skill evidence S3](bag-and-skill-screen-actions.md#f5-metadata-and-branch-layout)) | `ui.pak` (no-route); `shiina.pak` (all 22 routed trees) | `shiina.pak` differs from `ui.pak` on all 22 routed trees (`SkillNum` updates) | `Main` (220×324; routed trees e.g. `0xfe3e39f6` 320×324) | Child pad inside `0xc6f24499` (`KUiSkillTreePad`) | 9 lead-line `.spr` misses across `0x1037d3e0` (4) and `0xbceb6c6e` (5) across all 14 PAKs. |
| `0xedd10ced` | `技能树_轻功.ini` | `ui.pak` | Only in `ui.pak` | `SkillBox_Jump` (—×—) | Movement-skill slot template loaded into `KUiSkillTreePad` | 1/1 typed (`WndWindow`). |
| `0x49ed0636` | `技能选择树.ini` | `ui.pak` | Only in `ui.pak` | `Main` (—×—) | `KUiSkillTree` (`0x00704361`) minimal stub | 0/1 typed. |
| `0xf6ac8088` | `主界面-快捷栏.ini` | `shiina.pak` (`== ui.pak`) | 7-byte diff; same sections | `Main` (380×44) | Standalone QuickBar HUD (`KUiQuickBar` / `KUiShortCutBar`) | `Main_01` (`-2,721`), `Main_02` (`-2,753`), `Main_03` (`-2,1033`). 6/21 typed. |
| `0x22bfd3f7` | `弹出说明文字.ini` | `shiina.pak` (`== ui.pak`) | Absent in `update_c` | `Main` (—×—) | F5 skill-info popup (`0x006d7180`) | `Main.Image` `0x6a9abe5e` (`\Spr\Ui\物品装备说明菜单\…`) misses all 14 PAKs. 0/4 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0xc6f24499` | `MainHead`, `WndTitle`, `WndSubTitle`, `WndLabel`, `BtnClose`, `BtnHelp`, `BtnInfoPad_0..3` | `WndImage` / `WndText` / `WndButton` / `WndLabeledBtn` | `KUiSkillFrame` (`0x00704a40`, `0x00704c30`) | `1,55,460×391` | F5 parent chrome & category tabs |
| `0xdb793830` / `0xfe3e39f6` | `Main`, `Main0`, `SkillBox_0..N`, `SkillBox_Jump`, `LearnSkillBtn`, `UseLevelCtrlBtn`, `UseLevelLabelBtn`, `LeadLine_0..M`, `BGBtn_11` | `WndImage` / `WndWindow` / `WndButton` / *(imp)* | `KUiSkillTreePad` (`0x006d47d0`, `0x006d4d00`) | `220×324` (`320×324` routed); `36×36` skill boxes | Route skill tree grid (`SkillNum`, `SkillBox_N.SkillId`, `LeadLine_N`); skill icons use `\uimage\技能图标\` + `skill_res.txt` col 37 |
| `0xf6ac8088` | `Main` (+ `_01..03`), `MainPageNum`, `BtnMainPrePage`, `BtnMainNextPage`, `BtnMainExpand`, `BtnMainPand`, `MainBox_0`, `ShortKeyNum_0`, `SpecialNum_0`, `SubBar`, `SubBarImg`, `BarPageNum`, `BarBox_0`, `BarSpecialNum_0`, `BarLock`, `BarUnlock`, `BtnClose`, `BtnHelp` | `WndButton` / *(imp)* | `KUiShortCutBar` (`0x0067b060`, `+0x194..+0x16c0`) | `-1,554,380×44` (`36×36` slot template) | QuickBar primary + sub-bar slots, page switch, lock toggle |

#### `SCR-06` — Minimap (`TASK-15-24-04`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0xa1b1d57c` | `小地图_小窗口.ini` | `shiina.pak` (`== ui.pak`) | Absent in `update_c` | `wndMain` (150×170) | Compact minimap (`KUiMiniMap`) | Non-severe duplicate section `[10]` at line 170. 8/19 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0xa1b1d57c` | `wndMain`, `MapRect` | *(implicit)* | `KUiMiniMap` (`0x00681930`, `0x006804f0`/`0x00680dd0`) | `649,0,150×170` / `4,41,127×127` | Minimap root & terrain viewport |
| `0xa1b1d57c` | `ImgShadow`, `ImgTitleBar`, `ImgPosBar`, `ImgWeatherBar`, `ImgHideBtnBar` | *(implicit)* | `KWndImage` (`+0xd8..+0x728`) | Frame & bar chrome | Border/title/coord chrome |
| `0xa1b1d57c` | `txtSceneName`, `txtScenePos`, `txtFlagPos`, `txtTime` | `WndText` | `KWndTextLenT<32>` (`+0x8bc..+0xd60`) | `35,25,110×8` / `39,41,56×8` | Map name, coords, flag coords, clock |
| `0xa1b1d57c` | `btnExpandMap`, `btnPandMap`, `btnWorldMap`, `btnFlag`, `btnLargeMap`, `btnDesPos`, `BtnFlag`, `Arrow` | `WndButton` / *(imp)* | `KWndButton` (`+0xeec..+0x1bf4`), `KWndLabeledButton` (`+0x1e20`) | `132,77..131,19×19` | Expand, WorldMap (`G`), Flag, LargeMap (`Tab`), GotoPos |

#### `SCR-07` — Regional Map (`Tab`) and World Map (`G`) (`TASK-15-24-04`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x7d4f1e51` | `小地图_大窗口.ini` | `shiina.pak` (`== ui.pak`) | Absent in `update_c` | `wndMain` (274×294) | Expanded regional map (`KUiMiniMap` `Tab` mode) | Non-severe duplicate section `[12]` at line 189. 13/25 typed. |
| `0xbeade0c7` | `小地图_世界地图.ini` | `ui.pak` | Only in `ui.pak` | `WorldMap` (800×600) | Standalone world map (`KUiWorldmap` `G` mode) | `WorldMap.Image` is `.jpg` (`0x52c4534e`, **`U-9`**). Dangling parent `WndMain` & missing `.spr` on `BtnViewMode_*` (`0x9d26451b`, `0x5fa38ded`, `0x1c0b81c7`). |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x7d4f1e51` | `wndMain`, `MapRect`, `ImgShadow`, `ImgTitleBar` | *(implicit)* | `KUiMiniMap` (`0x00681930`, `0x006804f0`) | `526,0,274×294` / `2,40,252×252` | Regional map root & viewport |
| `0x7d4f1e51` | `btnWorldMap`, `btnLargeMap`, `btnSmallMap`, `btnFlag`, `btnDesPos`, `btnArrowUp`, `btnArrowDown`, `btnArrowLeft`, `btnArrowRight` | `WndButton` | `KWndButton` | `19×19` side buttons + pan arrows | Toggle map mode & pan |
| `0x7d4f1e51` | `txtSceneName`, `txtScenePos`, `txtFlagPos`, `txtTime` | `WndText` | `KWndTextLenT<32>` | `159,25,110×8` / `161,41,56×8` | Map name & coordinates |
| `0xbeade0c7` | `WorldMap`, `Logo`, `BtnClose`, `btnWorldMap`, `BtnInputPos`, `BtnOptions`, `BtnOption1..3`, `TxtOption1..3`, `MapEdit`, `MapList`, `NpcEdit`, `NpcList`, `InfoText`, `MapNameText`, `Sign`, `BtnLocusNameMode_x`, `bianjing`, `quanzhou` | *(imp)* / `WndButton` / `WndText` | `KUiWorldmap` (`0x0070fe30`, `0x0070ead0`: `KWndButton`, `KWndEditLenT<32>`, `KWndList3`, `KWndImage`, `KWndLabeledButton`) | `0,0,800×600` (`BtnClose` `772,5,22×19`) | World map canvas (**`U-9`**), city buttons, map/NPC search |

#### `SCR-08` — F11 Quest Log (`TASK-15-24-04`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x30cd8627` | `任务记事.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (560×354) | Parent frame (`KUiTaskNote`) | 2/5 typed. |
| `0x617a4d01` | `任务记事-系统任务分页.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain_Page` (552×346) | Embedded child (`KUiTaskNotePageBase` at `KUiTaskNote+0x4c0`) | 10/23 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x30cd8627` | `ImgMain`, `ImgBack`, `TxtTitle`, `BtnClose`, `BtnHelp` | `WndImage` / *(imp)* | `KUiTaskNote` (`0x006f7690`, `0x006f77b0`: `KWndImage`, `KWndTextLenT<32>`, `KWndButton`, `KWndHelpButton`) | `1,45,560×354` / `13,30,530×320` | Quest log shell, title, close, help |
| `0x617a4d01` | `ImgMain_Page`, `ListIndex` (`_List`/`_Scroll`/`_Scroll_Btn`), `ListTaskStep` (`_List`/`_Scroll`/`_Scroll_Btn`), `MsgBox_TaskStep`, `BtnScrollUp1`, `BtnScrollDown1`, `BtnScrollUp2`, `BtnScrollDown2`, `TxtTitleTaskList`, `TxtTitleTaskStep` | `WndImage` / `WndButton` / `WndText` / *(imp)* | `KUiTaskNotePageBase` (`0x006f7130`, `0x006f7330`: `KWndScrollTreeList` `+0x194`, `KScrollMessageListBox` `+0x7c8`, `KMsgListBox` `+0xda4`, `KWndButton` `+0x20c8..+0x274c`) | `4,4,552×346`; `ListIndex` `10,56,183×270`; `ListTaskStep` `262,55,260×280`; `MsgBox_TaskStep` `268,54,248×272` | Quest list tree, detail/step list, scroll controls |

#### `SCR-09` — Multichannel Chat, Main Input Bar, Interaction Bar, and F6 Friends (`TASK-15-24-05`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x181bce67` | `消息集合面板_左.ini` | `shiina.pak` (`== ui.pak`) | 45-byte diff; same sections | `Main` (313×0) | Delivered chat history & channel filter viewport (`KUiMsgCentrePad`). **No input edit or send button.** | Right variant `0xd0d93fcd` (`U-5`) absent from all 15 PAKs. 1/61 typed. |
| `0x0c294e41` | `主界面-主角主操作栏-小.ini` | `shiina.pak` (`== ui.pak`) | 26-byte diff; same sections | `WndMain` (800×63) | **Primary chat input bar + bottom HUD toolbar (`KUiPlayerBar` `0x00676180`, `0x00677700`)** | `WndMain_01` (`13,697`), `_02` (`13,729`), `_03` (`13,1009`); `BtnListCombatState_pvp` has `Left/Top_1024`/`1280`. 12/40 typed. |
| `0xf9a4d907` | `主界面-交互栏.ini` | `shiina.pak` (`== ui.pak`) | 26-byte diff; same sections | `WndMain` (248×23) | Collapsible social/interaction sub-bar (`KUiPlayerBar` `0x006755ec`) | `WndMain_01..03`. `WndMain` has `Top=515;683` typo. 15/23 typed. |
| `0x701d2957` | `聊天主窗口.ini` | `shiina.pak` (`== update_c` `== ui`) | Identical | `Main` (145×361) | **F6 Friends/Enemies/Blacklist window (`KUiChatCentre`) — NOT chat input** | 9/14 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x181bce67` | `Main`, `TabButton`, `ChatTab`, `TabButtons`, `SizeBtn` | `WndLabeledBtn` (`TabButton`) / *(imp)* | `KUiMsgCentrePad` (`0x00667d10`, `0x006678b0`: `KWndButton` `+0x136c`) | `0,354,313×0` / `TabButton` `0,0,55×19` | Message viewport root & channel tabs |
| `0x181bce67` | `ChatRoom` (`_List`/`_Scroll`/`_Up`/`_Down`/`_Bottom`/`_Scroll_Btn`), `MSNRoom`, `Channels` + 46 channel sections | *(implicit)* | `KScrollMessageListBox` (`+0x1df0`) | `20,0,280×120` | Delivered message list & channel icon registry |
| `0x0c294e41` | `WndMain` (+ `_01..03`), `InputEdit`, `BtnPinDao`, `BtnSendMessage` | *(imp)* / `WndButton` (`BtnPinDao`, `BtnSendMessage`) | `KUiPlayerBar` (`0x00676180`, `0x00677700`: `KWndEditLenT<512>` `+0x2aa4`) | `13,530,800×63`; `InputEdit` `26,5,256×13`; `BtnPinDao` `2,5,18×18`; `BtnSendMessage` `342,0,23×20` | **Chat input field, channel picker, and send button** |
| `0x0c294e41` | `BtnRoleInfo`, `BtnDaoJu`, `BtnSkill`, `BtnRenWu`, `BtnHaoYou`, `BtnBangPai`, `BtnZuDui`, `BtnXiTong` | `WndButton` (`BtnSkill`) / *(imp)* | `KWndButton` (`KUiPlayerBar`) | `498..758,42,19..23×26` | Bottom HUD shortcuts (F3/F4/F5/F11/F6/Guild/Party/Esc) |
| `0x701d2957` | `Main`, `MemberList`, `FriendScroll` (`_Btn`), `ScrollUp`, `ScrollDown`, `BtnCheckInvisible`, `CloseBtn`, `BtnFriend`, `BtnEnemy`, `BtnReject`, `Title`, `TxtInvisible`, `BtnHelp` | *(imp)* / `WndButton` / `WndLabeledBtn` / `WndText` | `KUiChatCentre` (`0x006878f0`, `0x00683c30`: `KWndList` `+0x5248`, `KWndScrollBar` `+0x21a8`, `KWndButton`, `KWndLabeledButton`, `KWndHelpButton`) | `628,175,145×361` | F6 Friends/Enemies/Blacklist list & tabs |

#### `SCR-10` — Esc System Menu and Options (`TASK-15-24-02`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0xb2b0d28a` | `ESC打开的界面.ini` | `shiina.pak` (1,858 B) | `ui.pak` (1,859 B) vs `update_c.pak` (1,847 B); same sections | `Main` (165×225) | Standalone Esc menu (`KUiESCDlg`) | 1/7 typed (`Cancel`). |
| `0xa6e77a63` | `系统菜单.ini` | `shiina.pak` (`== ui.pak`) | 77-byte diff; same sections | `Main` (232×391) | Standalone Options dialog (`KUiOptions`), opened from `Options` in `0xb2b0d28a` | 35/41 typed. Rust settings subset gated by **`U-10`**. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0xb2b0d28a` | `Main`, `Title`, `Options`, `ExitToSelGame`, `Trusteeship`, `ExitGame`, `Cancel` | `WndLabeledBtn` (`Cancel`) / *(imp)* | `KUiESCDlg` (`0x0063c4e0`, `0x0063c230`: `KWndTextLenT<32>` `+0x1c4`, `KWndLabeledButton` `+0x350..+0xd20`) | `319,163,165×225`; buttons `26,38/69/100/131/177,116×24` | Options, Return to Login/Role, Trusteeship, Exit, Resume |
| `0xa6e77a63` | `Main`, `ImgBack`, `Title`, `BtnClose`, `BtnHelp` | `WndImage` / *(imp)* / `WndButton` | `KUiOptions` (`0x007005d0`, `0x006ffb90`/`0x007010e0`) | `276,100,232×391` | Options backdrop & chrome |
| `0xa6e77a63` | `BtnMusicDown`, `BtnMusicUp`, `ScrollMusic` (`_Btn`), `BtnSoundDown`, `BtnSoundUp`, `ScrollSound` (`_Btn`) | `WndButton` / *(imp)* | `KWndButton`, `KWndScrollBar` (`+0xf78`, `+0x1940`) | `y=40` (Music), `y=61` (Sound) | Music & SFX volume sliders (**`U-10`** vs Rust `MasterVolume`) |
| `0xa6e77a63` | `BtnWindowMode`, `BtnFullScreenMode`, `BtnResolution`, `BtnPopMenu` | `WndButton` / `WndText` (`BtnResolution`) | `KWndButton` (`+0x2268`, `+0x1eb0`, `+0x4d68`), `KWndPureTextBtn` (`+0x5208`) | `23/120,99..100,75×15` / `23,152,174×14` | Windowed / Fullscreen / Resolution (**`U-10`**) |
| `0xa6e77a63` | `BtnDefaultMode`, `BtnOk`, `BtnCancel`, `BtnGameHelp`, `BtnHideNearPlayer`, `BtnAllowExchange`, `BtnLightSwitch`, `BtnShowOutfits`, `BtnShowEnhance` | `WndLabeledBtn` / `WndButton` | `KWndLabeledButton` (`+0x4f94..+0x585c`), `KWndButton` | Bottom `y=354` (`Default`/`Ok`/`Cancel`) | Defaults, Apply (`BtnOk`), Cancel, extra toggles (**`U-10`**) |

#### `SCR-11` — Trade and Stall (`TASK-15-24-06`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x69104ac6` | `玩家间交易.ini` | `update_c.pak` (`== ui.pak`) | Identical | `Main` (281×411) | Standalone Trade (`KUiTrade`). Invite prompt uses shared `0x6c932e86` (`提示.ini`). | `Main_01` (`1,55`), `Main_02` (`1,55`), `Main_03` (`150,155`). 3/36 typed. |
| `0x6b461df4` | `摆摊管理界面.ini` | `ui.pak` | Only in `ui.pak` | `Main` (232×391) | Seller Stall (`KUiStallManage`) | 1/11 typed (`ImgBack`). |
| `0x7bc72b99` | `摆摊界面.ini` | `ui.pak` | Only in `ui.pak` | `Main` (232×391) | Buyer Stall (`KUiStall`) | 1/10 typed (`ImgBack`). |
| `0xd05ea8b1` | `标价界面.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (134×104) | Price-mark modal (`KUiTradeConfirmMarkPrice` `0x0068ea5e`) | `TxtGold`/`TxtSilver`/`TxtCoin` declared `WndText` in INI (`W×0`) but `KWndEditLenT<32>` in C++. Dangling `TxtTotalPrice` parent `Main`. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x69104ac6` | `Main` (+ `_01..03`), `ImgBack`, `ImgBackLockOther`, `ImgbackLockSelf`, `BtnClose`, `BtnHelp` | *(imp)* / `WndImage` / `WndButton` | `KUiTrade` (`0x00702d20`, `0x007016e0`/`0x00702bc0`) | `1,55,281×411` | Trade frame, lock overlays, close/help |
| `0x69104ac6` | `SelfItemsBox`, `OtherItemsBox` | *(implicit)* | `KWndObjectMatrix` (`+0xca4`, `+0x2578`) | `148,67,123×205` / `12,67,123×205` | Self & partner item grids |
| `0x69104ac6` | `SelfMoneyGold`/`Silver`/`Coin`/`SelfLowYinpiao`/`SelfHighYinpiao` | *(implicit)* | `KWndEditLenT<32>` (`+0xe4c..+0x132c`) | `y=276..317` | Self currency inputs |
| `0x69104ac6` | `OtherMoneyGold`/`Silver`/`Coin`/`OtherLowYinpiao`/`OtherHighYinpiao`, `InfoText`, `SelfName`, `OtherName`, `OtherLevel` | *(implicit)* | `TWndTipBinder<KWndText>` (`+0x2bc4..+0x3714`), `KWndTextLenT<32>` | `y=45, 276..348` | Partner currency, status & names |
| `0x69104ac6` | `OkBtn`, `TradeBtn`, `CancelBtn` | *(implicit)* | `KWndLabeledButton` (`+0x1464`, `+0x16d8`, `+0x194c`) | `88/157/226,376,63|47×19` | Lock (`OkBtn`), Confirm (`TradeBtn`), Cancel |
| `0x6b461df4` | `Main`, `ImgBack`, `TxtHeader`, `EdtSellAdv`, `StallItemBox`, `BtnSwitchStall`, `BtnCancelStall`, `BtnViewMessage`, `BtnMarkPrice`, `BtnClose`, `BtnHelp` | `WndImage` (`ImgBack`) / *(imp)* | `KUiStallManage` (`0x006e2290`, `0x006e28e0`: `KWndEditLenT<512>` `+0x5cc`, `KWndObjectMatrix` `+0x8e4`, `KWndLabeledButton` `+0xa8c..+0x11e8`, `KWndButton` `+0x145c`) | `1,55,232×391`; grid `13,33,205×287` | Seller stall grid, ad banner edit, start/stop/mark-price |
| `0x7bc72b99` | `Main`, `ImgBack`, `TxtHeader`, `txtSellAdv`, `StallItemBox`, `BtnBuyIn`, `BtnLeftMessage`, `BtnCancel`, `BtnClose`, `BtnHelp` | `WndImage` (`ImgBack`) / *(imp)* | `KUiStall` (`0x006e3060`, `0x006e32f0`: `KWndTextLenT<256>` `+0x5cc`, `KWndObjectMatrix` `+0x838`, `KWndLabeledButton` `+0x9e0..+0xec8`, `KWndButton` `+0x113c`) | `19,49,232×391`; grid `14,33,205×287` | Buyer stall grid, banner text, buy/cancel |
| `0xd05ea8b1` | `ImgMain`, `TxtName`, `EditCount`, `TxtGold`, `TxtSilver`, `TxtCoin`, `BtnIncrease`, `BtnDecrease`, `BtnOK`, `BtnCancel` | `WndImage` / `WndText` / `WndButton` | `KUiTradeConfirmMarkPrice` (`0x0068e720`, `0x0068ea5e`: `KWndEditLenT<32>` `+0x1b4`, `+0x2ec`, `+0x424`) | `354,230,134×104` | Price modal inputs & confirm/cancel (buyer confirm uses `0xcbdbe826`/`0xa64f06af`) |

#### `SCR-12` — Party HUD, Party Management, and Guild (`TASK-15-24-05`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x0fd376e4` | `队伍一览信息.ini` | `shiina.pak` (`== ui.pak`) | Absent in `update_c` | `Main` (126×228) | World Party HUD (`KUiTeamOverview` `0x0067c930`) | 0/28 typed. `[ImgList]` holds `Image_0..32` 24×24 route badges; `[ImageBack]` uses `Name=…`. |
| `0xff78f807` | `队伍管理.ini` | `ui.pak` | Only in `ui.pak` | `Main` (285×386) | Party Management (`KUiTeamManage` `P`) | `ListMember`/`ListNearby` declared `WndText` in INI (`KWndList` in C++). 34/41 typed. |
| `0xf428b83a` | `帮会主界面.ini` | `ui.pak` | Only in `ui.pak` | `Main` (600×453) | Guild parent frame (`KUiTongManageMain`), loads 4 child tabs below (`0x006d28d4..0x006d290a`) | Older `KUiTongManager` (`U-7`, `0xa77e2617`) absent from all 15 PAKs. |
| `0x1dd8769d` | `帮会结构面板.ini` | `ui.pak` | Only in `ui.pak` | `Main` (585×388) | Tab 0 child (`KUiTongMemberTreePad`, `0x0077a5a0`) | 17/22 typed. |
| `0xc568dd1f` | `帮会成员列表面板.ini` | `ui.pak` | Only in `ui.pak` | `Main` (585×388) | Tab 1 child (`KUiTongMemberListPad`, `0x0077ab40`) | Dangling `TextGXD` parent `AttributePad`. 19/29 typed. |
| `0x311672b3` | `帮会权限管理面板.ini` | `ui.pak` | Only in `ui.pak` | `Main` (585×388) | Tab 2 child (`KUiTongManagePad`, `0x0077d690`) | 22/24 typed. |
| `0x8ab9408f` | `帮会图腾面板.ini` | `ui.pak` | Only in `ui.pak` | `Main` (585×388) | Tab 3 child (`UiTongTotem`, `0x0077e4e0`) | 10/21 typed. |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0x0fd376e4` | `Main`, `Name1..7`, `Flag1..7`, `imgRole1..7`, `ImgList`, `ImageBack`, `Blood`, `Mana`, `HeadImgPos` | *(implicit)* | `KUiTeamOverview` (`0x0067d890`, `0x0067c930`) | `5,36,126×228`; rows `y=9+32i` | Party HUD member names, leader flag, route icons |
| `0xff78f807` | `Main`, `ImgBack`, `ListMember`, `ListNearby`, `ScrollNearby`, `ScrollUp`, `ScrollDown`, `BtnCancel`, `BtnHelp` | *(imp)* / `WndImage` / `WndText` / `WndButton` | `KUiTeamManage` (`0x006fc640`, `0x006fbab0`: `KWndList` `+0x320`/`+0x458`, `KWndScrollBar` `+0x590`, `KWndButton` `+0x2168`, `KWndHelpButton` `+0x5778`) | `1,55,285×386`; `ListMember` `160,58,105×132`; `ListNearby` `23,58,98×222` | Member & nearby lists, scroll, close (`BtnCancel`) |
| `0xff78f807` | `BtnBuildTeam`, `BtnInvite`, `BtnApplyJoin`, `BtnKick`, `BtnAppoint`, `BtnRefresh`, `BtnDismiss`, `BtnLeave`, `BtnRejectBuildTeam`, `BtnGoodsLeader`, `BtnGoodsInOrder`, `BtnGoodsIndividual`, `BtnGoodsShare` | `WndLabeledBtn` / `WndButton` | `KWndLabeledButton`, `KWndButton` | Action buttons & loot-mode radios | Create, invite, apply, kick, appoint, leave, dismiss, loot mode |
| `0xf428b83a` | `Main`, `MainTitle`, `BtnClose`, `BtnHelp`, `BtnTongMainPad_0..3` | *(imp)* / `WndButton` / `WndLabeledBtn` | `KUiTongManageMain` (`0x006d2fe0`, `0x006d1f60`: `KWndLabeledButton[]` `+0x102c0`) | `1,55,600×453`; tabs `10..250,35,75×20` | Guild root chrome & 4 tab buttons |
| `0x1dd8769d` | `Main`, `TreeMember`, `MsgBox`, `BtnUpdateMsg`, `BtnTongAgent`, `BtnTongKick`, `BtnTongDemise`, `BtnTongMemberRemove`, `BtnTongExit`, `TxtTongMemberCount` | *(imp)* / `WndLabeledBtn` / `WndText` | `KUiTongMemberTreePad` (`0x0077a5a0`) | `5,57,585×388` | Guild hierarchy tree, announcement box, kick/demise/exit |
| `0xc568dd1f` | `Main`, `ListMember`, `Filter_listFilter`, `BtnRefresh`, `BtnTongTitle`, `BtnOnLine`, `txtTongLevel`, `txtTongCash`, `txtLiveness` | *(imp)* / `WndList` / `WndLabeledBtn` / `WndButton` | `KUiTongMemberListPad` (`0x0077ab40`) | `5,57,585×388` | Member roster, online filter, guild level/cash |
| `0x311672b3` | `Main`, `MsgBox`, `BtnUpdateLimit`, `BtnUpdateMsg`, `TxtTongManageLimit_0..11`, `TxtTongMemberTitle_0..5`, `BtnCheckBoxMode` | *(imp)* / `WndLabeledBtn` / `WndText` / `WndButton` | `KUiTongManagePad` (`0x0077d690`) | `5,57,585×388` | Guild notice/rules & permissions matrix |
| `0x8ab9408f` | `Main`, `TotemView`, `MsgList`, `BtnChangeTotem`, `BtnShop`, `btnHandinMaterial_0..4` | *(imp)* / `WndImage` / `WndLabeledBtn` | `UiTongTotem` (`0x0077e4e0`) | `5,57,585×388` | Guild totem & shop tab |

#### `SCR-13` — Storage, Merchant Shop, and Economy Sub-Modals (`TASK-15-24-06`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0xd869935d` | `储物箱.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (232×391; `[Main]` —×—) | Storage box (`KUiStoreBox`) | `[Main]` has `LeftPos`/`MiddlePos` positioning keys. 16/31 typed. |
| `0x8bffef9a` | `npc买卖界面.ini` | `ui.pak` | Only in `ui.pak` | `Main` (232×391) | Merchant shop (`KUiShop`) | 9/19 typed. |
| `0x39e0499c` / `0x1aba112e` | `存取金钱-存.ini` / `存取金钱-取.ini` | `ui.pak` | Only in `ui.pak` | `Main` (134×104) | Storage deposit/withdraw modals (`KUiGetMoney`, `0x0073f767`/`0x0073f779`) | 10/13 typed (`EditGold`/`Silver`/`Copper` implicit `KWndEdit`). |
| `0xab7af56a` / `0x248f22a9` / `0x6811a646` | `密码-询问.ini` / `密码-设置.ini` / `密码-修改.ini` | `ui.pak` | Only in `ui.pak` | `Main` (199×104 / 199×188 / 199×188) | Storage password unlock / set / change modals (`KUiSetNewPassword`, `0x006dc967`/`0x006dc979`) | Password fields declared `WndText` in INI but `KWndEdit` (`+0x194..+0x404`) in C++. |
| `0xcbdbe826` / `0xa64f06af` | `购买界面.ini` / `购买小界面.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (134×104) | Merchant / stall buy confirm modals (`KUiTradeConfirmBuy` / `BuySmall`, `0x0068d0fc`) | `EditCount`, `TxtGold`, `TxtSilver`, `TxtCoin` declared `WndText` in INI (`W×0` on currency). |
| `0xd0f94be0` | `出售界面.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (134×104) | Merchant sell confirm modal (`KUiTradeConfirmSell`, `0x0068dc6e`) | Dangling `TxtTotalPrice` parent `Main`. `EditCount` declared `WndText` in INI. |
| `0xf1f23506` | `装备修理-单个.ini` | `ui.pak` | Only in `ui.pak` | `ImgMain` (134×104) | Merchant single-item repair modal (`KUiTradeConfirmRepair`, `0x0068e0fe`) | `TxtName`, `TxtPriceGold`/`Silver`/`Copper`, `BtnOK`/`BtnCancel`. (`修理提示.ini` `0xc77207d1` is a 1-section empty stub.) |

| Layout hash | Section | INI `._WndType` | Native C++ `KWnd*` (offset, ctor / load VA) | Rect (`L,T,W×H`) | Functional / Rust binding |
| --- | --- | --- | --- | --- | --- |
| `0xd869935d` | `ImgMain`, `ImgBack`, `ItemBox`, `BtnPutMoney`, `BtnGetMoney`, `BtnLock`, `BtnPassword`, `BtnPrevPage`, `BtnNextPage`, `BtnSeparate`, `BtnSortOut`, `BtnClose`, `BtnHelp`, `TxtTitle`, `TxtPageIndex`, `TxtGold`, `TxtSilver`, `TxtCopper` | *(imp)* / `WndImage` / `WndButton` / `WndText` | `KUiStoreBox` (`0x006fdde0`, `0x006fe530`: `KWndObjectMatrix` `+0x81c`, `KWndButton`, `KWndHelpButton` `+0x3b14`) | `1,55,232×391`; `ItemBox` `12,34,205×287` | Storage grid, silver deposit/withdraw, lock/password, sort, page nav |
| `0x8bffef9a` | `Main`, `ImgBack`, `ItemBox`, `BuyBtn`, `SellBtn`, `RepairBtn`, `JudgeBtn`, `PrePageBtn`, `NextPageBtn`, `CloseBtn`, `BtnHelp`, `WndTitle`, `TxtPageIndex`, `TxtCess` | *(imp)* / `WndImage` / `WndButton` / `WndText` | `KUiShop` (`0x006fb1d0`, `0x006fb3d0`: `KWndObjectMatrix` `+0x1bc`, `KWndButton` `+0x364..+0x106c`, `KWndHelpButton` `+0x1298`) | `1,55,232×391`; `ItemBox` `14,34,205×287` | Shop grid, buy/sell/repair modes, page nav |
| `0x39e0499c` / `0x1aba112e` | `Main`, `TextTitle`, `EditGold`, `EditSilver`, `EditCopper`, `OkBtn`, `CancelBtn` | `WndImage` / `WndText` / *(imp)* / `WndLabeledBtn` | `KUiGetMoney` (`0x0073f400`, `0x0073f767`/`79`: `KWndEdit` `+0x950..+0xbc0`, `KWndLabeledButton` `+0x14dc`, `+0x1750`) | `326,232,134×104` | Silver deposit/withdraw modal |
| `0xab7af56a` / `0x248f22a9` / `0x6811a646` | `Main`, `Title`, `TxtBrief`, `Password`, `NewPassword`, `NewPassConfirm`, `Confirm`, `Cancel`, `ForceUnlock`, `CancelForceUnlock`, `Close` | `WndImage` / `WndText` / `WndLabeledBtn` / *(imp)* | `KUiSetNewPassword` (`0x006dc1f0`/`0x006dc710`, `0x006dc967`/`79`: `KWndEdit` `+0x194..+0x404`, `KWndLabeledButton` `+0x12a4..+0x178c`, `KWndButton` `+0x1a00..+0x1c2c`) | `232,342,199×104` (`258,188` set/change) | Storage password prompt / set / change / force-unlock |
| `0xcbdbe826` / `0xa64f06af` / `0xd0f94be0` / `0xf1f23506` | `ImgMain`, `TxtName`, `EditCount`, `BtnIncrease`, `BtnDecrease`, `BtnOK`, `BtnCancel`, `TxtGold`, `TxtSilver`, `TxtCoin` / `TxtPrice*`, `TxtTotalWeight` | `WndImage` / `WndText` / `WndButton` / `WndLabeledBtn` | `KUiTradeConfirm*` (`0x0068cde0`, `0x0068d490`, `0x0068d940`, `0x0068ded2`) | `324,196,134×104` | Quantity & price confirm modals for Buy / Sell / Repair |

#### Shared Confirmation & String-Input Modals (`TASK-15-24-03`, `TASK-15-24-06`)

| Layout hash | Legacy path (`\ui\第三版\…`) | `EoPiVIP` winner | `update_c` delta | Root & W×H | Parent / sub-panel relation | Resolution overrides & quirks |
| --- | --- | --- | --- | --- | --- | --- |
| `0x6c932e86` | `提示.ini` | `shiina.pak` (`== ui.pak`) | 25-byte diff; same sections | `Main` (512×168) | `KUiInformation` (`0x00657f35`): Yes/No confirm for F4 sort, Trade invite, etc. | `Info` (`WndText`), `FirstBtn`/`SecondBtn` (`WndLabeledBtn`). |
| `0x951c85d8` | `输入字串界面.ini` | `ui.pak` | Only in `ui.pak` | `Main` (134×104) | `KUiGetString` (`0x0072db80`, `0x0072de1d`): generic single-line string input modal | `Title` (`+0x19c`), `StringInput` (`KWndEditLenT<32>` `+0x330`), `OkBtn`/`CancelBtn` (`KWndLabeledButton` `+0x468`/`+0x6dc`). |

---

### Complete `Image=` Asset Catalog (214 distinct hashes across 51 audited layouts)

Counts: **214** distinct `Image=` hashes (**196** `.spr`, **18** `.jpg`). In the 14 mounted `EoPiVIP.ini` PAKs: **190/196** `.spr` and **16/18** `.jpg` hit (`btnArtifact` `0x093ccca8` hits in `update_c.pak` only; 6 `.spr` and 2 `.jpg` miss all 14 PAKs). In the 5-PAK `PakSpriteSource::PAK_NAMES`: **189/196** `.spr` and **14/18** `.jpg` hit.

| Hash | Path | Ext | `EoPiVIP` PAK | 5-PAK Source | Referencing Layout & Section(s) |
| --- | --- | --- | --- | --- | --- |
| `0x7441b6c7` | `\UImage\第三版\d登陆界面\d登陆服务器\1024天生异象.jpg` | `.jpg` | update.pak | uimage.pak | `0x46ef3b3b[Init_01]`, `0x46ef3b3b[Login_01]`, `0x46ef3b3b[Login2_01]`, `0x46ef3b3b[Login5_01]`, `0x46ef3b3b[Login6_01]` |
| `0x59ff622e` | `\UImage\第三版\d登陆界面\d登陆服务器\1280天生异象.jpg` | `.jpg` | shiina.pak | uimage.pak | `0x46ef3b3b[Init_02]`, `0x46ef3b3b[Login_02]`, `0x46ef3b3b[Login2_02]`, `0x46ef3b3b[Login5_02]`, `0x46ef3b3b[Login6_02]` |
| `0x2a45457e` | `\UImage\第三版\d登陆界面\d登陆服务器\18.jpg` | `.jpg` | shiina.pak | uimage.pak | `0x7676fac8[Image18]`, `0x7676fac8[Image18]`(uc) |
| `0x5584197c` | `\UImage\第三版\d登陆界面\d登陆服务器\1920天生异象.jpg` | `.jpg` | shiina.pak | uimage.pak | `0x46ef3b3b[Init_03]`, `0x46ef3b3b[Login_03]`, `0x46ef3b3b[Login2_03]`, `0x46ef3b3b[Login5_03]`, `0x46ef3b3b[Login6_03]` |
| `0x008bf974` | `\UImage\第三版\d登陆界面\d登陆服务器\800天生异象.jpg` | `.jpg` | shiina.pak | uimage.pak | `0x46ef3b3b[Init]`, `0x46ef3b3b[Login]`, `0x46ef3b3b[Login2]`, `0x46ef3b3b[Login5]`, `0x46ef3b3b[Login6]` |
| `0xe22fd5a6` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_背景图.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Init]`(uc), `0x46ef3b3b[Login2]`(uc), `0x46ef3b3b[Login5]`(uc), `0x46ef3b3b[Login6]`(uc) |
| `0x9eaa4284` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_背景图1024.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Init_01]`(uc), `0x46ef3b3b[Login2_01]`(uc), `0x46ef3b3b[Login5_01]`(uc), `0x46ef3b3b[Login6_01]`(uc) |
| `0xa5338f63` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_背景图1280x960.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Init_02]`(uc), `0x46ef3b3b[Login2_02]`(uc), `0x46ef3b3b[Login5_02]`(uc) |
| `0x8fa2ab25` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_背景图1920.jpg` | `.jpg` | update_c.pak | MISS | `0x46ef3b3b[Init_03]`(uc), `0x46ef3b3b[Login2_03]`(uc), `0x46ef3b3b[Login5_03]`(uc) |
| `0x7f0f9c46` | `\UImage\第三版\d登陆界面\k开始游戏\k开始游戏_背景图.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Login]`(uc) |
| `0x844b3779` | `\UImage\第三版\d登陆界面\k开始游戏\k开始游戏_背景图1024.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Login_01]`(uc) |
| `0xb8e380d3` | `\UImage\第三版\d登陆界面\k开始游戏\k开始游戏_背景图1280x960.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Login_02]`(uc) |
| `0x84af3103` | `\UImage\第三版\d登陆界面\k开始游戏\k开始游戏_背景图1920.jpg` | `.jpg` | update_c.pak | MISS | `0x46ef3b3b[Login_03]`(uc) |
| `0x2931b99e` | `\UImage\第三版\d登陆界面\x新建角色\x新建角色_背景图.jpg` | `.jpg` | shiina.pak | uimage.pak | `0x46ef3b3b[Login3]`, `0x46ef3b3b[Login4]`, `0x46ef3b3b[Login3]`(uc), `0x46ef3b3b[Login4]`(uc) |
| `0xd0f28996` | `\UImage\第三版\d登陆界面\x新建角色\x新建角色_背景图1024.jpg` | `.jpg` | update_c.pak | uimage.pak | `0x46ef3b3b[Login3_01]`, `0x46ef3b3b[Login4_01]`, `0x46ef3b3b[Login3_01]`(uc), `0x46ef3b3b[Login3_02]`(uc), `0x46ef3b3b[Login3_03]`(uc), `0x46ef3b3b[Login4_01]`(uc), `0x46ef3b3b[Login4_02]`(uc), `0x46ef3b3b[Login4_03]`(uc) |
| `0x14cea247` | `\UImage\第三版\d登陆界面\x新建角色\x新建角色_背景图1280.jpg` | `.jpg` | MISS | MISS | `0x46ef3b3b[Login3_02]`, `0x46ef3b3b[Login4_02]`, `0x46ef3b3b[Login4_03]` |
| `0xd0d68cc0` | `\UImage\第三版\d登陆界面\x新建角色\x新建角色_背景图1920.jpg` | `.jpg` | MISS | MISS | `0x46ef3b3b[Login3_03]` |
| `0x52c4534e` | `\UImage\第三版\s世界地图\s世界地图.jpg` | `.jpg` | uimage.pak | uimage.pak | `0xbeade0c7[WorldMap]` |
| `0xc9371d0d` | `\Spr\Ui3\小地图\小地图－旗帜按钮.spr` | `.spr` | spr.pak | spr.pak | `0xa1b1d57c[BtnFlag]`, `0x7d4f1e51[BtnFlag]` |
| `0x687f0be4` | `\uimage\Ui3\小地图\wmapbtn.spr` | `.spr` | uimage.pak | uimage.pak | `0xbeade0c7[BtnLocusNameMode_x]`, `0xbeade0c7[bianjing]`, `0xbeade0c7[quanzhou]` |
| `0x5f73cb5c` | `\UImage\五行图标\土.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[imgElement_4]`, `0x3c652479[imgElement_4]`(uc) |
| `0x7b3c1bb3` | `\UImage\五行图标\木.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[imgElement_1]`, `0x3c652479[imgElement_1]`(uc) |
| `0x2a3dc9c1` | `\UImage\五行图标\水.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[imgElement_2]`, `0x3c652479[imgElement_2]`(uc) |
| `0x3da45fab` | `\UImage\五行图标\火.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[imgElement_3]`, `0x3c652479[imgElement_3]`(uc) |
| `0x716f650f` | `\UImage\五行图标\金.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[imgElement_0]`, `0x3c652479[imgElement_0]`(uc) |
| `0xbd50aa15` | `\uimage\第三版\b帮派\b帮会图腾面板_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x8ab9408f[Main]` |
| `0x3f24e798` | `\uimage\第三版\b帮派\b帮会管理面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x311672b3[Main]` |
| `0xfbaf8bf7` | `\UImage\第三版\b帮派\b帮会管理面版_底图1.spr` | `.spr` | uimage.pak | uimage.pak | `0xf428b83a[Main]` |
| `0xaadd2e61` | `\uimage\第三版\b帮派\b帮会结构面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x1dd8769d[Main]` |
| `0x79da300d` | `\uimage\第三版\b帮派\c成员列表面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0xc568dd1f[Main]` |
| `0xc6566769` | `\UImage\第三版\b背包\b背包扩展面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x0fd2045a[MainHead]` |
| `0xf2342c39` | `\UImage\第三版\b背包\b背包面版_底图.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[MainHead]`, `0x4b7593bb[MainHead]`(uc) |
| `0xcd0e90c1` | `\UImage\第三版\b背包\t图标按钮底图.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[ImgDitu0]`, `0x4b7593bb[ImgDitu1]`, `0x4b7593bb[ImgDitu2]`, `0x4b7593bb[ImgDitu3]`, `0x4b7593bb[ImgDitu4]`, `0x4b7593bb[ImgDitu0]`(uc), `0x4b7593bb[ImgDitu1]`(uc), `0x4b7593bb[ImgDitu2]`(uc), `0x4b7593bb[ImgDitu3]`(uc), `0x4b7593bb[ImgDitu4]`(uc), `0x0fd2045a[ImgDitu0]`, `0x0fd2045a[ImgDitu1]`, `0x0fd2045a[ImgDitu2]`, `0x0fd2045a[ImgDitu3]`, `0xd869935d[ImgDitu0]`, `0xd869935d[ImgDitu1]`, `0xd869935d[ImgDitu2]`, `0xd869935d[ImgDitu3]`, `0xd869935d[ImgDitu4]`, `0xd869935d[ImgDitu5]` |
| `0x1a8f5172` | `\UImage\第三版\c沧海遗珠\官印按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[btnLeftPearl]`, `0x3c652479[btnLeftPearl]`(uc) |
| `0x1b8985f4` | `\UImage\第三版\c系统菜单\c系统菜单按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xb2b0d28a[Options]`, `0xb2b0d28a[ExitToSelGame]`, `0xb2b0d28a[Trusteeship]`, `0xb2b0d28a[ExitGame]`, `0xb2b0d28a[Cancel]`, `0xb2b0d28a[Options]`(uc), `0xb2b0d28a[ExitToSelGame]`(uc), `0xb2b0d28a[Trusteeship]`(uc), `0xb2b0d28a[ExitGame]`(uc), `0xb2b0d28a[Cancel]`(uc) |
| `0xff7b1e09` | `\UImage\第三版\c系统菜单\c系统菜单面版_底图.spr` | `.spr` | shiina.pak | uimage.pak | `0xb2b0d28a[Main]`, `0xb2b0d28a[Main]`(uc) |
| `0x8995e79b` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_底框_srd.spr` | `.spr` | uimage.pak | uimage.pak | `0x7676fac8[Main_SRD]`, `0x7676fac8[Main_SRD]`(uc) |
| `0xf1dad3d1` | `\UImage\第三版\d登陆界面\d登陆服务器\d登陆服务器_底框.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[Main]`, `0x7676fac8[Main]`(uc) |
| `0x00de0767` | `\UImage\第三版\d登陆界面\d登陆服务器\安全模块_升级.spr` | `.spr` | uimage.pak | uimage.pak | `0x7676fac8[btnUpdateDetector]`, `0x7676fac8[btnUpdateDetector]`(uc) |
| `0x3d6bdfd2` | `\UImage\第三版\d登陆界面\d登陆服务器\安全模块_检测.spr` | `.spr` | uimage.pak | uimage.pak | `0x7676fac8[btnDetectSecurityRisk]`, `0x7676fac8[btnDetectSecurityRisk]`(uc) |
| `0x81db7016` | `\UImage\第三版\d登陆界面\k开始游戏\k开始游戏_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[Ok]`, `0xfb1b47c4[Ok]`(uc) |
| `0xe4194137` | `\UImage\第三版\d登陆界面\x新建角色\b标准女_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[WomanSexy]` |
| `0xe28ffa2a` | `\UImage\第三版\d登陆界面\x新建角色\b标准男_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[ManNormal]` |
| `0xc1a62d89` | `\UImage\第三版\d登陆界面\x新建角色\h后退_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[Cancel]`, `0xfb1b47c4[Cancel]`(uc), `0xa88348cf[Cancel]` |
| `0x80dd41db` | `\UImage\第三版\d登陆界面\x新建角色\j娇小女_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[WomanAmoretto]` |
| `0xe39db7b6` | `\UImage\第三版\d登陆界面\x新建角色\j角色名.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[imgbackname]` |
| `0x986c15a5` | `\UImage\第三版\d登陆界面\x新建角色\j进入游戏_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[OK]` |
| `0x22221a65` | `\UImage\第三版\d登陆界面\x新建角色\k魁梧男_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[ManStrong]` |
| `0xa3f2a4f0` | `\UImage\第三版\d登陆界面\x新建角色\x新建角色_底框.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[ImgBorder]` |
| `0xbcf947a3` | `\UImage\第三版\d登陆界面\x选择服务器\c重选服务器_按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[btnBackSvrSel]`, `0x7676fac8[btnBackSvrSel]`(uc) |
| `0x9a103876` | `\UImage\第三版\d登陆界面\x选择服务器\h后退_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[Cancel]`, `0x7676fac8[Cancel]`(uc), `0x2a89b2eb[Cancel]`, `0x2a89b2eb[Cancel]`(uc) |
| `0x61527141` | `\UImage\第三版\d登陆界面\x选择服务器\q确定_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[Login]`, `0x7676fac8[Login]`(uc), `0x2a89b2eb[Login]`, `0x2a89b2eb[Login]`(uc) |
| `0x81904b03` | `\UImage\第三版\d登陆界面\x选择服务器\x选中光圈.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[SelItemImage]`, `0x7676fac8[SelItemImage]`(uc), `0x2a89b2eb[SelItemImage]`, `0x2a89b2eb[SelItemImage]`(uc) |
| `0x7e78d1d9` | `\UImage\第三版\d登陆界面\x选择服务器\x选择服务器_底框.spr` | `.spr` | shiina.pak | uimage.pak | `0x2a89b2eb[Main]`, `0x2a89b2eb[Main]`(uc) |
| `0x66c14049` | `\UImage\第三版\d登陆界面\y以有角色\h恢复人物_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[Transfer]`, `0xfb1b47c4[Transfer]`(uc) |
| `0x2732fe88` | `\UImage\第三版\d登陆界面\y以有角色\s删除人物_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[Del]`, `0xfb1b47c4[Del]`(uc) |
| `0x4a6104a8` | `\UImage\第三版\d登陆界面\y以有角色\x新建人物_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[New]`, `0xfb1b47c4[New]`(uc) |
| `0x6accd327` | `\UImage\第三版\d登陆界面\y以有角色\y以有角色底框.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[SelRole]`, `0xfb1b47c4[SelRole]`(uc) |
| `0x3ebe5a81` | `\UImage\第三版\d队伍\d队伍面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0xff78f807[ImgBack]` |
| `0xd7c46126` | `\UImage\第三版\d队伍\x小旗子.spr` | `.spr` | uimage.pak | uimage.pak | `0xff78f807[ImgPlayerFlag0]`, `0xff78f807[ImgPlayerFlag1]`, `0xff78f807[ImgPlayerFlag2]`, `0xff78f807[ImgPlayerFlag3]`, `0xff78f807[ImgPlayerFlag4]`, `0xff78f807[ImgPlayerFlag5]`, `0xff78f807[ImgPlayerFlag6]`, `0xff78f807[ImgPlayerFlag7]` |
| `0xfeea2bde` | `\UImage\第三版\h化境\神龙星图按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[LevelUpFairBtn]`, `0x3c652479[LevelUpFairBtn]`(uc) |
| `0x1f777227` | `\UImage\第三版\h好友\h好友面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x701d2957[Main]`, `0x701d2957[Main]`(uc) |
| `0x71862f64` | `\UImage\第三版\h好友\好友大按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x701d2957[BtnReject]`, `0x701d2957[BtnReject]`(uc) |
| `0x72963a81` | `\UImage\第三版\h好友\好友小按钮_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x701d2957[BtnFriend]`, `0x701d2957[BtnEnemy]`, `0x701d2957[BtnFriend]`(uc), `0x701d2957[BtnEnemy]`(uc) |
| `0xb750dd26` | `\UImage\第三版\JOJO1\01一级界面\主界面\交互.spr` | `.spr` | uimage.pak | uimage.pak | `0xf9a4d907[BntJiaoHu]`, `0xf9a4d907[BntJiaoHu]`(uc) |
| `0x5fa38ded` | `\UImage\第三版\JOJO1\01一级界面\主界面\切磋按钮.spr` | `.spr` | MISS | MISS | `0xbeade0c7[BtnViewMode_Enemy_x]` |
| `0x1c0b81c7` | `\UImage\第三版\JOJO1\01一级界面\主界面\屠杀按钮.spr` | `.spr` | MISS | MISS | `0xbeade0c7[BtnViewMode_Dropitem_x]`, `0xbeade0c7[BtnViewMode_Showplace_x]` |
| `0x9d26451b` | `\UImage\第三版\JOJO1\01一级界面\主界面\正常攻击按钮.spr` | `.spr` | MISS | MISS | `0xbeade0c7[BtnViewMode_Normal_x]` |
| `0xf33d81e3` | `\UImage\第三版\JOJO1\主界面数据－分页界面\技能\技能按钮.spr` | `.spr` | uimage.pak | uimage.pak | `0xdb793830[Book]` |
| `0xc3e5a66f` | `\UImage\第三版\JOJO1\地图\地图底图\缩小后坐标框.spr` | `.spr` | uimage.pak | uimage.pak | `0xa1b1d57c[ImgPosBar]`, `0x7d4f1e51[ImgPosBar]` |
| `0x08297256` | `\UImage\第三版\JOJO1\地图\地图底图\缩小后按钮框.spr` | `.spr` | uimage.pak | uimage.pak | `0xa1b1d57c[ImgHideBtnBar]`, `0x7d4f1e51[ImgHideBtnBar]` |
| `0xde7b2721` | `\UImage\第三版\JOJO1\地图\地图按钮\方向标_上.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnArrowUp]` |
| `0x7dd3a86f` | `\UImage\第三版\JOJO1\地图\地图按钮\方向标_下.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnArrowDown]` |
| `0x39fca2fb` | `\UImage\第三版\JOJO1\地图\地图按钮\方向标_右.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnArrowRight]` |
| `0xba68103b` | `\UImage\第三版\JOJO1\地图\地图按钮\方向标_左.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnArrowLeft]` |
| `0x30f3605e` | `\UImage\第三版\JOJO1\地图\标示.spr` | `.spr` | uimage.pak | uimage.pak | `0xa1b1d57c[Arrow]`, `0x7d4f1e51[Arrow]` |
| `0x83d49be6` | `\UImage\第三版\JOJO1\登陆界面\按钮\对话框.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[OnSelBgImg]` |
| `0xcaaca7b8` | `\UImage\第三版\JOJO1\登陆界面\选中以后光圈.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[ImgSelected]`, `0xfb1b47c4[ImgSelected]`(uc) |
| `0xf75ed1ba` | `\UImage\第三版\JOJO1\登陆界面\选中光圈.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[ImgHover]`, `0xfb1b47c4[ImgHover]`(uc) |
| `0xa9c93b30` | `\UImage\第三版\j交易\j交易面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x69104ac6[ImgBack]` |
| `0x62f64b9f` | `\UImage\第三版\j交易\s锁定光圈.spr` | `.spr` | uimage.pak | uimage.pak | `0x69104ac6[ImgBackLockOther]`, `0x69104ac6[ImgbackLockSelf]` |
| `0x4ef3e7b1` | `\UImage\第三版\j技能\s生活技能\k快捷采集按钮.spr` | `.spr` | uimage.pak | uimage.pak | `0xf9a4d907[BntJiaoHu8]`, `0xf9a4d907[BntJiaoHu8]`(uc) |
| `0xa4923df9` | `\UImage\第三版\j技能\w武功技能\m没门没派\m没门没派.spr` | `.spr` | uimage.pak | uimage.pak | `0xdb793830[Main0]` |
| `0xc4c7e065` | `\UImage\第三版\j经脉\经脉铜人.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnMeridian]`, `0x0c294e41[BtnMeridian]`(uc) |
| `0x0bafa29d` | `\UImage\第三版\logo\logo_300.spr` | `.spr` | shiina.pak | uimage.pak | `0xbeade0c7[Logo]` |
| `0x4a3cd55c` | `\UImage\第三版\l老版本\d大地图_边框.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[ImgShadow]` |
| `0x3d185544` | `\UImage\第三版\l老版本\s世界地图棋标.spr` | `.spr` | uimage.pak | uimage.pak | `0xbeade0c7[Sign]` |
| `0x9a5b2e92` | `\UImage\第三版\l老版本\x向上_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[btnPandMap]` |
| `0xfef0442b` | `\UImage\第三版\l老版本\x向下_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa1b1d57c[btnExpandMap]` |
| `0xb0e0a359` | `\UImage\第三版\l老版本\x小地图_世界地图按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[btnWorldMap]`, `0x7d4f1e51[btnWorldMap]`, `0xbeade0c7[btnWorldMap]` |
| `0xfb0e7c08` | `\UImage\第三版\l老版本\x小地图_坐标按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[btnDesPos]`, `0x7d4f1e51[btnDesPos]`, `0xbeade0c7[BtnInputPos]` |
| `0x1ab4818d` | `\UImage\第三版\l老版本\x小地图_放大地图按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[btnLargeMap]` |
| `0xd8653cfa` | `\UImage\第三版\l老版本\x小地图_旗子按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[btnFlag]` |
| `0xd03c8ebf` | `\UImage\第三版\l老版本\x小地图_生辰图.spr` | `.spr` | uimage.pak | uimage.pak | `0xa1b1d57c[ImgWeatherBar]`, `0x7d4f1e51[ImgWeatherBar]` |
| `0x456afc74` | `\UImage\第三版\l老版本\x小地图_边框.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[ImgShadow]` |
| `0x23ff34a3` | `\UImage\第三版\l老版本\x小地图面版.spr` | `.spr` | shiina.pak | uimage.pak | `0xa1b1d57c[ImgTitleBar]`, `0x7d4f1e51[ImgTitleBar]` |
| `0x8681c0b4` | `\UImage\第三版\l老版本\寻路设置.spr` | `.spr` | uimage.pak | uimage.pak | `0xbeade0c7[BtnOptions]` |
| `0x734b667e` | `\UImage\第三版\m每日指引\每日指引.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BtnJXDailyGuide]`, `0xf9a4d907[BtnJXDailyGuide]`(uc) |
| `0x02051ce4` | `\UImage\第三版\npc对话框\NPC对话框_大.spr` | `.spr` | uimage.pak | uimage.pak | `0x6c932e86[Main]`, `0x6c932e86[Main]`(uc) |
| `0xb8df6b1e` | `\UImage\第三版\r人物属性\d大面版底图.spr` | `.spr` | shiina.pak | uimage.pak | `0x7a35dec6[MainHead]`, `0x7a35dec6[MainHead]`(uc) |
| `0xe7b17276` | `\UImage\第三版\r人物属性\g社会关系.spr` | `.spr` | shiina.pak | uimage.pak | `0xc75537f6[Main]`, `0xc75537f6[Main]`(uc) |
| `0x2ec1a278` | `\uimage\第三版\r人物属性\j箭袋.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[ImgObjectBoxAnqi]`, `0x3c652479[ImgObjectBoxAnqi]`(uc) |
| `0x595b5d92` | `\UImage\第三版\r人物属性\r人物信息2.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[Main]`, `0x3c652479[Main]`(uc) |
| `0xe87ff9c2` | `\UImage\第三版\r人物属性\s升级按钮_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x3c652479[LevelUpBtn]`, `0x3c652479[LevelUpBtn]`(uc) |
| `0x589e13a2` | `\UImage\第三版\r人物属性\t头像框.spr` | `.spr` | shiina.pak | uimage.pak | `0xc75537f6[SelfPic]`, `0xc75537f6[SelfPic]`(uc) |
| `0x45432b9f` | `\UImage\第三版\r人物属性\数值显示2.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[AttributePad]`, `0x3c652479[AttributePad]`(uc), `0x3c652479[AttributePad2]`(uc) |
| `0xf8dfcb44` | `\UImage\第三版\r任务\r任务面版底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x30cd8627[ImgMain]` |
| `0x093ccca8` | `\UImage\第三版\r熔炼系统\铸造按钮.spr` | `.spr` | update_c.pak | MISS | `0x3c652479[btnArtifact]`(uc) |
| `0xdb5910d3` | `\UImage\第三版\s声望\声望按钮.spr` | `.spr` | MISS | MISS | `0x3c652479[btnPopSys]`, `0x3c652479[btnPopSys]`(uc) |
| `0x55beac7d` | `\UImage\第三版\s山河社稷图\s山河社稷图小按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntStateChess]`, `0xf9a4d907[BntStateChess]`(uc) |
| `0xa88f6489` | `\UImage\第三版\t通用\23x26按钮\b摆摊图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[MakeStallBtn]`, `0x4b7593bb[MakeStallBtn]`(uc), `0x0fd2045a[MakeStallBtn]` |
| `0xe05991b3` | `\UImage\第三版\t通用\23x26按钮\c折分图标-a.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[BtnSeparateItem]`, `0x4b7593bb[BtnSeparateItem]`(uc), `0x0fd2045a[BtnSeparateItem]`, `0xd869935d[BtnSeparate]` |
| `0xd11f0e8a` | `\UImage\第三版\t通用\23x26按钮\c查看_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu5]`, `0xf9a4d907[BntJiaoHu5]`(uc) |
| `0x58df71e1` | `\UImage\第三版\t通用\23x26按钮\g好友_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu3]`, `0xf9a4d907[BntJiaoHu3]`(uc) |
| `0x105bdf1a` | `\UImage\第三版\t通用\23x26按钮\g跟随_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu6]`, `0xf9a4d907[BntJiaoHu6]`(uc) |
| `0x17e483e4` | `\UImage\第三版\t通用\23x26按钮\j交易_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu1]`, `0xf9a4d907[BntJiaoHu1]`(uc) |
| `0xdf00aebd` | `\UImage\第三版\t通用\23x26按钮\k槐梧男_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x4b7593bb[OpenStatusBtn]`, `0x4b7593bb[OpenStatusBtn]`(uc), `0x0fd2045a[OpenStatusBtn]` |
| `0xdf7f80b9` | `\UImage\第三版\t通用\23x26按钮\m买入图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xd869935d[BtnPutMoney]`, `0x8bffef9a[BuyBtn]` |
| `0x54425d15` | `\UImage\第三版\t通用\23x26按钮\m卖出图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xd869935d[BtnGetMoney]`, `0x8bffef9a[SellBtn]` |
| `0xd03cc3ac` | `\UImage\第三版\t通用\23x26按钮\m密聊_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu7]`, `0xf9a4d907[BntJiaoHu7]`(uc) |
| `0x4247be2e` | `\UImage\第三版\t通用\23x26按钮\PK1_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Compare_1]`, `0x0c294e41[BtnFightMode_Compare_1]`(uc) |
| `0x02d4f92c` | `\UImage\第三版\t通用\23x26按钮\PK2_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Compare_2]`, `0x0c294e41[BtnFightMode_Compare_2]`(uc) |
| `0x437923ef` | `\UImage\第三版\t通用\23x26按钮\PK3_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Compare_3]`, `0x0c294e41[BtnFightMode_Compare_3]`(uc) |
| `0x445f9222` | `\UImage\第三版\t通用\23x26按钮\PK图标_屠杀.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Death]`, `0x0c294e41[BtnFightMode_Death]`(uc) |
| `0x8731b176` | `\UImage\第三版\t通用\23x26按钮\PK图标_战斗.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Tong]`, `0x0c294e41[BtnFightMode_Tong]`(uc) |
| `0x0424274e` | `\UImage\第三版\t通用\23x26按钮\PK图标_练功.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnFightMode_Normal]`, `0x0c294e41[BtnFightMode_Normal]`(uc) |
| `0x59d63d23` | `\UImage\第三版\t通用\23x26按钮\p跑步图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x0c294e41[BtnMotionState_Run]`, `0x0c294e41[BtnMotionState_Run]`(uc) |
| `0x22c9a4e4` | `\UImage\第三版\t通用\23x26按钮\x修改密码图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xd869935d[BtnPassword]` |
| `0x927d5d4a` | `\UImage\第三版\t通用\23x26按钮\x修理图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x8bffef9a[RepairBtn]` |
| `0xb4c9dece` | `\UImage\第三版\t通用\23x26按钮\z组队_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu2]`, `0xf9a4d907[BntJiaoHu2]`(uc) |
| `0x52eabb9c` | `\UImage\第三版\t通用\23x26按钮\z走路图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x0c294e41[BtnMotionState_Walk]`, `0x0c294e41[BtnMotionState_Walk]`(uc) |
| `0x594e2a17` | `\UImage\第三版\t通用\23x26按钮\鉴定图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x8bffef9a[JudgeBtn]` |
| `0x6a161379` | `\UImage\第三版\t通用\a按钮\2字按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa6e77a63[BtnCancel]`, `0xa6e77a63[BtnCancel]`(uc), `0x69104ac6[CancelBtn]`, `0x6b461df4[BtnMarkPrice]`, `0x7bc72b99[BtnCancel]`, `0xc568dd1f[BtnRefresh]`, `0x8ab9408f[btnHandinMaterial_0]`, `0x8ab9408f[btnHandinMaterial_1]`, `0x8ab9408f[btnHandinMaterial_2]`, `0x8ab9408f[btnHandinMaterial_3]`, `0x8ab9408f[btnHandinMaterial_4]`, `0x6811a646[Confirm]`, `0x6811a646[Cancel]` |
| `0x29b0d928` | `\UImage\第三版\t通用\a按钮\3字按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa6e77a63[BtnOk]`, `0xa6e77a63[BtnOk]`(uc), `0x69104ac6[OkBtn]`, `0x69104ac6[TradeBtn]`, `0xd05ea8b1[BtnOK]`, `0xd05ea8b1[BtnCancel]`, `0xff78f807[BtnBuildTeam]`, `0xff78f807[BtnInvite]`, `0xff78f807[BtnApplyJoin]`, `0xff78f807[BtnKick]`, `0xff78f807[BtnAppoint]`, `0xff78f807[BtnRefresh]`, `0xff78f807[BtnDismiss]`, `0xff78f807[BtnLeave]`, `0x1dd8769d[BtnUpdateMsg]`, `0x1dd8769d[BtnTongAgent]`, `0x1dd8769d[BtnTongKick]`, `0x1dd8769d[BtnTongDemise]`, `0x1dd8769d[BtnTongMemberRemove]`, `0x1dd8769d[BtnTongExit]`, `0x311672b3[BtnUpdateMsg]`, `0x1aba112e[OkBtn]`, `0x1aba112e[CancelBtn]`, `0x39e0499c[OkBtn]`, `0x39e0499c[CancelBtn]`, `0xcbdbe826[BtnOK]`, `0xcbdbe826[BtnCancel]`, `0xa64f06af[BtnOK]`, `0xa64f06af[BtnCancel]`, `0xd0f94be0[BtnOK]`, `0xd0f94be0[BtnCancel]`, `0xf1f23506[BtnOK]`, `0xf1f23506[BtnCancel]`, `0x951c85d8[OkBtn]`, `0x951c85d8[CancelBtn]` |
| `0x4d7a4f42` | `\UImage\第三版\t通用\a按钮\4字按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x2a89b2eb[BtnNextPage]`, `0x2a89b2eb[BtnPreviousPage]`, `0x2a89b2eb[BtnNextPage]`(uc), `0x2a89b2eb[BtnPreviousPage]`(uc), `0xb0809fc5[BtnLock]`, `0xb0809fc5[BtnUnlock]`, `0xb0809fc5[BtnViewLockItem]`, `0xb0809fc5[BtnConfirmUnlock]`, `0xa6e77a63[BtnDefaultMode]`, `0xa6e77a63[BtnGameHelp]`, `0xa6e77a63[BtnDefaultMode]`(uc), `0xa6e77a63[BtnGameHelp]`(uc), `0x6b461df4[BtnSwitchStall]`, `0x6b461df4[BtnCancelStall]`, `0x6b461df4[BtnViewMessage]`, `0x7bc72b99[BtnBuyIn]`, `0x7bc72b99[BtnLeftMessage]`, `0xc568dd1f[BtnTongTitle]`, `0x311672b3[BtnUpdateLimit]`, `0x8ab9408f[BtnChangeTotem]`, `0x8ab9408f[BtnShop]`, `0xab7af56a[Confirm]`, `0xab7af56a[Cancel]`, `0x248f22a9[Confirm]`, `0x248f22a9[Cancel]`, `0x6c932e86[FirstBtn]`, `0x6c932e86[SecondBtn]`, `0x6c932e86[FirstBtn]`(uc), `0x6c932e86[SecondBtn]`(uc) |
| `0x8d5f9012` | `\UImage\第三版\t通用\a按钮\4字按钮_红_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x6811a646[ForceUnlock]`, `0x6811a646[CancelForceUnlock]` |
| `0x8996a7ea` | `\UImage\第三版\t通用\a按钮\b帮助按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu10]`, `0xf9a4d907[BntJiaoHu10]`(uc) |
| `0xe2b2d84a` | `\UImage\第三版\t通用\a按钮\b帮派图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnBangPai]`, `0x0c294e41[BtnBangPai]`(uc) |
| `0xbcbd6d44` | `\UImage\第三版\t通用\a按钮\b背包图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[BtnExBag]`, `0x4b7593bb[BtnExBag]`(uc), `0x0fd2045a[BtnExBag]`, `0x0c294e41[BtnDaoJu]`, `0x0c294e41[BtnDaoJu]`(uc) |
| `0x201f85f9` | `\UImage\第三版\t通用\a按钮\c错_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x3c652479[BtnAttribPointModifyCancel]`, `0x3c652479[BtnAttribPointModifyCancel]`(uc) |
| `0x24414e0e` | `\UImage\第三版\t通用\a按钮\d大面版分页按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7a35dec6[BtnInfoPad_0]`, `0x7a35dec6[BtnInfoPad_1]`, `0x7a35dec6[BtnInfoPad_2]`, `0x7a35dec6[BtnInfoPad_3]`, `0x7a35dec6[BtnInfoPad_4]`, `0x7a35dec6[BtnInfoPad_5]`, `0x7a35dec6[BtnInfoPad_0]`(uc), `0x7a35dec6[BtnInfoPad_1]`(uc), `0x7a35dec6[BtnInfoPad_2]`(uc), `0x7a35dec6[BtnInfoPad_3]`(uc), `0x7a35dec6[BtnInfoPad_4]`(uc), `0x7a35dec6[BtnInfoPad_5]`(uc), `0xf428b83a[BtnTongMainPad_2]`, `0xf428b83a[BtnTongMainPad_0]`, `0xf428b83a[BtnTongMainPad_1]`, `0xf428b83a[BtnTongMainPad_3]` |
| `0xe0bffabf` | `\UImage\第三版\t通用\a按钮\d对_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x3c652479[BtnAttribPointModifyOK]`, `0x3c652479[BtnAttribPointModifyOK]`(uc) |
| `0x6983f2cf` | `\UImage\第三版\t通用\a按钮\d对勾_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xfb1b47c4[btnAgreeMent]`(uc), `0xa88348cf[btnAgreeMent]`, `0xc568dd1f[BtnOnLine]`, `0x311672b3[BtnCheckBoxMode]` |
| `0x0800fcf8` | `\UImage\第三版\t通用\a按钮\d对勾_无a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[RoleIndex0]`, `0xfb1b47c4[RoleIndex1]`, `0xfb1b47c4[RoleIndex2]`, `0xfb1b47c4[RoleIndex0]`(uc), `0xfb1b47c4[RoleIndex1]`(uc), `0xfb1b47c4[RoleIndex2]`(uc) |
| `0x0eb70191` | `\UImage\第三版\t通用\a按钮\d对勾_无有a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[Remember_SRD]`, `0x7676fac8[Remember]`, `0x7676fac8[MiniKeyboard_SRD]`, `0x7676fac8[MiniKeyboard]`, `0x7676fac8[Remember_SRD]`(uc), `0x7676fac8[Remember]`(uc), `0x7676fac8[MiniKeyboard_SRD]`(uc), `0x7676fac8[MiniKeyboard]`(uc), `0x3c652479[CheckButton]`, `0x3c652479[CheckButton]`(uc), `0xbeade0c7[BtnOption1]`, `0xbeade0c7[BtnOption2]`, `0xbeade0c7[BtnOption3]`, `0x701d2957[BtnCheckInvisible]`, `0x701d2957[BtnCheckInvisible]`(uc), `0xa6e77a63[BtnFullScreenMode]`, `0xa6e77a63[BtnHideNearPlayer]`, `0xa6e77a63[BtnAllowExchange]`, `0xa6e77a63[BtnWindowMode]`, `0xa6e77a63[BtnLightSwitch]`, `0xa6e77a63[BtnShowOutfits]`, `0xa6e77a63[BtnShowEnhance]`, `0xa6e77a63[BtnFullScreenMode]`(uc), `0xa6e77a63[BtnHideNearPlayer]`(uc), `0xa6e77a63[BtnAllowExchange]`(uc), `0xa6e77a63[BtnWindowMode]`(uc), `0xa6e77a63[BtnLightSwitch]`(uc), `0xa6e77a63[BtnShowOutfits]`(uc), `0xa6e77a63[BtnShowEnhance]`(uc), `0xff78f807[BtnRejectBuildTeam]`, `0xff78f807[BtnGoodsLeader]`, `0xff78f807[BtnGoodsInOrder]`, `0xff78f807[BtnGoodsIndividual]`, `0xff78f807[BtnGoodsShare]` |
| `0x60c5a6d5` | `\UImage\第三版\t通用\a按钮\d打坐图标_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x0c294e41[BtnMotionState_Sit]`, `0x0c294e41[BtnMotionState_Sit]`(uc) |
| `0x4c5312ce` | `\UImage\第三版\t通用\a按钮\d队伍图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnZuDui]`, `0x0c294e41[BtnZuDui]`(uc) |
| `0xec149ecc` | `\UImage\第三版\t通用\a按钮\g关闭_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7a35dec6[BtnClose]`, `0x7a35dec6[BtnClose]`(uc), `0x4b7593bb[CloseBtn]`, `0x4b7593bb[CloseBtn]`(uc), `0x0fd2045a[CloseBtn]`, `0xb0809fc5[BtnClose]`, `0xc6f24499[BtnClose]`, `0xf6ac8088[BtnClose]`, `0xf6ac8088[BtnClose]`(uc), `0xbeade0c7[BtnClose]`, `0x30cd8627[BtnClose]`, `0x701d2957[CloseBtn]`, `0x701d2957[CloseBtn]`(uc), `0xa6e77a63[BtnClose]`, `0xa6e77a63[BtnClose]`(uc), `0x69104ac6[BtnClose]`, `0x6b461df4[BtnClose]`, `0x7bc72b99[BtnClose]`, `0xff78f807[BtnCancel]`, `0xf428b83a[BtnClose]`, `0xd869935d[BtnClose]`, `0x8bffef9a[CloseBtn]`, `0x248f22a9[Close]`, `0x6811a646[Close]` |
| `0x23c296dd` | `\UImage\第三版\t通用\a按钮\h好友图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnHaoYou]`, `0x0c294e41[BtnHaoYou]`(uc) |
| `0x87a36a7b` | `\uimage\第三版\t通用\a按钮\j减号_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[DecAttrBtns]`, `0x3c652479[DecAttrBtns]`(uc), `0xa6e77a63[BtnMusicDown]`, `0xa6e77a63[BtnSoundDown]`, `0xa6e77a63[BtnMusicDown]`(uc), `0xa6e77a63[BtnSoundDown]`(uc), `0xd05ea8b1[BtnDecrease]`, `0xcbdbe826[BtnDecrease]`, `0xa64f06af[BtnDecrease]`, `0xd0f94be0[BtnDecrease]` |
| `0x23ba9e02` | `\uimage\第三版\t通用\a按钮\j加号_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[AddAttrBtns]`, `0x3c652479[AddAttrBtns]`(uc), `0xa6e77a63[BtnMusicUp]`, `0xa6e77a63[BtnSoundUp]`, `0xa6e77a63[BtnMusicUp]`(uc), `0xa6e77a63[BtnSoundUp]`(uc), `0xd05ea8b1[BtnIncrease]`, `0xcbdbe826[BtnIncrease]`, `0xa64f06af[BtnIncrease]`, `0xd0f94be0[BtnIncrease]` |
| `0x139b4ef9` | `\UImage\第三版\t通用\a按钮\k槐梧男_a.spr` | `.spr` | uimage.pak | uimage.pak | `0x0c294e41[BtnRoleInfo]`, `0x0c294e41[BtnRoleInfo]`(uc) |
| `0x720eeba5` | `\UImage\第三版\t通用\a按钮\m每日指引.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[SortOutItem]`, `0x4b7593bb[SortOutItem]`(uc), `0xd869935d[BtnSortOut]` |
| `0xf00a866d` | `\UImage\第三版\t通用\a按钮\r任务图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnRenWu]`, `0x0c294e41[BtnRenWu]`(uc) |
| `0x8fe462cb` | `\UImage\第三版\t通用\a按钮\s上下滑动钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xc75537f6[TitleList_Scroll_Btn]`, `0xc75537f6[TitleList_Scroll_Btn]`(uc), `0x617a4d01[ListIndex_Scroll_Btn]`, `0x617a4d01[ScrollIndex_Btn]`, `0x617a4d01[ListTaskStep_Scroll_Btn]`, `0x181bce67[SizeBtn]`, `0x181bce67[ChatRoom_Scroll_Btn]`, `0x181bce67[SizeBtn]`(uc), `0x181bce67[ChatRoom_Scroll_Btn]`(uc), `0x701d2957[FriendScroll_Btn]`, `0x701d2957[FriendScroll_Btn]`(uc), `0xff78f807[ScrollNearby_Btn]`, `0x1dd8769d[TreeMember_Scroll_Btn]`, `0xc568dd1f[Filter_listFilter_Scroll_Btn]`, `0xc568dd1f[ScrollMemberList_Btn]` |
| `0x74c69c59` | `\UImage\第三版\t通用\a按钮\s锁关_储物箱_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xd869935d[BtnLock]` |
| `0x8b756060` | `\UImage\第三版\t通用\a按钮\w武功技能图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnSkill]`, `0x0c294e41[BtnSkill]`(uc) |
| `0x462a8653` | `\UImage\第三版\t通用\a按钮\w问号_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7a35dec6[BtnHelp]`, `0x7a35dec6[BtnHelp]`(uc), `0x4b7593bb[BtnHelp]`, `0x4b7593bb[BtnHelp]`(uc), `0x0fd2045a[BtnHelp]`, `0xc6f24499[BtnHelp]`, `0xf6ac8088[BtnHelp]`, `0xf6ac8088[BtnHelp]`(uc), `0x30cd8627[BtnHelp]`, `0x701d2957[BtnHelp]`, `0x701d2957[BtnHelp]`(uc), `0xa6e77a63[BtnHelp]`, `0xa6e77a63[BtnHelp]`(uc), `0x69104ac6[BtnHelp]`, `0x6b461df4[BtnHelp]`, `0x7bc72b99[BtnHelp]`, `0xff78f807[BtnHelp]`, `0xf428b83a[BtnHelp]`, `0xd869935d[BtnHelp]`, `0x8bffef9a[BtnHelp]` |
| `0x51485c80` | `\UImage\第三版\t通用\a按钮\x向上_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[ScrollUp]`, `0xfb1b47c4[ScrollUp]`(uc), `0xc75537f6[BtnScrollUp]`, `0xc75537f6[BtnScrollUp]`(uc), `0xf6ac8088[BtnMainPrePage]`, `0xf6ac8088[BtnMainPrePage]`(uc), `0x617a4d01[BtnScrollUp1]`, `0x617a4d01[BtnScrollUp2]`, `0x181bce67[ChatRoom_Up]`, `0x181bce67[ChatRoom_Up]`(uc), `0x701d2957[ScrollUp]`, `0x701d2957[ScrollUp]`(uc), `0xff78f807[ScrollUp]`, `0x1dd8769d[ScrollUp]`, `0xc568dd1f[ScrollUp]` |
| `0x5b9e939b` | `\UImage\第三版\t通用\a按钮\x向上打开_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf6ac8088[BtnMainExpand]`, `0xf6ac8088[BtnMainExpand]`(uc), `0xc568dd1f[BtnUpdateTitleName]` |
| `0x08bcdada` | `\UImage\第三版\t通用\a按钮\x向下_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[ScrollDown]`, `0xfb1b47c4[ScrollDown]`(uc), `0xc75537f6[BtnScrollDown]`, `0xc75537f6[BtnScrollDown]`(uc), `0xf6ac8088[BtnMainNextPage]`, `0xf6ac8088[BtnMainNextPage]`(uc), `0x617a4d01[BtnScrollDown1]`, `0x617a4d01[BtnScrollDown2]`, `0x181bce67[ChatRoom_Down]`, `0x181bce67[ChatRoom_Down]`(uc), `0x701d2957[ScrollDown]`, `0x701d2957[ScrollDown]`(uc), `0xff78f807[ScrollDown]`, `0x1dd8769d[ScrollDown]`, `0xc568dd1f[ScrollDown]` |
| `0xcde84feb` | `\UImage\第三版\t通用\a按钮\x向下打开_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7676fac8[droplistDetectionFrequency]`, `0x7676fac8[droplistDetectionFrequency]`(uc), `0xc75537f6[TitleList]`, `0xc75537f6[TitleList]`(uc), `0xf6ac8088[BtnMainPand]`, `0xf6ac8088[BtnMainPand]`(uc), `0x181bce67[ChatRoom_Bottom]`, `0x181bce67[ChatRoom_Bottom]`(uc), `0xa6e77a63[BtnPopMenu]`, `0xa6e77a63[BtnPopMenu]`(uc), `0xc568dd1f[Filter_listFilter]` |
| `0x8791d2b6` | `\UImage\第三版\t通用\a按钮\x向右_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0fd2045a[BtnNextPage]`, `0xf9a4d907[BtnUnexpand]`, `0xf9a4d907[BtnUnexpand]`(uc), `0xd869935d[BtnNextPage]`, `0x8bffef9a[NextPageBtn]` |
| `0x05bab752` | `\UImage\第三版\t通用\a按钮\x向左_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0fd2045a[BtnPrevPage]`, `0xf9a4d907[BtnExpand]`, `0xf9a4d907[BtnExpand]`(uc), `0xd869935d[BtnPrevPage]`, `0x8bffef9a[PrePageBtn]` |
| `0x373b51db` | `\UImage\第三版\t通用\a按钮\x小面版分页按钮_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xc6f24499[BtnInfoPad_0]`, `0xc6f24499[BtnInfoPad_1]`, `0xc6f24499[BtnInfoPad_2]`, `0xc6f24499[BtnInfoPad_3]` |
| `0xd5e14c51` | `\UImage\第三版\t通用\a按钮\x系统菜单图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnXiTong]`, `0x0c294e41[BtnXiTong]`(uc) |
| `0x80712825` | `\UImage\第三版\t通用\a按钮\y右转_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[btnTurnLeft]`, `0x3c652479[Bntyouzuang]`, `0x3c652479[Bntyouzuang]`(uc) |
| `0x33fe0869` | `\UImage\第三版\t通用\a按钮\z左转_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xa88348cf[btnTurnRight]`, `0x3c652479[Bntzouzuang]`, `0x3c652479[Bntzouzuang]`(uc) |
| `0x9f21cd84` | `\UImage\第三版\t通用\t图素\b摆摊_箱子_店铺面版_底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x6b461df4[ImgBack]`, `0x7bc72b99[ImgBack]`, `0xd869935d[ImgBack]`, `0x8bffef9a[ImgBack]` |
| `0x6642f4ee` | `\UImage\第三版\t通用\t图素\d底\内底_2.spr` | `.spr` | uimage.pak | uimage.pak | `0x8ab9408f[MsgList]` |
| `0x21e05fac` | `\UImage\第三版\t通用\t图素\d队旗.spr` | `.spr` | uimage.pak | uimage.pak | `0x0fd376e4[Flag1]`, `0x0fd376e4[Flag2]`, `0x0fd376e4[Flag3]`, `0x0fd376e4[Flag4]`, `0x0fd376e4[Flag5]`, `0x0fd376e4[Flag6]`, `0x0fd376e4[Flag7]` |
| `0x79ff3d55` | `\UImage\第三版\t通用\t图素\f负重图标.spr` | `.spr` | uimage.pak | uimage.pak | `0xd05ea8b1[ImgWeight]`, `0xcbdbe826[ImgWeight]`, `0xa64f06af[ImgWeight]`, `0xd0f94be0[ImgWeight]` |
| `0xd48a89d4` | `\UImage\第三版\t通用\t图素\j金币.spr` | `.spr` | uimage.pak | uimage.pak | `0xd05ea8b1[ImgGold]`, `0xd869935d[ImgGold]`, `0x1aba112e[ImageGold]`, `0x39e0499c[ImageGold]`, `0xcbdbe826[ImgGold]`, `0xa64f06af[ImgGold]`, `0xd0f94be0[ImgGold]`, `0xf1f23506[ImgGold]` |
| `0xcfa95029` | `\UImage\第三版\t通用\t图素\t图标按钮底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x8bffef9a[imgditu1]`, `0x8bffef9a[imgditu2]`, `0x8bffef9a[imgditu3]`, `0x8bffef9a[imgditu4]` |
| `0x7202a630` | `\UImage\第三版\t通用\t图素\t铜币.spr` | `.spr` | uimage.pak | uimage.pak | `0xd05ea8b1[ImgCopper]`, `0xd869935d[ImgCopper]`, `0x1aba112e[ImageCopper]`, `0x39e0499c[ImageCopper]`, `0xcbdbe826[ImgCopper]`, `0xa64f06af[ImgCopper]`, `0xd0f94be0[ImgCopper]`, `0xf1f23506[ImgCopper]` |
| `0xd80dd301` | `\UImage\第三版\t通用\t图素\w物品格子.spr` | `.spr` | uimage.pak | uimage.pak | `0x0fd2045a[ItemBoxbg]` |
| `0xcd817461` | `\UImage\第三版\t通用\t图素\x向上_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnPandMap]` |
| `0xa4f5f90b` | `\UImage\第三版\t通用\t图素\x向下_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnExpandMap]` |
| `0x9c5a7422` | `\UImage\第三版\t通用\t图素\x小地图_放大地图按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnLargeMap]` |
| `0x99d3fb42` | `\UImage\第三版\t通用\t图素\x小地图_旗子按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnFlag]` |
| `0x96fbba52` | `\UImage\第三版\t通用\t图素\x小地图_缩小地图按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x7d4f1e51[btnSmallMap]` |
| `0x5177cfc6` | `\UImage\第三版\t通用\t图素\x小小面版底图.spr` | `.spr` | uimage.pak | uimage.pak | `0xd05ea8b1[ImgMain]`, `0x1aba112e[Main]`, `0x39e0499c[Main]`, `0xcbdbe826[ImgMain]`, `0xa64f06af[ImgMain]`, `0xd0f94be0[ImgMain]`, `0xf1f23506[ImgMain]`, `0x951c85d8[Main]` |
| `0x7e1ca881` | `\UImage\第三版\t通用\t图素\x小小面版底图2.spr` | `.spr` | uimage.pak | uimage.pak | `0x248f22a9[Main]`, `0x6811a646[Main]` |
| `0x7a84ee78` | `\UImage\第三版\t通用\t图素\x小小面版底图3.spr` | `.spr` | uimage.pak | uimage.pak | `0xb0809fc5[Main]`, `0xab7af56a[Main]` |
| `0xc21e8c53` | `\UImage\第三版\t通用\t图素\x小面版底图.spr` | `.spr` | shiina.pak | uimage.pak | `0xc6f24499[MainHead]`, `0xa6e77a63[Main]`, `0xa6e77a63[Main]`(uc), `0x6b461df4[Main]`, `0x7bc72b99[Main]`, `0xd869935d[ImgMain]`, `0x8bffef9a[Main]` |
| `0xa5296b6e` | `\UImage\第三版\t通用\t图素\x小黑框.spr` | `.spr` | uimage.pak | uimage.pak | `0xd869935d[_New_2_]`, `0x8bffef9a[imgditu6]` |
| `0x766e5feb` | `\UImage\第三版\t通用\t图素\y银币.spr` | `.spr` | uimage.pak | uimage.pak | `0xd05ea8b1[ImgSliver]`, `0xd869935d[ImgSliver]`, `0x1aba112e[ImageSliver]`, `0x39e0499c[ImageSliver]`, `0xcbdbe826[ImgSliver]`, `0xa64f06af[ImgSliver]`, `0xd0f94be0[ImgSliver]`, `0xf1f23506[ImgSliver]` |
| `0xdd819758` | `\UImage\第三版\t通用\t图素\z中面版底图.spr` | `.spr` | uimage.pak | uimage.pak | `0x69104ac6[Main]`, `0xff78f807[Main]` |
| `0x6523d99b` | `\UImage\第三版\w五行天仪\流光.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[Obj_Effect_21]`, `0x3c652479[Obj_Effect_22]`, `0x3c652479[Obj_Effect_23]`, `0x3c652479[Obj_Effect_21]`(uc), `0x3c652479[Obj_Effect_22]`(uc), `0x3c652479[Obj_Effect_23]`(uc) |
| `0xe2bb4b5e` | `\UImage\第三版\w五行战印\按钮.spr` | `.spr` | update_c.pak | uimage.pak | `0x3c652479[btnIncuse]`(uc) |
| `0x276d6152` | `\UImage\第三版\w物品锁定\强制解锁状态.spr` | `.spr` | uimage.pak | uimage.pak | `0x3c652479[BtnForceUnlock]`, `0x3c652479[BtnForceUnlock]`(uc) |
| `0x48559572` | `\UImage\第三版\w物品锁定\装备锁定修改密码按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[BtnPassword]`, `0x4b7593bb[BtnPassword]`(uc) |
| `0x407a9a18` | `\UImage\第三版\w物品锁定\装备锁定按钮.spr` | `.spr` | shiina.pak | uimage.pak | `0x4b7593bb[BtnLock]`, `0x4b7593bb[BtnLock]`(uc) |
| `0xb8e22d6f` | `\UImage\第三版\w物品锁定\解锁状态.spr` | `.spr` | shiina.pak | uimage.pak | `0x3c652479[BtnItemUnlocking]`, `0x3c652479[BtnItemUnlocking]`(uc) |
| `0x8149a2a5` | `\uimage\第三版\x新马具装备\弹出按钮.spr` | `.spr` | MISS | MISS | `0x3c652479[btnOpenAttr2]`(uc) |
| `0xbf913d5a` | `\uimage\第三版\x新马具装备\收回按钮.spr` | `.spr` | MISS | MISS | `0x3c652479[btnCloseAttr2]`(uc) |
| `0xf1d63b5b` | `\UImage\第三版\x精力\精力值底图.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BtnEnergy]`, `0xf9a4d907[BtnEnergy]`(uc) |
| `0xd8056635` | `\UImage\第三版\x精力\精力值条.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[ImgEnergyProcess]`, `0xf9a4d907[ImgEnergyProcess]`(uc) |
| `0x8e624f16` | `\UImage\第三版\x系统设置\x系统设置面版_底图.spr` | `.spr` | shiina.pak | uimage.pak | `0xa6e77a63[ImgBack]`, `0xa6e77a63[ImgBack]`(uc) |
| `0x8b3a1fb5` | `\UImage\第三版\x系统设置\音乐按钮_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xa6e77a63[ScrollMusic_Btn]`, `0xa6e77a63[ScrollSound_Btn]`, `0xa6e77a63[ScrollMusic_Btn]`(uc), `0xa6e77a63[ScrollSound_Btn]`(uc) |
| `0x38578ed7` | `\UImage\第三版\z主界面\a按钮\b表情图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnBiaoQing]`, `0x0c294e41[BtnBiaoQing]`(uc) |
| `0xc0181e7a` | `\UImage\第三版\z主界面\a按钮\d动作图标_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnZhiTiDongZhuo]`, `0x0c294e41[BtnZhiTiDongZhuo]`(uc) |
| `0xad3c87f6` | `\UImage\第三版\z主界面\a按钮\h回车_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnSendMessage]`, `0x0c294e41[BtnSendMessage]`(uc) |
| `0xbd14e7de` | `\UImage\第三版\z主界面\a按钮\p频道分页_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x181bce67[TabButton]`, `0x181bce67[TabButton]`(uc) |
| `0xa94a6f57` | `\UImage\第三版\z主界面\a按钮\s锁定关_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xf6ac8088[BarLock]`, `0xf6ac8088[BarLock]`(uc) |
| `0x174d8d67` | `\UImage\第三版\z主界面\a按钮\s锁定开_a.spr` | `.spr` | uimage.pak | uimage.pak | `0xf6ac8088[BarUnlock]`, `0xf6ac8088[BarUnlock]`(uc) |
| `0x1c743152` | `\UImage\第三版\z主界面\a按钮\w网速_a.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[NetSpeed]`, `0x0c294e41[NetSpeed]`(uc) |
| `0x8e398e80` | `\UImage\第三版\z主界面\j交互按钮\查看_a.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu4]`, `0xf9a4d907[BntJiaoHu4]`(uc) |
| `0x920a4485` | `\UImage\第三版\z主界面\t图素\k快捷栏.spr` | `.spr` | shiina.pak | uimage.pak | `0xf6ac8088[Main]`, `0xf6ac8088[Main_01]`, `0xf6ac8088[Main_02]`, `0xf6ac8088[Main_03]`, `0xf6ac8088[Main]`(uc), `0xf6ac8088[Main_01]`(uc), `0xf6ac8088[Main_02]`(uc), `0xf6ac8088[Main_03]`(uc) |
| `0x59102b6e` | `\UImage\第三版\z主界面\t图素\k快捷栏扩展框.spr` | `.spr` | shiina.pak | uimage.pak | `0xf6ac8088[SubBarImg]`, `0xf6ac8088[SubBarImg]`(uc) |
| `0x7dcfb691` | `\UImage\第三版\z主界面\t图素\l聊天输入框.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[WndMain]`, `0x0c294e41[WndMain_01]`, `0x0c294e41[WndMain_02]`, `0x0c294e41[WndMain_03]`, `0x0c294e41[WndMain]`(uc), `0x0c294e41[WndMain_01]`(uc), `0x0c294e41[WndMain_02]`(uc), `0x0c294e41[WndMain_03]`(uc) |
| `0xcbd91e9e` | `\UImage\第三版\z战场\战场报名.spr` | `.spr` | shiina.pak | uimage.pak | `0x0c294e41[BtnBattleGround]`, `0x0c294e41[BtnListCombatState_Battle]`, `0x0c294e41[BtnListCombatState_GestConvention]`, `0x0c294e41[BtnList3V3Info]`, `0x0c294e41[BtnListCombatState_pvp]`, `0x0c294e41[BtnBattleGround]`(uc), `0x0c294e41[BtnListCombatState_Battle]`(uc), `0x0c294e41[BtnListCombatState_GestConvention]`(uc), `0x0c294e41[BtnList3V3Info]`(uc), `0x0c294e41[BtnListCombatState_pvp]`(uc) |
| `0xcd8ba7a4` | `\UImage\第三版\z战场\战场频道图标.spr` | `.spr` | shiina.pak | uimage.pak | `0xf9a4d907[BntJiaoHu9]`, `0xf9a4d907[BntJiaoHu9]`(uc) |
| `0x3cbaa9f5` | `\UImage\表情符等\碎银.spr` | `.spr` | shiina.pak | uimage.pak | `0xcbdbe826[ImgMoneySY]` |

### Non-`Image=` `.spr` References (90 distinct hashes across 51 audited layouts)

| Hash | Key(s) | Path | `EoPiVIP` PAK | 5-PAK Source | Referencing Layout & Section(s) |
| --- | --- | --- | --- | --- | --- |
| `0xe277c438` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－GM频道.spr` | spr.pak | spr.pak | `0x181bce67[H� th鑞g]` |
| `0x50d91112` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－世界频道.spr` | spr.pak | spr.pak | `0x181bce67[Th� gi韎]` |
| `0xb6d58e29` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－城市频道.spr` | spr.pak | spr.pak | `0x181bce67[Th祅h]` |
| `0x2c66b90e` | `Friend_TextImage` | `\Spr\Ui3\主界面\聊天频道图示－好友频道.spr` | spr.pak | spr.pak | `0x181bce67[MSNRoom]` |
| `0x3f326ccf` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－守方频道.spr` | MISS | MISS | `0x181bce67[Phe th馹]` |
| `0x4bbac1b0` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－攻方频道.spr` | MISS | MISS | `0x181bce67[Phe c玭g]` |
| `0x64f8476e` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－联盟频道.spr` | spr.pak | spr.pak | `0x181bce67[Li猲 minh bang h閕]` |
| `0x50304af7` | `Self_TextImage` | `\Spr\Ui3\主界面\聊天频道图示－自己说.spr` | spr.pak | spr.pak | `0x181bce67[MSNRoom]` |
| `0x69f46c8c` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－门派频道.spr` | spr.pak | spr.pak | `0x181bce67[M玭]` |
| `0xa524cb21` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－闲聊频道.spr` | MISS | MISS | `0x181bce67[M芻 nh]`, `0x181bce67[Nh祅 t竛]` |
| `0xf434779f` | `TextImage` | `\Spr\Ui3\主界面\聊天频道图示－附近频道.spr` | spr.pak | spr.pak | `0x181bce67[G莕]` |
| `0x206e74a3` | `FlagImage` | `\Spr\Ui3\小地图\地图小旗帜.spr` | spr.pak | spr.pak | `0xa1b1d57c[BtnFlag]`, `0x7d4f1e51[BtnFlag]` |
| `0xb1fc4d4d` | `MenuImage` | `\UImage\Ui3\主界面按钮\城市频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Th祅h]` |
| `0x35f5c75e` | `TextImage` | `\UImage\Ui3\主界面按钮\城聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Tuy襫 Ch﹗ th祅h]`, `0x181bce67[Th祅h Й th祅h]`, `0x181bce67[Tng Dng th祅h]` |
| `0x372416ab` | `MenuImage` | `\UImage\Ui3\主界面按钮\守方频道选择.spr` | MISS | MISS | `0x181bce67[Phe th馹]` |
| `0x926d1819` | `TextImage` | `\UImage\Ui3\主界面按钮\守聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Phe th� Tuy襫 Ch﹗ th祅h]`, `0x181bce67[Phe th� Th祅h Й th祅h]`, `0x181bce67[Phe th� Tng Dng th祅h]` |
| `0x89fa2983` | `MenuImage` | `\UImage\Ui3\主界面按钮\攻方频道选择.spr` | MISS | MISS | `0x181bce67[Phe c玭g]` |
| `0x82587221` | `TextImage` | `\UImage\Ui3\主界面按钮\攻聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Phe c玭g Tuy襫 Ch﹗]`, `0x181bce67[Phe c玭g Th祅h Й th祅h]`, `0x181bce67[Phe c玭g Tng Dng th祅h]` |
| `0x41ace3ce` | `MenuImage` | `\UImage\Ui3\主界面按钮\联盟频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Li猲 minh bang h閕]` |
| `0xdfaaaa8c` | `Image_0`, `Image_1`, `Image_5`, `Image_7`, `Image_10`, `Image_13`, `Image_16`, `Image_19`, `Image_22`, `Image_24`, `Image_28` | `\UImage\流派标记\24x24\00_无门无派.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x9933e9ce` | `Image_2` | `\UImage\流派标记\24x24\02_少林俗家.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xf83cc0f0` | `Image_3` | `\UImage\流派标记\24x24\03_少林禅宗.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xd086a807` | `Image_4` | `\UImage\流派标记\24x24\04_少林武宗.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xa97ea18e` | `Image_6` | `\UImage\流派标记\24x24\06_唐门普通.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x27176efc` | `Image_8` | `\UImage\流派标记\24x24\08_峨嵋佛家.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x60e81da6` | `Image_9` | `\UImage\流派标记\24x24\09_峨嵋俗家.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xcd502270` | `Image_11` | `\UImage\流派标记\24x24\11_丐帮净衣.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xb053edbe` | `Image_12` | `\UImage\流派标记\24x24\12_丐帮污衣.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xf3c0e640` | `Image_14` | `\UImage\流派标记\24x24\14_武当道家.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x9378a0ed` | `Image_15` | `\UImage\流派标记\24x24\15_武当俗家.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x094df9c5` | `Image_17` | `\UImage\流派标记\24x24\17_杨门枪骑.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x40f2b226` | `Image_18` | `\UImage\流派标记\24x24\18_杨门弓骑.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x0c07e9d5` | `Image_20` | `\UImage\流派标记\24x24\20_五毒邪侠.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x6f7eeb70` | `Image_21` | `\UImage\流派标记\24x24\21_五毒蛊师.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xcba4eeba` | `Image_23` | `\UImage\流派标记\24x24\23_昆仑天师.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x83923725` | `Image_25` | `\UImage\流派标记\24x24\25_明教圣战.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xffe65b33` | `Image_26` | `\UImage\流派标记\24x24\26_明教阵兵.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x75c2e972` | `Image_27` | `\UImage\流派标记\24x24\27_明教血人.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x5f0a71e0` | `Image_29` | `\UImage\流派标记\24x24\29_翠烟舞仙.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x9f6871b5` | `Image_30` | `\UImage\流派标记\24x24\30_翠烟灵女.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x59bdaf6e` | `Image_31` | `\UImage\流派标记\24x24\31_唐门任侠.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0x5cf6c4fb` | `Image_32` | `\UImage\流派标记\24x24\32_昆仑剑尊.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImgList]` |
| `0xd2d778bf` | `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面\主界面按钮-闲聊频道选择.spr` | MISS | MISS | `0x181bce67[Nh祅 t竛]` |
| `0x916fd380` | `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面按钮-城市频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Th祅h]` |
| `0x9a74da17` | `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面按钮-守方频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Phe th馹]` |
| `0x53b41c72` | `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面按钮-攻方频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Phe c玭g]` |
| `0x79bad174` | `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面按钮-联盟频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[Li猲 minh bang h閕]` |
| `0x8721bf34` | `MenuImage`, `DeactivateMenuImage` | `\UImage\第三版\JOJO1\主界面聊天表情框\按钮\主界面按钮-闲聊频道选择.spr` | shiina.pak | uimage.pak | `0x181bce67[M芻 nh]`, `0x181bce67[Nh祅 t竛]` |
| `0xbc86e5f4` | `TextImage` | `\UImage\第三版\JOJO1\主界面聊天输入框\聊天频道图示－队伍频道.spr` | shiina.pak | uimage.pak | `0x181bce67[T�]` |
| `0xb2a2a62c` | `PlayerImgPrefix` | `\UImage\第三版\JOJO1\登陆界面\登陆-新建角色.spr` | uimage.pak | uimage.pak | `0xa88348cf[NewPlayer]` |
| `0xdae8bdef` | `TextImage` | `\UImage\第三版\j结婚\h婚聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Khu v鵦 k誸 h玭]` |
| `0x5967c7a9` | `MenuImage` | `\UImage\第三版\j结婚\婚庆频道图标.spr` | shiina.pak | uimage.pak | `0x181bce67[Khu v鵦 k誸 h玭]` |
| `0x3559f4b5` | `ImageTop` | `\UImage\第三版\l老版本\小框_上中.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0x17299ad9` | `ImageBottom` | `\UImage\第三版\l老版本\小框_下中.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0x5d4ab52a` | `ImageRightTop` | `\UImage\第三版\l老版本\小框_右上.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0x6c790514` | `ImageRightBottom` | `\UImage\第三版\l老版本\小框_右下.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0x82a2d89d` | `ImageRight` | `\UImage\第三版\l老版本\小框_右中.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0xb36315fb` | `ImageLeftTop` | `\UImage\第三版\l老版本\小框_左上.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0xc211e5e5` | `ImageLeftBottom` | `\UImage\第三版\l老版本\小框_左下.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0xf05ab96e` | `ImageLeft` | `\UImage\第三版\l老版本\小框_左中.spr` | shiina.pak | uimage.pak | `0xfb1b47c4[PicFrame]`, `0xa88348cf[PicFrame]` |
| `0x6a161379` | `#Image` | `\UImage\第三版\t通用\a按钮\2字按钮_a.spr` | shiina.pak | uimage.pak | `0xc75537f6[btnCharmDetail]`, `0xc75537f6[____btnFightTeam]` |
| `0x3d25426e` | `ShadowFileName` | `\UImage\第三版\z主界面\a按钮\36x36光晃.spr` | uimage.pak | uimage.pak | `0x4b7593bb[ItemBox]`, `0x0fd2045a[ItemBox]`, `0xf6ac8088[MainBox_0]`, `0xf6ac8088[BarBox_0]` |
| `0x11fd953b` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\b帮聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[Bang]` |
| `0xb639b50a` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\b帮聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[Bang]` |
| `0xb426a488` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\d队聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[T�]` |
| `0xcf05ee8d` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\d队聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[T�]` |
| `0xdcdc778c` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\GM_a.spr` | shiina.pak | uimage.pak | `0x181bce67[H� th鑞g]` |
| `0xcccc5450` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\GM_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[H� th鑞g]` |
| `0x0d72d771` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\g公聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[Th� gi韎]` |
| `0x42f103cf` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\g公聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[Th� gi韎]` |
| `0xb5c34998` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\j近聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[G莕]` |
| `0xaf3eeb7d` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\j近聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[G莕]` |
| `0x9cf3b1ae` | `Stranger_MenuImage` | `\UImage\第三版\z主界面\a按钮\m密聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[MSNRoom]` |
| `0xfb19228c` | `Stranger_TextImage` | `\UImage\第三版\z主界面\a按钮\m密聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[MSNRoom]` |
| `0x804333d2` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\p派聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[M玭]` |
| `0xb8b24f98` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\p派聊_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[M玭]` |
| `0xac7e2cab` | `CheckOffImage` | `\UImage\第三版\z主界面\a按钮\p频道关_a.spr` | shiina.pak | uimage.pak | `0x181bce67[Main]` |
| `0x9a72589a` | `CheckOnImage` | `\UImage\第三版\z主界面\a按钮\p频道开_a.spr` | shiina.pak | uimage.pak | `0x181bce67[Main]` |
| `0x8097b374` | `MenuImage` | `\UImage\第三版\z主界面\a按钮\s势力_a.spr` | shiina.pak | uimage.pak | `0x181bce67[Th� L鵦 Чi L�]`, `0x181bce67[Th� L鵦 Th� Ph錸]`, `0x181bce67[Th� L鵦 T﹜ H�]` |
| `0x686345c4` | `TextImage` | `\UImage\第三版\z主界面\a按钮\s势力_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Th� L鵦 Чi L�]`, `0x181bce67[Th� L鵦 Th� Ph錸]`, `0x181bce67[Th� L鵦 T﹜ H�]` |
| `0xb5a5f226` | `DeactivateMenuImage` | `\UImage\第三版\z主界面\a按钮\s势力_禁.spr` | shiina.pak | uimage.pak | `0x181bce67[Th� L鵦 Чi L�]`, `0x181bce67[Th� L鵦 Th� Ph錸]`, `0x181bce67[Th� L鵦 T﹜ H�]` |
| `0x657196c0` | `Friend_MenuImage` | `\UImage\第三版\z主界面\a按钮\y友聊_a.spr` | shiina.pak | uimage.pak | `0x181bce67[MSNRoom]` |
| `0xc1273164` | `TextImage` | `\UImage\第三版\z主界面\t图素\l聊天图示\b帮.spr` | shiina.pak | uimage.pak | `0x181bce67[Bang]` |
| `0x7aa8b025` | `Name` | `\UImage\第三版\z主界面\t图素\z组队底图.spr` | uimage.pak | uimage.pak | `0x0fd376e4[ImageBack]` |
| `0x2508c6e5` | `TextImage` | `\UImage\第三版\z战场\宋聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang_T鑞g]`, `0x181bce67[Chi課 trng Th秓 c鑓_T鑞g]`, `0x181bce67[Chi課 trng ph竜 i: T鑞g]`, `0x181bce67[Chi課 trng ch輓h_T鑞g]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan-T鑞g]`, `0x181bce67[T鑞g]`, `0x181bce67[K猲h T鑞g]` |
| `0x134863fa` | `MenuImage` | `\UImage\第三版\z战场\宋频道图标.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang_T鑞g]`, `0x181bce67[Chi課 trng Th秓 c鑓_T鑞g]`, `0x181bce67[Chi課 trng ph竜 i: T鑞g]`, `0x181bce67[Chi課 trng ch輓h_T鑞g]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan-T鑞g]`, `0x181bce67[T鑞g]`, `0x181bce67[K猲h T鑞g]` |
| `0xcd8ba7a4` | `MenuImage` | `\UImage\第三版\z战场\战场频道图标.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang]`, `0x181bce67[Chi課 trng Th秓 c鑓]`, `0x181bce67[Chi課 trng ph竜 i]`, `0x181bce67[Chi課 trng ch輓h]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan]`, `0x181bce67[Phe c玭g Tuy襫 Ch﹗]`, `0x181bce67[Phe th� Tuy襫 Ch﹗ th祅h]`, `0x181bce67[Phe c玭g Th祅h Й th祅h]`, `0x181bce67[Phe th� Th祅h Й th祅h]`, `0x181bce67[Phe c玭g Tng Dng th祅h]`, `0x181bce67[Phe th� Tng Dng th祅h]`, `0x181bce67[K猲h chi課 trng]` |
| `0xeee8c3e1` | `TextImage` | `\UImage\第三版\z战场\战聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang]`, `0x181bce67[Chi課 trng Th秓 c鑓]`, `0x181bce67[Chi課 trng ph竜 i]`, `0x181bce67[Chi課 trng ch輓h]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan]`, `0x181bce67[K猲h chi課 trng]` |
| `0xae784728` | `TextImage` | `\UImage\第三版\z战场\辽聊_文字.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang_Li猽]`, `0x181bce67[Chi課 trng Th秓 c鑓_Li猽]`, `0x181bce67[Chi課 trng ph竜 i: Li猽]`, `0x181bce67[Chi課 trng ch輓h_Li猽]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan-Li猽-]`, `0x181bce67[Li猽]`, `0x181bce67[K猲h Li猽]` |
| `0x8c693546` | `MenuImage` | `\UImage\第三版\z战场\辽频道图标.spr` | shiina.pak | uimage.pak | `0x181bce67[Chi課 trng Th玭 trang_Li猽]`, `0x181bce67[Chi課 trng Th秓 c鑓_Li猽]`, `0x181bce67[Chi課 trng ph竜 i: Li猽]`, `0x181bce67[Chi課 trng ch輓h_Li猽]`, `0x181bce67[Chi課 trng Ng鋍 M玭 quan-Li猽-]`, `0x181bce67[Tuy襫 Ch﹗ th祅h]`, `0x181bce67[Th祅h Й th祅h]`, `0x181bce67[Tng Dng th祅h]`, `0x181bce67[Li猽]`, `0x181bce67[K猲h Li猽]` |

---

### Prerequisite verification matrix and open gates (`TASK-15-24-01` through `TASK-15-24-06`)

| Task | Scope | Verified legacy layout hashes | Verified binding & asset contract | Explicit open gates |
| --- | --- | --- | --- | --- |
| `TASK-15-24-01` | Archive `LayoutLoader`, `PakSpriteSource`, atlas sync | All 51 hashes above + 23 `SCR-05` route hashes (`bag-and-skill-screen-actions.md` S3) | Mount PAKs in `EoPiVIP.ini` precedence (`shiina.pak > update.pak > update_c.pak > ui.pak`, falling back to `update_c.pak > ui.pak`); load explicitly registered hashes even when `typed == 0`; support native `KWnd*` class overrides; include `shiina.pak`, `update.pak`, `update_c.pak` in `PakSpriteSource`. | **`U-9`** (JPEG decoding for `.jpg` backgrounds/world map). |
| `TASK-15-24-02` | `SCR-01`, `SCR-02`, `SCR-10` | `0x7676fac8`, `0x46ef3b3b`, `0x2a89b2eb`, `0xfb1b47c4`, `0xa88348cf`, `0xb2b0d28a`, `0xa6e77a63` | All section names, native `KWndEdit`/`KWndButton`/`KWndList`/`KWndScrollBar` bindings, resolution overrides (`Left/Top_1024/1280/1920`, `_01..03`), and `.spr` hashes verified above. | **`U-2`** (`SCR-02` 3D character preview renderer); **`U-9`** (`0x46ef3b3b` & `0x7676fac8[Image18]` `.jpg` fallback to opaque backdrop); **`U-10`** (`KUiOptions` dual Music/Sound & graphics toggles vs Rust `MasterVolume` + `WindowMode`). |
| `TASK-15-24-03` | `SCR-03`, `SCR-04`, `SCR-05` | `0x7a35dec6`, `0x3c652479`, `0xc75537f6`, `0x4b7593bb`, `0x0fd2045a`, `0xb0809fc5`, `0xc6f24499`, `0xdb793830` (+22 routes), `0xedd10ced`, `0x49ed0636`, `0xf6ac8088`, `0x6c932e86` | `Obj_0..12`/`17..28` & `AddAttrBtns`/`DecAttrBtns`/`BtnAttribPointModifyOK`/`Cancel` (`0x3c652479`); `ItemBox`/`SortOutItem`/`BtnLock`/`BtnPassword`/`BtnExBag` (`0x4b7593bb` + `0x0fd2045a` + `0xb0809fc5`); `SkillBox_N` (`0xdb793830` + 22 routes); `MainBox_0`/`SubBar`/`BarBox_0`/`BarLock` (`0xf6ac8088`). Item icons use table col 19; skill icons use `\uimage\技能图标\` + `skill_res.txt` col 37 (`837/837` decoded). | `0x3c652479` missing `.spr` on `btnPopSys` (`0xdb5910d3`), `btnOpenAttr2` (`0x8149a2a5`), `btnCloseAttr2` (`0xbf913d5a`) and 9 `SCR-05` route lead-line arrows (`0x1037d3e0`, `0xbceb6c6e`) fall back to `SpriteKey::SOLID`/skip; `U-3` (`KUiPlayerInfoPad` live tab switch) & `U-4` (`0x006d4eb8` dynamic branch) are non-blocking for F3/F5 primary skins. |
| `TASK-15-24-04` | `SCR-06`, `SCR-07`, `SCR-08` | `0xa1b1d57c`, `0x7d4f1e51`, `0xbeade0c7`, `0x30cd8627`, `0x617a4d01` | Minimap (`0xa1b1d57c`) & TAB regional map (`0x7d4f1e51`) chrome/buttons (`btnWorldMap`, `btnLargeMap`, `btnSmallMap`, pan arrows, `MapRect`); WorldMap (`0xbeade0c7`) controls; F11 parent (`0x30cd8627`) + system-task page (`0x617a4d01`). | **`U-9`** (`0xbeade0c7[WorldMap]` `.jpg` `0x52c4534e` falls back to opaque backdrop until JPEG decoding lands); `0xbeade0c7` `BtnViewMode_*` missing `.spr` (`0x9d26451b`, `0x5fa38ded`, `0x1c0b81c7`) fall back to `SpriteKey::SOLID`. |
| `TASK-15-24-05` | `SCR-09`, `SCR-12` | `0x181bce67`, `0x0c294e41`, `0xf9a4d907`, `0x701d2957`, `0x0fd376e4`, `0xff78f807`, `0xf428b83a`, `0x1dd8769d`, `0xc568dd1f`, `0x311672b3`, `0x8ab9408f` | `0x181bce67` (`KUiMsgCentrePad`) owns delivered history & channel tabs, while `0x0c294e41` (`KUiPlayerBar`) owns `InputEdit`/`BtnPinDao`/`BtnSendMessage` (`0x701d2957` is F6 Friends). Party HUD (`0x0fd376e4`) & Party Manage (`0xff78f807`) + Guild frame (`0xf428b83a`) & 4 child tabs (`0x1dd8769d`, `0xc568dd1f`, `0x311672b3`, `0x8ab9408f`) verified. | `U-5` right-hand chat (`0xd0d93fcd`) and `U-7` old guild manager (`0xa77e2617`) are absent from all 15 PAKs and bypassed by active startup routes. |
| `TASK-15-24-06` | `SCR-11`, `SCR-13` | `0x69104ac6`, `0x6b461df4`, `0x7bc72b99`, `0xd05ea8b1`, `0xd869935d`, `0x8bffef9a`, `0x39e0499c`, `0x1aba112e`, `0xab7af56a`, `0x248f22a9`, `0x6811a646`, `0xcbdbe826`, `0xa64f06af`, `0xd0f94be0`, `0xf1f23506`, `0x6c932e86`, `0x951c85d8` | All primary grids (`SelfItemsBox`/`OtherItemsBox`, `StallItemBox`, `ItemBox`) and all sub-modals (trade invite, stall mark-price, storage silver/password, shop buy/sell/repair) verified with exact `KWndEdit`/`KWndLabeledButton`/`KWndObjectMatrix` overrides. | None blocking (`U-5`..`U-8` resolved; all sub-modal hashes and C++ `KWndEdit` overrides verified). |

#### New open gates (`U-9`–`U-10`)

- **`U-9` (JPEG backdrop & world-map texture decoding):** Workspace crates (`jx2-render`, `jx2-ui`) decode `.spr` only and have no JPEG decoder dependency. Eighteen distinct `Image=` entries across `0x46ef3b3b` (LoginBg), `0x7676fac8[Image18]`, and `0xbeade0c7[WorldMap]` point to `.jpg` files (`16/18` present in mounted PAKs). Until a JPEG decoder is added (separate scope), `TASK-15-24-01`, `02`, and `04` must skip/ignore `.jpg` keys in `PakSpriteSource` and keep opaque `SpriteKey::SOLID` backdrops for those 3 layouts.
- **`U-10` (`KUiOptions` `0xa6e77a63` control subset vs Rust `OptionsScreen`):** Legacy `系统菜单.ini` exposes separate `ScrollMusic`/`BtnMusicUp`/`Down` and `ScrollSound`/`BtnSoundUp`/`Down` controls plus gameplay/graphics checkboxes (`BtnHideNearPlayer`, `BtnAllowExchange`, `BtnLightSwitch`, `BtnShowOutfits`, `BtnShowEnhance`, `BtnResolution`), whereas Rust `OptionsScreen` (`crates/jx2-screens/src/options.rs`) currently models `MasterVolume` (`Bus::Master`) and `WindowMode` (`Windowed` / `Borderless`). `TASK-15-24-02` binds the matching `BtnWindowMode`, `BtnFullScreenMode`, `BtnOk`, `BtnCancel`, `BtnClose`, and routes Music/Sound/Master volume or disables unbacked toggles until `OptionsScreen` adds per-bus volume & graphics fields.

### Reproduction (2026-12-02 addendum)

```powershell
# Resolution override & AutoAglin / %s_%02d disassembly in z_unpacked.exe
objdump -d -M intel --start-address=0x0063a8b0 --stop-address=0x0063ab35 "$env:TEMP\z_unpacked.exe"
objdump -d -M intel --start-address=0x00691044 --stop-address=0x006910d0 "$env:TEMP\z_unpacked.exe"
```

1. Open all 14 archives present in `D:\Games\Volam\Client-2021-Offline-Original\EoPiVIP.ini` (`shiina.pak`..`music.pak`), decode each of the 51 layout hashes and 23 `SCR-05` route hashes (via raw copy or NRV2B), parse GBK INI sections, and verify every `._WndType` against `crates/jx2-ui/src/widgets/registry.rs` (`0` unknown).
2. Hash every raw GBK `Image=` and non-`Image=` `.spr`/`.jpg` path with `jx2_vfs::hash_bytes` and check membership against both the 14 `EoPiVIP` PAKs and `PakSpriteSource::PAK_NAMES` (`5` PAKs).
3. Extract `KUi*` member classes and `LoadScheme` widget lookups from `z_unpacked.exe` (`SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) using MSVC COL/RTTI vtables (`vtable - 4 -> COL -> +12 TypeDescriptor -> +8 name`) and `push <rdata_str>` xrefs.


---

## Addendum 2026-12-03 — Economy Legacy INI Implicit-Parent, Untyped Widget, and Frame=255 Evidence

Observed directly from `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui}.pak` and `uimage.pak` (confidence: **observed**):

1. **`0xd869935d` (`储物箱.ini`, `ui.pak`):** `[ImgMain]` (`1,55,232×391`) is the visible panel root; `[Main]` has only `Top=0` (no `Width`/`Height`). Only `[TxtPageIndex]` declares `._Parent=ImgMain`; all other sections (`ImgBack`, `ImgDitu0..5`, `_New_2_`, `TxtTitle`, `ItemBox`, `BtnClose`, `BtnPrevPage`, `BtnNextPage`, `BtnPutMoney`, `BtnGetMoney`, `BtnLock`, `BtnPassword`, `TxtGold`, `TxtSilver`, `TxtCopper`, `TxtMoneyLabel`, `LockPage`, `BtnHelp`, `ImgGold`, `ImgSliver`, `ImgCopper`, `BtnSeparate`, `BtnSortOut`) omit `._Parent`, so DawnUI's parser (`jx2_ui::layout::ini::resolve_parents`) attaches them to `[Main]` (`implicit_parent = true`). Hiding `[Main]` before moving `[Main]`-parented children to `ImgMain` hides the entire subtree. Additionally, `TxtTitle`, `TxtGold`, `TxtSilver`, and `TxtCopper` omit `._WndType=WndText`.
2. **`0x69104ac6` (`玩家间交易.ini`, `update_c.pak`):**
   - `[Main]` (`Width=281, Height=411`) references `z中面版底图.spr` (`0xdd819758`, decompressed SPR header `292×388`, 1 frame), while `[ImgBack]` (`0,0,0×0`) references `j交易面版_底图.spr` (`0xa9c93b30`, decompressed SPR header `284×409`, 1 frame — the complete standalone trade frame). Drawing `[Main]`'s sprite causes a `292×388` border to protrude 11 px past `ImgBack`.
   - `TxtTitle`, `SelfName`, `OtherName`, `OtherLevel`, `OtherMoneyGold`, `OtherMoneySilver`, `OtherMoneyCoin`, and `InfoText` omit `._WndType=WndText`. `TxtOtherCarryLabel`/`TxtOtherCarry`/`TxtSelfCarryLabel`/`TxtSelfCarry` carry placeholder text (`"hghhhhhhhhh"` / `"0"` at `Left=290`).
3. **Untyped text & disabled buttons on Stall and Shop (`ui.pak`):**
   - `0x6b461df4`: `TxtHeader` omits `._WndType=WndText`; `BtnViewMessage` (`Frame=255`, `Up=0`, `$Label=Lời nhắn`) and `BtnHelp` omit `._WndType`.
   - `0x7bc72b99`: `TxtHeader` and `txtSellAdv` omit `._WndType=WndText`; `BtnLeftMessage` (`Frame=198`, `Up=0`, `$Label=Tin`) and `BtnHelp` omit `._WndType`.
   - `0x8bffef9a`: `WndTitle` omits `._WndType=WndText`; `JudgeBtn` omits `._WndType`.
4. **Modal buttons with `Frame=255`/`202` and no `Up=` key (`shiina.pak`/`ui.pak`), plus placeholder labels:**
   - `0x6c932e86` (`FirstBtn`/`SecondBtn`: `Frame=202`, no `Up=`, no `$Label`), `0x39e0499c`/`0x1aba112e` (`OkBtn`/`CancelBtn`: `Frame=255`, no `Up=`), `0xab7af56a`/`0x248f22a9`/`0x6811a646` (`Confirm`/`Cancel`/`ForceUnlock`/`CancelForceUnlock`: `Frame=255`, no `Up=`), `0xf1f23506` (`BtnOK`/`BtnCancel`: `Frame=255`, no `Up=`). In DawnUI (`frame_for_state` + `PakSpriteSource::frame`), missing `Up` falls back to `Frame`, clamping `255`/`202` to the last (hover/pressed) sprite frame.
   - `0xa64f06af` has `[TxtCountLabel]` (`$Text=Chän:`), `[TxtTotalWeight]` (`$Text=NÆng`), and `[ImgWeight]`; `0xcbdbe826` has `[TxtTotalWeight]` (`$Text=NÆng`) and `[ImgWeight]`; `0xd0f94be0` has `[TxtTotalWeight]` (`$Text=9999`) and `[ImgWeight]`.


---

## Addendum 2026-12-03 — Map, Quest, Chat, Party, and Guild Legacy INI Review Evidence

Observed directly from `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,ui,uimage}.pak` and `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) (confidence: **observed**):

1. **F11 Quest Log untyped sections (`0x30cd8627`, `0x617a4d01`, `ui.pak`):**
   - `0x30cd8627[TxtTitle]` (`Left=236, Top=8, Width=95, Height=16, HAlign=1, Font=14, $Text= Trang nhiÖm vô, Color=166,255,202, Disable=1`) omits `._WndType`; `KUiTaskNote` (`0x006f7690`/`0x006f77b0`) binds it as `KWndTextLenT<32>`.
   - `0x30cd8627[ImgMain]` sets `Moveable=1`. `0x617a4d01[ListIndex]` and `[ListIndex_List]` omit `._WndType` (defaulting to non-interactive `WndWindow`); `KUiTaskNotePageBase` (`0x006f7130`) binds `ListIndex` as `KWndScrollTreeList`.
2. **Minimap & Regional Map `[btnFlag]` vs `[BtnFlag]` collision (`0xa1b1d57c`, `0x7d4f1e51`, `shiina.pak`/`ui.pak`):**
   - Both INIs define `[btnFlag]` (`._WndType=WndButton`, right-rail toolbar at `Left=132`/`255, Top=77`) and a second untyped `[BtnFlag]` (`Left=73, Top=129, 14×14, Image=\Spr\Ui3\小地图\小地图－旗帜按钮.spr` `0xc9371d0d`, `FlagImage=\Spr\Ui3\小地图\地图小旗帜.spr`).
   - Disassembly of `KUiMiniMap::LoadScheme` (`0x006804f0..0x00680835`) confirms `[btnFlag]` (`0x0068061a`, `0x88f4d4`) is a `KWndButton` while `[BtnFlag]` (`0x006807a6..0x006807c3`, `0x88f438` + `"FlagImage"` `0x88f440`) is read only as a config section for the waypoint flag sprite path and is never added as a child widget.
3. **Party Management idle action buttons & untyped headers (`0xff78f807`, `ui.pak`):**
   - `BtnBuildTeam`, `BtnInvite`, `BtnApplyJoin`, `BtnKick`, `BtnAppoint`, `BtnRefresh`, `BtnDismiss`, and `BtnLeave` declare `Image=\UImage\第三版\t通用\a按钮\3字按钮_a.spr` (`0x29b0d928`, 3 frames: `0=idle`, `1=down/disabled`, `2=hover`), `Over=1`, `Down=1`, `OverFrame=2`, `Frame=255`, and omit `Up=`.
   - `TxtTeamMemberListLabel` (`$Text="Danh sách"`), `TxtNearbyPlayerListLabel` (`$Text="Danh sách"`), and `TxtLootType` (`$Text="Cách thức nhặt đồ"`) omit `._WndType=WndText`.
4. **Guild untyped headers, template placeholders, and tab button flags (`0xf428b83a`, `0x1dd8769d`, `0xc568dd1f`, `ui.pak`):**
   - `0xf428b83a[MainTitle]` (`$Text="Bang hội"`) and `0xc568dd1f[txtTongLevelTitle]` (`$Text="Đẳng cấp:"`) omit `._WndType=WndText`.
   - `0x1dd8769d[TxtTongMemberObj_1]` (`$Text="Chờ xử lý 1"`), `0x1dd8769d[TxtTongMemberObj_2]` (`$Text="Chờ xử lý 2"`), `0xc568dd1f[TextGXD]` (dangling `._Parent=AttributePad`, `$PrefixText="Độ cống hiến cá nhân:"`, `$Text="0"`), and `0xc568dd1f[BtnUpdateTitleName]` (`Left=0, Top=0, 15×15`) are static template placeholders.
   - `0xf428b83a[BtnTongMainPad_0..3]` omit `CheckBox=1` (`Up=0`, `Down=1`), so `set_button_checked` updates `CheckedColor` without switching sprite frame to `Down=1`.
5. **Chat bottom toolbar chrome (`0x0c294e41`, `shiina.pak`/`ui.pak`):**
   - `BtnPinDao` (`Left=2, Top=5, 18×18`) declares an empty `Image=` (runtime binds channel label/icon dynamically).
   - `BtnBattleGround` (`Left=688, Width=23`) overlaps `BtnMotionState_Run` (`Left=680, Width=23`) by 15 px when both are visible.
6. **Out-of-scope `jx2-text` observation (`0x1dd8769d[BtnTongKick]`, `ui.pak`):**
   - Raw bytes for `$Label` are `a7 75 e6 69` (TCVN3 `"Đuổi"`). Both `0xA7 0x75` and `0xE6 0x69` are valid GBK byte pairs, so `jx2_text::decode_mixed` (`crates/jx2-text/src/encoding/mixed.rs`) currently misclassifies the 4-byte label as GBK.
