# Evidence: Parity Audit — Gameplay Systems, Config Tables & Lua Bindings

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (paired with legacy `\settings\` corpus of 249 files and `crates/jx2-{combat,item,world,quest,social,nav,audio,script,render,app,screens}/src/**`)
- **Date:** 2026-12-15
- **Confidence:** observed (`z_unpacked.exe` `\settings\*` / `TLua_Funcs` scan + full Rust crate inspection)
- **Reproduce:** Extract `[\\/]settings[\\/][^"<>]+\.(txt|ini|tab|cfg)` from `z_unpacked.exe` (`255` hits) and audit against `crates/*/src/**/*.rs` excluding tests.
- **Used by:** TASK-23-01A, TASK-23-01B, TASK-23-02A, TASK-23-02B, TASK-23-03A, TASK-23-03B, TASK-23-04A, TASK-23-04B, TASK-23-05A, TASK-23-05B, TASK-23-06A, TASK-23-06B

---

## 1. Config Table Coverage (`\settings\*`: ~68 Loaded vs. 170+ Missing)

### 1.1 Partially Loaded Core Tables (Notable Skipped Columns)
| Config Path | Loader (`crate::symbol`) | Gap / Skipped Columns |
| :--- | :--- | :--- |
| `\settings\skill\skills.txt` (61 cols) | `jx2-combat/src/data/skill_def.rs` (`SkillTable::from_vfs`) | Skips 18 cols: `Faction`, `RoutePlace`, `Series`, `ExtraSeries`, `Style2`, `MoveType`, `UseAR`, `Retrusive`, `FormerSkillID`, `PoisonFlag`, `PoisonSeries`, `MissleClientOnly`, `MissleStopWhenMove` (`U-22-72-2`), `EffectRadius`, `LevelUpScript`, `PersistTimeEnhanceCoefficient`, `PersistTimeUpperLimitSec`, `SpecialStateLimit`. |
| `\settings\item\*.txt` (29 T1 tables) | `jx2-item/src/catalog.rs` (`ItemCatalog::from_vfs`) | `surface.txt` excluded; col 23 script path string discarded (bool only); item width/height, attack speed, magic attrib ranges, visual part IDs, bind/expire/split/quality cols unparsed. |
| `\settings\item\item_attribute.txt` | `jx2-item/src/attributes.rs` | Ignores sub-effects beyond 3, equip-type match flags, weight/level bands. |
| `\settings\item\enhance\weapon_enhance.txt` | `jx2-item/src/attributes.rs` | Skips cost/odds/material cols; only weapon enhance loaded. |
| `\settings\buysell.txt`, `goods.txt` | `jx2-item/src/shop_catalog.rs` | Skips cols 4/6/9; `coin > 0` rejected at runtime. |
| `\settings\npcs.txt` (53 cols) | `jx2-world/src/template.rs` (`NpcTemplateTable::from_vfs`) | Skips **42 cols** (AI type/interval, 4 skills/levels/probs, drops, level, exp1/2, boss flag, regen, crit, scripts). **Bypasses AES decryption** (`vfs.read_file` directly, `TODO(FEAT-11-01A)`). |
| `\settings\player\player_setting.ini` | `jx2-world/src/template.rs:391` | Only parses `[Main] Walk`/`Run`; skips `[Main] QianZhuangDaYang`/`PK` and entire `[Reputation]` section. |
| `\settings\player\title.txt` (13 cols) | `jx2-world/src/attr_tables.rs` (`PlayerTitleTable`) | Only parses `GENRE`, `DETAIL_TYPE`, `CONTENT`; skips 10 cols (`UNREPLACABLE`, `UNREMOVABLE`, `VERSION`, `EXPIRE`, `TYPE`, `SCRIPTFILE`, `EQUIPFUN`, `UNEQUIPFUN`, `ICONPATH`, `REMARK`). |
| `\settings\player\pet\pets.txt` (22 cols) | `jx2-app/src/game_session.rs:8641` (`PetTemplateTable`) | Only parses 2–3 ID/name cols; skips 19 cols (`NpcTemplateId`, `Level`, `MinTianZi`, `MaxTianZi`, `Skill1..4`, `SkillLv1..4`, `ModuleOffsetX/Y`, `Scale`, `BgImage`, `Describe`, etc.). |
| `\settings\object.txt` / `objdata.txt` | `jx2-world/src/obj.rs` (`ObjDataKindTable`) | Only hashes col 0 and parses col 1 `Kind`; skips sprite/model, sound, layer, script, light, obstacle, interact range. |
| `\settings\map_links.ini` | `jx2-screens/src/world_map.rs:307` | Only parses `[0]` world-map hotspots; regional/sub-map sections ignored. |
| `config.ini` `[TIMEAMBIENT]` | `jx2-render/src/terrain.rs` | Parser `TimeAmbientTable::from_ini_bytes` exists but is **never called** by `world_renderer.rs:398` (hardcodes `TimeAmbientTable::default()` + `12.0`). |

### 1.2 Major Legacy `\settings\` Tables NOT Loaded (0%)
1. **Life Skills & Crafting:** `\settings\skill\{skills_compose,skills_compose_type,skills_gather,gather_tool}.txt`, `gather_map.ini`, `compose\recipe.txt`; `\settings\item\{composeprice,composerate}.txt`, `compose\siling_mount_*.txt`.
2. **Enhancement, Bagua, Gem, EquipFeed, Sets, WeaponEffects, LeftPearl, Collect:**
   - `\settings\item\enhance\{cap,cloth,shoe,cape,badge,foot,lucky}_enhance.txt`, `armory_{advance,level,quality,rebuild}.txt`, `cut_block_level.txt`, `pet_sword_level.txt`
   - `\settings\item\{ba_gua_*,lingshiattr,stonelim,epurate_*,twin_diagram}.txt`
   - `\settings\item\gem\{item_gem,common_enhance_gem}.txt`, `common_enhance_{embroidery,unbind}.txt`, `attrtransform.txt`, `equip_recycle*.txt`
   - `\settings\item\equip_feed\*.txt`, `\settings\item\upgrade\upgrade_sc_equipment*.txt`
   - `\settings\magicdesc.ini`, `\settings\item\{suit_name,suit_attribute,item_attr_match,item_inhesion_attr,itemattr_ext,item_effect,item_extend_display,item_knife_stone,itemvalue,item_setting.ini,abrade_rate.ini,surface.txt,coin.txt,fu_info.txt,book_appendix.txt}`
   - `\settings\item\weapon_effect.txt`, `\settings\weaponeffect\*.txt`
   - `\settings\item\left_pearl\*.txt`, `\settings\item\collect\*.txt`
3. **Meridian, Reborn, Charm, Reputation & PvP Rank:** `\settings\player\meridian\*.txt`, `\settings\player_reborn.txt`, `\settings\player\{life_level_inc,faction_bounce,route_uniform,muti_exp_info,reputation,reputationlevellimit,charm_level,charm_rank,xvx_rank}.txt`.
4. **Pets, Gu, IBShop, VIP & Activities:** `\settings\item\{pet_feed,pet_feed_interactive,pet_level_up,pet_settings.ini,gu_matrix_title.txt,gu_setting.ini,ib.txt,ibsort.ini}`, `\settings\player\pet\{pet_book_consume_speed,pet_compose_rate,pet_compose_rate_level}.txt`, `\settings\{vip_card,fair,fair_star}.txt`, `\settings\activity_interface\*.txt`, `\settings\online\*.txt`.
5. **Guild Totem, Chat Filter/Cost, Search, Triggers & Render Configs:** `\settings\tongsetting\tongtotem.txt`, `\settings\{chatsentfilter.txt,player\chat_cost.ini,map_search.ini,map_traffic.ini,npc_search.ini,npc_wuxing.txt,StringTable.txt,game_setting.ini,color_adjustment.ini}`, `\settings\npc\{npc_replace_name_new,npc_replace_name_old,npc_settings.ini}`, `\settings\skill\{skill_adjust,skill_filter_effect,skill_filter_immunity,skill_words,corpse_revival,special_state_config}.txt`, `\settings\trigger\*.txt`, `\settings\task\{daily_reg_award,event_talknpc,yunbiao}.txt`, `\settings\npcres\{DecorateModelInfo.ini,decorateeffectinfo.ini,shadow_long.ini,shadow_m.ini}`.

---

## 2. Parsed Struct Fields NEVER Read in Runtime Logic

| Crate & File | Struct | Unread / Dead Field(s) |
| :--- | :--- | :--- |
| `jx2-combat/src/data/skill_def.rs` | `SkillCombatRow` | `missle_relative_pos_type`, `next_skill_id`, `next_skill_wait_time`, `sub_skill1_id`, `sub_skill2_id` |
| `jx2-combat/src/data/skill_def.rs` | `SkillResourceEntry` | `blade`, `blade_ani`, `blade_mtl` (`TODO(U-SFX-3)`), `blur_num`, `blur_interval` (`TODO(U-SFX-6)`) |
| `jx2-combat/src/data/missile_def.rs` | `MissileDef` | `name_raw`, `damage_range_w`, `damage_range_h`, `damage_num_limit` |
| `jx2-combat/src/data/missile_def.rs` | `MissileResDef` | `blur_num`, `blur_interval`, `light_radius`, `light_color_raw` |
| `jx2-world/src/entity.rs` | `NpcTemplate` | `series_atk`, `life_max`, `replace_res` |
| `jx2-world/src/entity.rs` | `PlayerNormalSyncMirror` | `attr_2_payload`, `attr_3_payload`, `feature_flags`, `player_word_ee`, `stat_f9`, `stat_d4`, `stat_d8` |
| `jx2-world/src/entity.rs` | `WorldEntity` | `hidden_by_state_flag` (`U-8-3`), `misc_flags_f0`, `aux_33dc` (`U-8-2`), `initial_command_id`, `initial_command_params` |
| `jx2-world/src/subworld.rs` | `SubWorld` | `weather` (written at `subworld.rs:55`, 0 reads) |
| `jx2-world/src/overhead_color.rs` | `NameColorPalette` | `npc_target` |
| `jx2-render/src/npcres.rs` | `CharacterTypeEntry` | `shadow_size` |
| `jx2-quest/src/catalog.rs` | `QuestCatalog` / Entries | `f11_left`, `task_id_status`, `GTaskMainEntry.{task_flag,from_npc,to_npc,ex_conditions,task_actions,skip_task}`, `GTaskDialogEntry.finish_talk`, `F11TaskDetail.{mother_id,prize_id,level,top,value2,remark}` |

---

## 3. Gameplay State Machine & Subsystem Gaps

1. **Combat / Skills / Buffs / Missiles (`jx2-combat`, `jx2-world`):**
   - `jx2-combat/src/data/skill_level.rs:340..395`: procedural Lua `GetSkillLevelData` returns `CombatError::UnsupportedSkillScript`.
   - `jx2-combat/src/cooldown.rs:96` (`TODO(FEAT-13-04-EQUIP)`): `attr 0x16f` & `0x14d..0x152` equipment CD reductions unimplemented.
   - `jx2-combat/src/missile/engine.rs:1115` (`TODO(FEAT-22-92-U1)`): secondary speed modifiers (`attr[0x97]/[0x98]/[0xa2]/[0x153..=0x157]`) unimplemented.
   - `jx2-combat/src/validator.rs`: `target_type == 3` (Trap) unhandled; reagent & non-mana costs (`gas`, `spirit`, `momentum`, `lingli`, `tianzi`, `love_degree`, `%` mana, item reagents) unchecked.
   - `world.rs`: `NextSkillID`/`SubSkill1..2ID` not executed; `follow_launcher: false` hardcoded (`3465`, `U-22-72-2`).
   - `render_bridge.rs:1435-1436`: status event `0x87` UI icon/title callback & poison/frost/stun/burn visual tints (`TODO(FEAT-13-15-TINT)`) unimplemented.
2. **Items & Economy (`jx2-item`, `jx2-app`):**
   - No runtime systems for item enhancement, Bagua/Lingshi/Gem socketing, equipment feed/evolution, recycling, Left Pearl quench/disassembly, suit bonuses, weapon-effect activation (`WeaponEffectActive` no-op at `host.rs:9364`), or Life-Skill crafting.
   - `inventory.rs:154-207`: only 10 of ~16+ rooms defined; `equipment.rs:473`: steps 20–21 (attached sub-items) skipped; `permissions.rs:38-43`: `can_split` always `Unknown`; `game_session.rs:936`: book `bonus_0x18a` hardcoded `0` (`TODO(U-BK-1)`); `storage.rs:18`: `unlocked_pages` defaults to `2`.
3. **Entities, FSM, Pets & Titles (`jx2-world`, `jx2-app`):**
   - `fsm.rs:129-158` (`TODO(FEAT-11-06-ANIM)`): `NpcDoing 13..=28` use coarse `LogicalAction` approximations.
   - `sync.rs`: `0x25` `cmd_state` `1,2,7,8,0x0a,0x0d,0x0f..=0x14` unmapped; `0x26` & `0x24` `initial_command_id` unmodelled.
   - `world.rs:1831`: reborn stat-cap table not wired; `world.rs:2929`: leap duration deferred (`18` ticks).
   - Pets: no summoning AI, feed, level-up, skill-book, or compose state machines. Titles: no icon, expiry, or equip-script enforcement.
4. **Quests & Dialogs (`jx2-quest`, `jx2-app`):**
   - `QuestStore::push_repeatable_entries` (`store.rs:299-325`) emits placeholder `"REPEATABLE 1..3"`.
   - `MainEventDesc.txt` loader leaves `MainEventDef::finish_step = 0` (`catalog.rs:293`).
   - `taskid_status.txt` & `F11_left.txt` unused at runtime; `\settings\trigger\*.txt` not loaded; `CountDownDialog` (`S2C 0x7c`) has no UI/C2S reply.
5. **Social & Navigation (`jx2-social`, `jx2-nav`):**
   - Friends/Blacklist/Enemy (`KUiChatCentre`), Mail (`KUiPostOffice*`), and Auction House are 0% implemented.
   - Chat: `chatsentfilter.txt` & `chat_cost.ini` not loaded; `BanChannel` in `ShortcutRegistry` never checked by `ChatStore`.
   - Guild: 13 operations (`Appoint`, `Demise`, `Dismiss`, `Title`, `Operation`, `Permissions`, `Totem`, `Treasury`, `5x TotemMaterial`) & Guild Create disabled.
   - Nav: `map_search.ini`, `npc_search.ini`, `map_traffic.ini`, and regional `map_links.ini` sections not loaded.
6. **Audio & Rendering (`jx2-audio`, `jx2-render`, `world_renderer.rs`):**
   - `Bus::Ambient` (`jx2-audio/src/mixer.rs:31`) has **0** production callers.
   - Day/night cycle hardcoded to `12.0` (`world_renderer.rs:398`, `scene.rs:597`).
   - Weather effects (`SubWorld.weather`) 0% implemented.
   - `BladeTrail` (`fx.rs:583`) and `AfterimageTrail` (`fx.rs:879`) have **0** production callers; no dynamic point lights (`skinned_mesh.wgsl` single directional light only); no entity ground shadows; DDS `.spr` frames (`spr.rs:404`) and paletted/grayscale TGA (`tga.rs:44`) unsupported.

---

## 4. Lua VM & `KLuaScript` Bindings (`jx2-script` vs. `z_unpacked.exe` 275 Functions)

1. **Table Coverage (`48 / 275` registered; `225` absent across 7 `TLua_Funcs` tables):**
   - `0x008f9dc8` Skill-App (`0/2`), `0x008f9dd8` Fight-Team (`0/3`), `0x008f9e60` NPC (`0/1`), `0x008f9ed8` MissionEx (`0/8`), `0x008f9f18` Item/SubData (`0/23`), `0x008fa040` Core World/VFS (`2/127`: scoped `Include` + no-op `Import`; missing `TabFile_*`, `IniFile_*`, `Say`, `Talk`, `GetPos`, `PlaySFX`, `OpenUi`, etc.), `0x008fbce8` UI/Shortcuts (`48/111`: 38 emitters/mutators + 10 stubs).
2. **10 Runtime Stubs (`crates/jx2-script/src/runtime.rs:484-503`):** `GetRecentPlayerName` (`""`), `GetCurrentChannelName` (`""`), `SetEmote`, `ShowWindow`, `SetChatFontSize`, `SetChannelTextColor`, `SetMeTextColor`, `SetFriendTextColor`, `SetStrangerTextColor`, `ShowTopScore`.
3. **11 No-Op `ScriptHostCommand` Handlers (`crates/jx2-screens/src/host.rs:9351-9426`):** `MoveTo`, `TurnTo`, `SwitchScreen`, `SetFullWindow`, `WeaponEffectActive`, `PrintScreen`, `HoldCursor`, `SwitchPrivateMsgMode`, `SayEmote`, `MouseAction`, `Set3D`.
4. **`Open`/`Switch` Coverage (`script_bridge.rs:146-200`):** `Open()` implements **12 / 70** targets (+ 2 `NoopStub`); `Switch()` implements **6 / 11** targets (missing `pk`, `showplayermana`, `showplayernumber`, `switch`, `combat`).
5. **Lua 4.0 VM Gaps (`vm.rs`, `compat.rs:175-178`):** `%upvalue` rejected (`UnsupportedLua4Upvalue`), `newtag`/`settag`/`settagmethod` missing (blocking `ktabfile.lua` / `globalfunctions.lua`), and 8 on-demand client scripts (`gmscript.lua`, `mail.lua`, `collection.lua`, etc.) lack host VM execution.
