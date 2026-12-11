# Evidence Library

Project-wide, shared across all features. This folder is the **single home for findings**:
binary evidence, reverse-engineering results, and measured facts that tasks rely on.

## Rules

1. **One file per subject** — a function, a packet family, a table, a subsystem.
   Name it after the subject, in kebab-case: `getrelation-branch-matrix.md`,
   `custom-camp-lookup-005b5220.md`, `s2c-dispatch-table.md`.
2. **Write once.** An evidence file is created by a feature review or a planning/RE
   session, then frozen. Never rewrite its findings.
3. **Corrections are dated addenda.** If later work disproves or refines a finding,
   append a `## Addendum (YYYY-MM-DD)` at the bottom stating what changed and why.
   The original text stays, so provenance is preserved (RE Rule 9).
4. **Tasks link, never copy.** A task document references an evidence file (and the
   specific rows/sections it uses) instead of pasting VA tables, asm dumps, or
   matrices into the task. Quote only the minimal slice a step cannot be executed
   without.
5. **Status never lives here.** Task status lives in the feature `INDEX.md`;
   execution steps live in the task document; history lives in git commits.

## Required Header

Every evidence file starts with this header, filled in:

```markdown
# Evidence: <Subject>

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862…`
- **Date:** YYYY-MM-DD
- **Confidence:** observed / derived / inferred (state which parts are which)
- **Reproduce:** `objdump -d -M intel --start-address=0x… --stop-address=0x… <path>`
- **Used by:** TASK-XX-YY, TASK-XX-ZZ (add links as tasks start citing it)
```

For a non-binary subject (protocol capture, resource file, server behavior),
replace the Binary line with the artifact path, size, and hash.

## Body Guidance

- State the finding as a table or short numbered claims, each with its VA range,
  file offset, or source location.
- Mark unknowns explicitly as `U-n` with the task that owns resolving them.
  An unknown is a recorded gap, never a guess.
- Keep one file about one subject. If a review produces findings on three
  subjects, that is three files (or addenda to existing ones), not one report.

## Index

| Evidence file | Subject | Used by |
| :--- | :--- | :--- |
| [render-and-frame-performance-audit.md](render-and-frame-performance-audit.md) | 11-item render/CPU/VFS/UI frame performance audit (`EntityRenderPipeline` GPU churn, player visual cache/TGA probes, `evaluate_pose` & culling, 64 MiB `UiSpriteAtlas`, single-submit encoder, terrain 7×7 culling, overhead batching, UI allocs, VFX clone, `Mailbox`, audio/log I/O) | TASK-22-68A..TASK-22-71B |
| [skill-missile-spawn-collision-and-3e-parity.md](skill-missile-spawn-collision-and-3e-parity.md) | `Lục Hợp Quyền Pháp` (`110`, Missile `67`, `306_c`), `MissleReferenceFrame` (`0x005998a2`), rotated `CollidRangeW×H` (`0x005e8cf0`), `MisslesForm 0..=4`, Lua overrides/chains, `S2C 0x7e`/`0x76`, Type-6 `(sx,sy,sx)` (`0x10036724`), negative scale, `dir` yaw, Track 5, `tex_fps=0`, `+0x01`, `flags==3`, 54-tick cap | TASK-22-67A, TASK-22-67B, TASK-22-67C, TASK-22-67D |
| [mesh-nonfinite-vertex-sanitization.md](mesh-nonfinite-vertex-sanitization.md) | `Đãng Đao Khách` / `Đao Khách` `022.mesh` NaN UVs (`0x4d48..0x4df0`), `f2_hd_mod027/028.mesh` unreferenced NaN pos, `represent3.dll 0x1000e010`/`0x1000eb08`, `z_unpacked.exe 0x005f0353`, `FailedVisualEntry` action-keyed spam | TASK-22-66A, TASK-22-66B |
| [combat-skill-and-npc-action-sfx.md](combat-skill-and-npc-action-sfx.md) | `KMissleRes::PlaySound` (`0x0045d780`), `KSkillRes::PlaySound` (`0x00466fc0`, cols 25–30), `\sound\技能音效\` & `,`/`+`/`-` rules, and `\settings\music\人物动作声音表.txt` (`0x5542078b`, `0x005b5980`) | TASK-22-65A, TASK-22-65B, TASK-22-65C |
| [minimap-input-and-fullmap-automove.md](minimap-input-and-fullmap-automove.md) | Non-modal `KUiMiniMap` (`0x006822e0`, `0x0067fc00`), `U-12-1` `Extracted_Map_%d.map` column-major `i16` RLE (`0x005f7610`), and Rust `7×7`/input-gate defects | TASK-22-64A, TASK-22-64B, TASK-22-64C |
| [khinh-cong-leap-trajectory.md](khinh-cong-leap-trajectory.md) | Skill `20` (`Khinh công`, `Type=7`), `DoAttack` -> `DoSpecial1` (`0x004a33dd`), `InitLeapTrajectory` (`0x004aa380`), `OnSpecial1..3` (`0x004a61d0..0x004a6524`), `JumpMoveStep` (`0x004a5a00`), and `KNpc::Paint` `14..=16` | TASK-22-62A, TASK-22-62B |
| [map-transition-local-player-lifecycle.md](map-transition-local-player-lifecycle.md) | `S2C 0x22` (`0x004e2830`) non-local `RemoveAll` (`0x00494430`) & `[npc+0x58]=-1` vs `S2C 0x32/0x20` full wipe, `S2C 0x23` overwrite/preserve matrix, QuickBar `[+0x5be0]`/`[+0x66a0]` preservation, and `209 -> 310` live log | TASK-22-60A, TASK-22-60B, TASK-22-61 |
| [f5-book-appendices-and-subbook.md](f5-book-appendices-and-subbook.md) | `S2C 0x31` book socketed yếu quyết (`+0x27..+0x2f`), `AddendaAttribute.txt`/`jue.txt`/`book_level_up.txt`/`book.txt`, `0x0060fef0` formatter, and `KUiBook`/`KUiSubBook` (`0xe6150d9f`) | TASK-22-59A, TASK-22-59B |
| [right-click-cast-target-clamp-and-fsm-gates.md](right-click-cast-target-clamp-and-fsm-gates.md) | `Bá Vương Quyền` (`ID=107`, `UseRange=96`, `TargetType=2`), `KSkill::CanCast` (`0x0059819c..0x00598931` / svr `0x006a1d14..0x006a2556`) target normalization & ground clamp, `CanExecuteCommand`/`DoAttack` FSM & cooldown (`0x0049fcc0`, `0x004a3b73`), chase `max(40, range*2/3)` (`0x00510820`), `ChatRoom_List` penetrability | TASK-22-57A, TASK-22-57B, TASK-22-57C, TASK-22-57D |
| [skill-cooldown-clock-sweep.md](skill-cooldown-clock-sweep.md) | `KSkillResManager::DrawSkillIcon` (`0x004667a0`), `KRUShadowClock` (`represent3.dll 0x10024040`) clockwise 12-o'clock sweep, `GetSkillCooldownProgress` (`0x0051a360`), `DoCast` `action_offset = 0` (`0x004a3e96`), `S2C 0x34` tag `0x63` | TASK-22-55A, TASK-22-55B, TASK-22-55C |
| [skill-animation-and-3e-sfx-rendering.md](skill-animation-and-3e-sfx-rendering.md) | `KSkillRes` (`0x00462d40`) `Ani*`/`SFX*`/`Blade*`, `KMissle` terminal `Collision`/`Vanish` SFX (`0x005e9f00..0x005ea415`), `S2C 0x27 0x0b` `PersistSFX`, `U-SFX-1` `SFXPos 0..=6` (`S_HL`/`S_HR`), `.3e` emitter types `1..=6` (`represent3.dll 0x10012570`, `0x100202a0`), PAK census | TASK-22-54A, TASK-22-54B, TASK-22-54C, TASK-22-58A, TASK-22-58B, TASK-22-58C, TASK-22-63A, TASK-22-63B, TASK-22-67C |
| [stationary-camera-shake-reconciliation.md](stationary-camera-shake-reconciliation.md) | Stationary 3 Hz camera shake from `S2C 0x25` `SmoothDrift` without mutating `spatial` (`0x004e4dfe` `je 0x4e4e9d` legacy parity, video displacement fit, post-snap invariant) | TASK-22-53 |
| [npc-animation-loop-and-playback.md](npc-animation-loop-and-playback.md) | `KNpc::Paint` (`0x004a0e00`) `bLoop` & `start_progress` partition (`0..=4` loop, `5..=14` once, `Corpse` `1.0f`), `KNpcRes::SetAction` (`0x005f2540`), `represent3.dll` `KAniClip::Update` clamp | TASK-22-52A, TASK-22-52B |
| [f5-skill-tree-tooltip-and-level-picker.md](f5-skill-tree-tooltip-and-level-picker.md) | `KUiFightSkill` `UseLevelLabelBtn`, `S2C 0x32/0x07` `ms_bLearnSkill` (`0x00bc5cb0`), `GetSkillDesc` (`0x004638d0`/`0x004642f0`), `0xbf2403f6` level picker, QuickBar `SpecialNum_0`, F5 tabs + LifeSkill/Book opcodes | TASK-22-46A, TASK-22-46B, TASK-22-46C, TASK-22-47, TASK-22-48, TASK-22-48B, TASK-22-56A, TASK-22-56B |
| [mount-sync-skillbar-and-cast-gates.md](mount-sync-skillbar-and-cast-gates.md) | `M` horse mount (`S2C 0x34` tag `0x1e` / `KUiGatherProgress` `0x004ab530`), `KUiSkillBar` & `KUiSkillTree` (`0x49ed0636`), `HorseLimit`/`WeaponLimit`/`CastInCity`/`CheckCost` pre-cast gates | TASK-22-43, TASK-22-43B, TASK-22-44A, TASK-22-44B, TASK-22-45A, TASK-22-45B |
| [3d-skinning-material-and-player-equip-sync.md](3d-skinning-material-and-player-equip-sync.md) | `represent3.dll` bone local-bind (`0x1000e64f`), socket scale stripping (`0x1001ce15`), `.mtl` flags/stage loading, `S2C 0x34` tags `0x00..0x0b` and `S2C 0x24` appearance slots, `KNpcRes::SetWeapon` `hand_mode`, and player-visual Rust gaps | TASK-22-32A, TASK-22-32B, TASK-22-33A, TASK-22-33B |
| [live-protocol-and-movement-audit.md](live-protocol-and-movement-audit.md) | Transport verification (79 C2S/246 S2C pcap frames), `run_mode` two-sources-of-truth movement desync, `C2S 0x24`/`0x2b`/`0x71 sub=2,6` orphaned actions, QuickBar no-op, `S2C 0x60`/`0x28 type 8`, unknown live S2C opcodes | TASK-22-31B, TASK-22-34A, TASK-22-34B, TASK-22-34C, TASK-22-35A |
| [f5-route-sync-and-chat-sysmsg.md](f5-route-sync-and-chat-sysmsg.md) | `KNpc+0xaa` route vs `S2C 0x25` attr `0x9b` camp overwrite (F5 empty), F5 tab label overflow, and dropped system notifications `S2C 0x5d`/`0x66`/`0x51`/`0x98`/`0x64`/`0x3d` `0xffffffff` | TASK-22-36A, TASK-22-36B, TASK-22-37A, TASK-22-37B |
| [item-right-click-and-msgsel-dialog.md](item-right-click-and-msgsel-dialog.md) | `KItemList::UseItem` (`0x004ff550`) admission via script column 23, scripted item census, and `KUiMsgSel` (`0xd7a95ff2`) legacy layout/scroll/hover vs Rust overlap, `\n` row slicing | TASK-22-38, TASK-22-39 |
| [hud-autoalign-and-client-logging.md](hud-autoalign-and-client-logging.md) | `KWndWindow::AutoAlignAxis` (`0x00639f90`) / `Init` (`0x0063a840`) semantics, persistent HUD resize audit, `U-22-40-2` 491-INI census, and `jx2-client` logging/tracing gaps | TASK-22-31A, TASK-22-31B, TASK-22-40A, TASK-22-40B, TASK-22-41 |
| [gameserver-s2c-demux-and-handshake.md](gameserver-s2c-demux-and-handshake.md) | `KNetConnectAgent::Breathe` (`0x00622df3`) / `KCoreShell::ProcessNetMsg` (`0x0040eae0`) S2C multi-packet burst demuxing, 141-entry `G_N_S2C_PROTOCOL_SIZE` (`0x008f760c`), `S2C 0x23` header bytes, `S2C 0x21`/`C2S 0x22` `SyncEnd`, and 3s `C2S 0x20` keepalive | TASK-22-01 through TASK-22-04 |
| [login-server-select-and-connect-info.md](login-server-select-and-connect-info.md) | `KUiSelServer` (`0x2a89b2eb`) -> `KUiLogin` (`0x7676fac8`) -> `KUiConnectInfo` (`0x83a1ad7d`) startup/cancel state machine, `[RuningImgBg]` root `AutoAglin`, `\ui\Setting.ini` `[InfoString]`, `connectings.ini`, `Remember` persistence, and keyboard navigation | TASK-22-06 through TASK-22-09, TASK-22-06-01, TASK-22-07-01, TASK-22-09-01, TASK-22-41 |
| [role-select-wire-and-3d-preview.md](role-select-wire-and-3d-preview.md) | `BishopRoleEntry` 88-byte wire map (`0x00629970`), `g_RouteNames` (`0x0096a2a8`), `< 3` role creation & `C2S 0x21` `body_type`, `C2S 0x22` delete role, `$PrefixText` (`KWndText` vs `KWndPrefixText`), `\ui\common\role_resource.ini` & `represent3.dll` ortho 3D preview, `.mtl`/skinning defects, and `Level0..2` overflow | TASK-22-10 through TASK-22-13, TASK-22-22, TASK-22-10-01, TASK-22-24A, TASK-22-24B, TASK-22-26, TASK-22-42A, TASK-22-42B |
| [minimap-radar-and-world-hud-assembly.md](minimap-radar-and-world-hud-assembly.md) | `S2cSyncWorld` `(0, 0)` focus race, minimap `*24.jpg` loader (`0x005dc040`, `1/16 x 1/32` scale, labels), persistent world HUD assembly (`0x96211aae`, `0xbf32c1af`, `0xcef6b2cb`, `0xf9a4d907`, `0x3c92c2b5`), and `TerrainTextureAtlas` `AtlasFull` recovery | TASK-22-05, TASK-22-14 through TASK-22-18 |
| [f3-attribute-pad-and-hud-zorder.md](f3-attribute-pad-and-hud-zorder.md) | `DawnUiShell` `ScreenLayer` Z-order (`Chat+PlayerBar` over F3), F3 `[TextAttrs]` (`_txt1.._txt25`) `S2C 0x34` tags, `gblvar_cfg.ini`, `uplevel.txt`, 5-elements, `_txt1` clip, `WndSubTitle` overlap, secondary tabs `BtnInfoPad_1..4`, and Tab 1 `U-F3T-1` / `U-3` reborn opcodes | TASK-22-19 through TASK-22-22, TASK-22-26, TASK-22-30A through TASK-22-30C, TASK-22-49A, TASK-22-49B, TASK-22-50A, TASK-22-50B |
| [f3-pet-master-marriage-protocols.md](f3-pet-master-marriage-protocols.md) | F3 Tabs 2–4 protocols: `KPlayerTask` Pet (`2861..2912`/`C2S 0x26`,`0x63`), Master/Prentice (`S2C 0x7f`/`C2S 0x57` `u32` framing), Marriage (`S2C 0x3e` `"Phối ngẫu"` + `KPlayerTask` `2015..2017`,`2023`) | TASK-22-51A, TASK-22-51B, TASK-22-51C |
| [npc-template-hash-lookup.md](npc-template-hash-lookup.md) | `S2C 0x24` `npc_setting_idx` 32-bit `g_FileName2Id` (`0x00405e40`, signed `i8` + `^ 0x12345678`) Column-1 hash lookup in `KNpcTemplate::Init` (`0x005b2e70`) vs `shiina.pak:\settings\npcs.txt` | TASK-22-27 |
| [npc-actions-weapons-mounts-audit.md](npc-actions-weapons-mounts-audit.md) | Full 3,855-NPC corpus audit: `基本动作表.txt` headers (`基础动作`/`马下动作名`/`马上动作名`), 790-`.ani` clip fallback (`UnknownClip` deletion bug), `world_renderer.rs` multi-subset upload gap, NPC weapons (`插槽1/2`) & mounts (`坐骑`) | TASK-22-24A, TASK-22-24B, TASK-22-28A, TASK-22-28B |
| [display-mode-and-resolution-settings.md](display-mode-and-resolution-settings.md) | Live `config.ini` `FullScreen=1` lockout, `AppWindow` missing `request_inner_size`/`PhysicalSize`, `Alt+Enter`/`--windowed`, `DawnUiShell::resize` clamping, and `0xa6e77a63[Resolutions]` (`BtnResolution`/`BtnPopMenu`/`BtnDefaultMode`) | TASK-22-29A, TASK-22-29B |
| [live-world-render-and-tick-seam.md](live-world-render-and-tick-seam.md) | World-before-UI render order (`0x00623040`, `represent3.dll`), 18 TPS `KCoreShell::Breathe`/`MainLoop` (`0x0041cf80`), runtime map/region/obstacle loading (`\maps\map_list.ini`, `.wor`, `Region_C.dat`, `Extracted_Map_%d.map`), Rust GPU/tick/overhead seams, headless verification, and crate/file serialization | TASK-21-03, TASK-21-06, TASK-21-11, TASK-21-12, TASK-21-15, TASK-21-16, TASK-21-17, TASK-21-18, TASK-21-12-01, TASK-21-15-01, TASK-21-16-01, TASK-21-16-02 |
| [world-viewport-input-and-audio-wiring.md](world-viewport-input-and-audio-wiring.md) | `Mouse_Action` (`0x00642c40`), `Mouse_Force1` (`0x00642f10`), left-hold (`0x006430b0`), `Mouse_Menu` (`0x00643100`), `sound.dll`, `\ui\杂烩.ini` `[JustLaunched]` TitleMusic, `\settings\music_list.ini`, `\settings\sound_list.txt` `[Ui]`/`[Game]`, quest `906`/`907` visual-not-WAV verification, and `SharedAudioEngine` | TASK-21-02, TASK-21-09, TASK-21-10, TASK-21-13, TASK-21-14, TASK-21-15, TASK-21-18, TASK-21-13-02 |
| [kobj-mana-pk-runtime-sync.md](kobj-mana-pk-runtime-sync.md) | `S2C 0x2c..=0x2f` `KObj` wire layouts & `FindNearestObj`/200-MPS pickup (`U-18-3`), local absolute vitals via `S2C 0x23` + `S2C 0x34` tags `0x10..=0x19` (`U-18-2`), out-of-range attack chase (`0x00590163`), `S2C 0x3A` sub-cmds `1`/`5` + `CanEquip` PK gate (`0x0053c4b0`), and `KObjSet::SearchObjAt` (`0x004f30c0`) selectable kind filter | TASK-21-01, TASK-21-04, TASK-21-05, TASK-21-07, TASK-21-08, TASK-21-12, TASK-21-13, TASK-21-15, TASK-21-18, TASK-21-13-01 |
| [wgpu-headless-teardown-amd-gl.md](wgpu-headless-teardown-amd-gl.md) | `GraphicsContext::new_headless` (`Backends::PRIMARY` default + `WGPU_BACKEND` override), `wgpu 30.0.1` `gles` ICD load path (`atio6axx.dll` `0xC0000409` at `0x288ffa9`), and `300/300` `terrain_tests` + `30/30` `atlas_tests` stress runs | TASK-20-01 |
| [client-startup-and-install-layout.md](client-startup-and-install-layout.md) | `z_unpacked.exe` `WinMain`/`KClientApp::Init` (`0x004015a0..0x00402020`), `GetModuleFileNameA` exe-dir root, `SO2CLIENT` event, `Dumper.dll`, install-layout contract, Unix case-sensitivity defects (`CS-1..CS-7`), and `settings/connectings.ini` | TASK-19-01, TASK-19-02, TASK-19-03, TASK-19-04, TASK-19-06 |
| [cross-platform-build-and-packaging.md](cross-platform-build-and-packaging.md) | Per-dependency platform audit (`winit` Linux feature bug, `i686` pass), host toolchain feasibility (`U-19-1`/`U-19-2`), `jx2-client` binary identity, `8.41 MiB` stripped x64 size, test portability (`host.rs:8933`), and `jx2-xtask` packaging contract | TASK-19-03, TASK-19-04, TASK-19-05, TASK-19-06, TASK-19-07 |
| [lua-vm-and-script-bindings.md](lua-vm-and-script-bindings.md) | `LuaLibDll.dll` Lua 4.0 (126 exports), `KLuaScript` `TLua_Funcs` tables (`0x008f9dc8..0x008fa438`, `0x008fbce8`), `\Ui\autoexec.lua` (`0x8fbb77de`), `Import` (`0x0057b070`) vs `Include` (`0x0057b1c0`), and Lua 4.0 compat surface | TASK-18-01, TASK-18-02, TASK-18-04, TASK-18-06 |
| [shortcut-key-centre-and-esc.md](shortcut-key-centre-and-esc.md) | `KShortcutKeyCentre` `AddCommand` (`0x0064c560`), `uKey` encoding (`0x0064c370`), `\Ui\autoexec.lua` defaults, `TranslateEx` (`0x00647020`), `UiConfig.ini` `[ScriptAuto]`, and legacy `Esc` gap analysis | TASK-18-03, TASK-18-04, TASK-18-06, TASK-18-07, TASK-18-08 |
| [client-automation-and-pickup-seam.md](client-automation-and-pickup-seam.md) | 29-binary automation census, `PickNearest` (`0x00641170` -> `C2S 0x26/0x03`), Rust HP/potion/target/pickup seams, server anti-bot risks, and FEAT-18 task reconciliation | TASK-18-05, TASK-18-08 |
| [chat-commands-itemlinks-and-news.md](chat-commands-itemlinks-and-news.md) | `0x181bce67` chat tabs/cooldowns/colors, `/Target` + `&Alias` + GM guard, `<item=g,d,p>` links, `string_resource.txt`, `KUiNewsMessage` (`S2C 0x28` `2..=4`), and Nearby chat bubbles (`0x004f91c0`) | TASK-17-01 through TASK-17-04 |
| [party-hud-and-world-social-interaction.md](party-hud-and-world-social-interaction.md) | `S2C 0x39` sub `11` (`0x4eb094[12]`) packed Blood/Mana nibbles, `KUiTeamOverview` (`0x0fd376e4`) bars/clicks, world stall-banner hit-testing (`C2S 0x44`), and player social actions | TASK-17-05, TASK-17-06, TASK-17-10 |
| [guild-roster-and-board-contract.md](guild-roster-and-board-contract.md) | `S2C 0x62` `BaseInfo` (`0x28`), `95`-B member roster (`0x05`), rule/notice (`0x06`/`0x07`), relay pull (`0x08` -> `C2S 0x48/0x06`), liveness (`0x32`), `20x260`-B event log (`0x34`), and `KUiTongMemberListPad` | TASK-17-07 through TASK-17-09 |
| [chat-screen-contract.md](chat-screen-contract.md) | Multichannel chat wire codecs (`S2C 0x3d`/`0x67`/`0x62`, `C2S 0x71`/`0x48`), `ChatStore`, and Enter/IME/Esc arbitration | TASK-15-16 through TASK-15-16-04, TASK-17-01 through TASK-17-04 |
| [party-guild-screen-contract.md](party-guild-screen-contract.md) | Party (`C2S 0x2a`, `S2C 0x39`, `KUiTeamManage`) and Guild (`C2S 0x48`, `S2C 0x62`/`0x65`, `KUiTongManageMain`) contracts | TASK-15-17 through TASK-15-17-06, TASK-17-05 through TASK-17-09 |
| [trade-stall-screen-contract.md](trade-stall-screen-contract.md) | Player-to-player trade (`KUiTrade`, 6s anti-scam cooldown, Rooms `5`/`6`) and player stalls (`KUiStallManage` Room `7`, `KUiStall` Room `9`) | TASK-15-18 through TASK-15-18-05, TASK-17-02, TASK-17-10 |
| [bag-and-skill-screen-actions.md](bag-and-skill-screen-actions.md) | F4 item movement and protection, F5 metadata, route layout, and `learnskill` (`C2S 0x26/0x07` -> `S2C 0x28` -> `C2S 0x55/0x01`) | TASK-15-22 through TASK-15-22-06, TASK-16-01, TASK-16-05 |
| [npc-dialogue-and-input-contract.md](npc-dialogue-and-input-contract.md) | NPC talk (`C2S 0x23` `cmd=4`, `<1024` MPS), `S2C 0x28`/`0x6c`/`0x7c` (`KUiCountDown` `CDC 0x7e`), `KUiMsgSel`/`KUiInformation2`/`KUiGetString`, and `C2S 0x55/0x01`, `0x65`, `0x4c`, `0x4d` | TASK-16-01 through TASK-16-01-03, TASK-16-05, TASK-16-06-02 |
| [quest-log-screen-contract.md](quest-log-screen-contract.md) | F11 quest log activation, `S2C 0x50`/`0x33`/`0x51`/`0x98`, `KPlayerTask` families, and read-only projection | TASK-15-15 through TASK-15-15-03, TASK-16-04 through TASK-16-04-03 |
| [quest-markers-and-crossmap-seam.md](quest-markers-and-crossmap-seam.md) | Quest TSV catalogs, `IsTaskFinished`, `KUiTaskCancel` (`C2S 0x26/0x33`), `C2S 0x4a`, `client_trigger.txt` (`!`/`?` SFX `906`/`907`), and `WorldPathInfo.txt` `WayOutNPC`/`WayOutScroll` | TASK-16-04 through TASK-16-04-03, TASK-16-06 through TASK-16-06-02 |
| [storage-merchant-screen-contract.md](storage-merchant-screen-contract.md) | `KUiStoreBox` (`box_state` bitflags), `KUiShop` (`GetSellPrice`/tax/repair), `KUiEquipShop` (`S2C 0x7a`, `C2S 0x55/0x03`), and FEAT-16 NPC coordination | TASK-15-19 through TASK-15-19-05, TASK-16-02 through TASK-16-03-01 |
| [bishop-screen-session-seam.md](bishop-screen-session-seam.md) | Authentication and character screen transport boundaries | TASK-15-09 through TASK-15-11, TASK-15-12-01, TASK-15-12-02, TASK-15-13 |
| [character-equip-and-stat-actions.md](character-equip-and-stat-actions.md) | Live equipment eligibility (`CanEquip`, `U-1`), F3 stat-point allocation (`C2S 0x28` / `S2C 0x34`), and `[Str, Dex, Eng, Vit, Ins]` 1:1 wire-order correction | TASK-15-21, TASK-22-30B |
| [feat15-visual-review-findings.md](feat15-visual-review-findings.md) | FEAT-15 headless render visual audit, overlaps, clipping, font, and skinning gaps | TASK-15-23-01 through TASK-15-23-03, TASK-15-24 through TASK-15-24-06 |
| [kui-layout-archive-inventory.md](kui-layout-archive-inventory.md) | Layout parser census and lookup | TASK-15-01, TASK-15-20 |
| [kui-legacy-skin-widget-bindings.md](kui-legacy-skin-widget-bindings.md) | Legacy layout metadata, sprite lookup, and native loader probes | TASK-15-24 through TASK-15-24-06 |
| [kui-type-and-config-inventory.md](kui-type-and-config-inventory.md) | Legacy UI class census and configuration references | TASK-15-01, TASK-15-07, TASK-15-13, TASK-15-15 through TASK-15-20 |
| [kui-user-settings.md](kui-user-settings.md) | Saved server selection, options, and `[ScriptAuto]` persistence | TASK-15-10, TASK-15-14-01, TASK-15-14-02, TASK-18-03, TASK-18-04, TASK-18-07 |
| [screen-runtime-assembly.md](screen-runtime-assembly.md) | Rust UI host, input routing, and screen integration | TASK-15-01 through TASK-15-08, TASK-15-12-02, TASK-15-14-02, TASK-15-15 through TASK-15-18, TASK-15-21, TASK-15-22 |
| [item-attributes-and-durability.md](item-attributes-and-durability.md) | Enhancement tables, item effects, and durability | TASK-14-05-01, TASK-14-05-02, TASK-14-08-01, TASK-14-08-02 |
| [item-rooms-and-equipment.md](item-rooms-and-equipment.md) | F4 matrix geometry, item rooms, and F3 slot mapping | TASK-14-03, TASK-14-04, TASK-14-06-01, TASK-14-06-02, TASK-14-07-01, TASK-14-07-02, TASK-14-07-03 |
| [item-sync-and-move-protocol.md](item-sync-and-move-protocol.md) | Item sync, move requests, removal, rejection, and QuickBar dispatch | TASK-14-02-01, TASK-14-02-02, TASK-14-03, TASK-14-06-02 |
| [item-template-catalog.md](item-template-catalog.md) | Template keys, selected tables, and archive profiles | TASK-14-01-01, TASK-14-01-02, TASK-14-06-01 |
| [item-tooltip-formatting.md](item-tooltip-formatting.md) | Item detail formatting, `item_attribute.txt` Col 20 Vietnamese templates, equipment stats/flavor, and rich-text layout | TASK-14-07-03, TASK-22-25A, TASK-22-25B |
| [combat-cast-command-and-timing.md](combat-cast-command-and-timing.md) | Queued attack wire format, target forms, cooldown and cast stages | TASK-13-04, TASK-13-05-01, TASK-13-05-02, TASK-13-06-01, TASK-13-06-02, TASK-13-07-01, TASK-13-07-02, TASK-13-17-02, TASK-13-19 |
| [combat-learned-skill-sync.md](combat-learned-skill-sync.md) | Learned-skill subtype, supplemental skill records and item opcode audit | TASK-13-03-01, TASK-13-03-02, TASK-13-04, TASK-13-17-02 |
| [combat-overhead-feedback.md](combat-overhead-feedback.md) | Numeric combat feedback wire, overhead ring, colors and lifetimes | TASK-13-12, TASK-13-13-01, TASK-13-13-02, TASK-13-19 |
| [combat-quickbar-and-shortcuts.md](combat-quickbar-and-shortcuts.md) | QuickBar persistence wire, binding actions and cursor arbitration | TASK-13-16-01, TASK-13-16-02, TASK-13-17-01, TASK-13-17-02, TASK-13-19 |
| [combat-status-sync-and-death.md](combat-status-sync-and-death.md) | Local status synchronization, deadlines, death preservation and UI seam | TASK-13-14-01, TASK-13-14-02, TASK-13-15, TASK-13-19 |
| [missile-definition-and-resource-tables.md](missile-definition-and-resource-tables.md) | Missile TSV definitions, resource lookup and archive fixtures | TASK-13-08, TASK-13-18-02 |
| [missile-s2c-sync-and-remove.md](missile-s2c-sync-and-remove.md) | Missile phase and removal frames, target resolution and late sync | TASK-13-09, TASK-13-10-01, TASK-13-10-02 |
| [missile-spawn-tick-and-presentation.md](missile-spawn-tick-and-presentation.md) | Fixed-tick motion, collision, phase effects and cleanup | TASK-13-10-01, TASK-13-10-02, TASK-13-11-01, TASK-13-11-02, TASK-13-19 |
| [skill-data-and-level-resolution.md](skill-data-and-level-resolution.md) | Skill TSV paths, selected profiles, callback contracts and known values | TASK-13-01, TASK-13-02-01, TASK-13-02-02, TASK-13-05-01, TASK-13-18-01, TASK-13-18-02, TASK-13-19 |
| [automove-astar-and-crossmap-pathfinder.md](automove-astar-and-crossmap-pathfinder.md) | `KAutoMove`/`KPlayerAutoMove`, `Extracted_Map_%d.map` A* + DDA LOS smoothing, and `WayOut*` / `WorldPathInfo.txt` graph | TASK-12-03, TASK-12-04 |
| [custom-camp-relation-routing.md](custom-camp-relation-routing.md) | GetRelation custom-camp lookup, mutation, writers, dispatch and lifecycle | TASK-11-06-34, TASK-11-06-35, TASK-11-06-36, TASK-11-06-49 |
| [entity-visibility-resource-state.md](entity-visibility-resource-state.md) | Entity visibility, player resource-state transitions, and concealment | TASK-11-06-06, TASK-11-06-61, TASK-11-06-07 |
| [model-transform-mount-and-override.md](model-transform-mount-and-override.md) | Peer-slot mount placement (AC-7), uniform scale, 64-dir yaw rotation, and `+0x33f4` title model-override lookup | TASK-11-06-65, TASK-11-06-66, TASK-11-06-67, TASK-11-06-08, TASK-11-06-09 |
| [movement-c2s-s2c-sync-and-reconciliation.md](movement-c2s-s2c-sync-and-reconciliation.md) | `KNpc::SendClientCommand`, `C2S 0x23` (`MoveTo`) vs `0x24` (`Sit`), `SO2GameSvrD` dispatch, `S2C 0x25` reconciliation, and `0x60..0x63` correction | TASK-12-04, TASK-12-05, TASK-22-23, TASK-22-53 |
| [movement-kinematics-and-findpath.md](movement-kinematics-and-findpath.md) | `OnDoing[1]`, `0x004a5830` multi-step chunking, `KNpc::MoveOneStep`, and `KFindPath` local avoidance | TASK-12-02 |
| [npc-doing-command-state-machine.md](npc-doing-command-state-machine.md) | `NpcDoing 5..=12`, `SendCommand 8..=11`, `CanChangeDoing` (`0x0049ee3f..0x0049ee75`), `OnDoing`, `KNpc::Paint`, and `0x24` initial-command dispatch (`0x004e3662..0x004e36f7`) | TASK-11-06-29, TASK-11-06-76, TASK-11-06-77 |
| [npc-duration-and-cooldown-audit.md](npc-duration-and-cooldown-audit.md) | `KNpc+0x391c..+0x391e` (`0x004aa380` `ISkill` 3-phase leap timing), `KNpc+0x3914` (`0x004eed00` 2-tick `SendCommand` debounce), and `11-06-09` TODO dispositions | TASK-11-06-09, TASK-11-06-72, TASK-11-06-73 |
| [npcres-table-first-row-lookup.md](npcres-table-first-row-lookup.md) | `KNameList` linear first-match lookup (`0x0051f290`) and row-indexed `人物类型`/`普通npc资源`/`普通npc资源信息`/part table loading (`0x0047ba40..0x0047c919`) | TASK-11-06-71, TASK-11-06-68 |
| [obstacle-bitmask-and-barrier-queries.md](obstacle-bitmask-and-barrier-queries.md) | `KRegionObstacle` bitmask (`nType`/`nKind`), sub-cell triangles, `KSubWorld::TestBarrier*`, PAK histogram, and `map_data.rs` defect | TASK-12-01, TASK-12-02, TASK-12-03 |
| [overhead-nameplate-and-stall-draw.md](overhead-nameplate-and-stall-draw.md) | Overhead orchestrator, HP bar, `character_name_color.ini`, text stack, and U-7 (`+0x2ac`/`+0x1ec`/`+0x33f4`) resolution | TASK-11-06-63, TASK-11-06-64, TASK-11-06-07, TASK-17-04, TASK-17-10 |
| [social-relation-predicates.md](social-relation-predicates.md) | GetRelation local/team/PK/mode/DWORD predicates, arg3 caller census, non-player tail gates, Rust producer wiring plan | TASK-11-06-34, TASK-11-06-35, TASK-11-06-36, TASK-11-06-50, TASK-11-06-51, TASK-11-06-52, TASK-11-06-53, TASK-11-06-54, TASK-11-06-55, TASK-11-06-56 |
| [task-36-peace-byte-writer-trace.md](task-36-peace-byte-writer-trace.md) | Client NPC peace-byte (`+0x39a5`) writer trace — resolves the Task-36 blocker check (no live observation needed) | TASK-11-06-36 |
| [world-tick-activation-and-guard.md](world-tick-activation-and-guard.md) | `KSubWorldSet::MainLoop` (`0x004f18f0`), `KSubWorld::Activate` (`0x00553640`), `KRegion::Activate` (`0x005addb0`), `KNpc::Activate` (`0x0049c690`) `+0x3918` guard, and `+0x38e0` non-expiry census | TASK-11-07, TASK-11-07-01, TASK-11-07-02, TASK-11-07-03 |

Legacy note: `docs/tasks/FEAT-*/RE-FINDINGS.md` and `GHIDRA-FINDINGS.md` files are
frozen planning-stage research from before this convention. They are not updated
and not migrated; new findings go here.
