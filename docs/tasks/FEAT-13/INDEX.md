# TASK INDEX: FEAT-13 — Combat, Martial Arts Skills & Missiles

Task navigation and current counts only. Read the linked task document for requirements, dependencies, execution steps, and verification gates.

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-13-COMBAT-SKILL-MISSILE.md)

| Total tasks | Completed | In progress | Planned |
| :---: | :---: | :---: | :---: |
| 56 | 56 | 0 | 0 |

Counts include primary tasks and sub-tasks owned by this feature. Start with `TASK-13-01` and follow `Depends on` order. Each task requires review before the next starts.

## Primary tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-01](Task-13-01.md) | Load canonical skill definitions in jx2-combat | None | [x] Completed |
| [TASK-13-02](Task-13-02.md) | Resolve per-level combat parameters (parent plan) | TASK-13-01 | [x] Completed |
| [TASK-13-03](Task-13-03.md) | Apply learned-skill records to the local player (parent plan) | TASK-13-01 | [x] Completed |
| [TASK-13-04](Task-13-04.md) | Track combat cooldowns and SkillCDShare mutexes on the world clock | TASK-13-03-02 | [x] Completed |
| [TASK-13-05](Task-13-05.md) | Validate local cast requests and targets (parent plan) | TASK-13-04 | [x] Completed |
| [TASK-13-06](Task-13-06.md) | Route cast commands through existing packet codecs (parent plan) | TASK-13-05 | [x] Completed |
| [TASK-13-07](Task-13-07.md) | Advance accepted casts through world action stages (parent plan) | TASK-13-06 | [x] Completed |
| [TASK-13-08](Task-13-08.md) | Load missile definitions and resource references | TASK-13-05-01 | [x] Completed |
| [TASK-13-09](Task-13-09.md) | Decode missile phase and removal messages | TASK-13-06-01 | [x] Completed |
| [TASK-13-10](Task-13-10.md) | Spawn and step missiles on the world tick (parent plan) | TASK-13-07, TASK-13-08, TASK-13-09 | [x] Completed |
| [TASK-13-11](Task-13-11.md) | Present missile phases and retire finished effects (parent plan) | TASK-13-10 | [x] Completed |
| [TASK-13-12](Task-13-12.md) | Decode numeric combat feedback frames | TASK-13-09 | [x] Completed |
| [TASK-13-13](Task-13-13.md) | Render authoritative numeric overhead feedback (parent plan) | TASK-13-11, TASK-13-12 | [x] Completed |
| [TASK-13-14](Task-13-14.md) | Apply local status sync and death preservation (parent plan) | TASK-13-13 | [x] Completed |
| [TASK-13-15](Task-13-15.md) | Present proven status visual effects | TASK-13-14-02 | [x] Completed |
| [TASK-13-16](Task-13-16.md) | Persist and display verified QuickBar selections (parent plan) | TASK-13-07, TASK-13-15 | [x] Completed |
| [TASK-13-17](Task-13-17.md) | Route mouse and hotkey actions into cast admission (parent plan) | TASK-13-15, TASK-13-16 | [x] Completed |
| [TASK-13-18](Task-13-18.md) | Load selected combat assets in the original archive profile (parent plan) | TASK-13-15 | [x] Completed |
| [TASK-13-19](Task-13-19.md) | Verify the combat loop through the session entry points | TASK-13-17, TASK-13-18 | [x] Completed |
| [TASK-13-20-01](Task-13-20-01.md) | Wire F5 `BGBtn_10`/`BGBtn_11` Info Lookup & Tab 1 `LiveSkillRecipeOpen` Script Split (`Origin: R-04`, `[Complexity: Medium]`) | [TASK-15-33-03](../FEAT-15/Task-15-33-03.md) | [x] Completed |
| [TASK-13-20-02](Task-13-20-02.md) | Wire Legacy QuickBar Expand/Lock Controls, `SubBar` Hit-Test & Lock Enforcement (`Origin: R-04`, `[Complexity: Medium]`) | [TASK-13-20-01](Task-13-20-01.md) | [x] Completed |
| [TASK-13-20-03](Task-13-20-03.md) | Wire Standalone `KUiBookAppendix` (`0xe462_7a9b`) Layout, Bind, Script Dispatch & Overlay Draw (`Origin: R-04`, `[Complexity: High]`) | [TASK-13-20-02](Task-13-20-02.md) | [x] Completed |
| [TASK-13-21-01](Task-13-21-01.md) | Wire `CooldownEquipmentModifiers` & Fix Inverted `timing_adjust` Sign (`Origin: R-09`, `[Complexity: Medium]`) | None | [x] Completed |
| [TASK-13-21-02](Task-13-21-02.md) | Wire `SecondarySpeedModifiers` & `ActiveStatusEntry::word_7` (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-21-01](Task-13-21-01.md) | [x] Completed |
| [TASK-13-22-01](Task-13-22-01.md) | Fix `TargetType == 3` Trap-Targeting (`nParamX == -2`) & Remove `TrapLimitReached` Conflation (`Origin: R-09`, `[Complexity: Medium]`) | None | [x] Completed |
| [TASK-13-22-02](Task-13-22-02.md) | Wire `validate_cast_extended` in `GameSession::check_cast_with_range` (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-22-01](Task-13-22-01.md), [TASK-11-10-02](../FEAT-11/Task-11-10-02.md) | [x] Completed |
| [TASK-13-22-03](Task-13-22-03.md) | Implement `FollowingSkillBurstMode == 1` Early Command-Interrupt Snap (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-22-02](Task-13-22-02.md) | [x] Completed |
| [TASK-13-22-04](Task-13-22-04.md) | Wire `NextSkillID` Combo Chain (`skill_type == 13`) in `WorldState` & `GameSession` (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-22-03](Task-13-22-03.md) | [x] Completed |
| [TASK-13-22-05](Task-13-22-05.md) | Wire `SubSkill1ID`/`SubSkill2ID` Cast-Release Resolution in `WorldState` (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-22-04](Task-13-22-04.md) | [x] Completed |
| [TASK-13-23-01](Task-13-23-01.md) | Unify Procedural `GetSkillLevelData` onto `jx2-script::ScriptVm` & Retire `ProcVm` (`Origin: R-09`, `[Complexity: Medium]`) | None | [x] Completed |
| [TASK-13-23-02](Task-13-23-02.md) | Parse `special_state_config.txt` & Resolve `&ss_` Tooltip Tokens (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-23-01](Task-13-23-01.md) | [x] Completed |
| [TASK-13-23-03](Task-13-23-03.md) | Parse `skill_adjust.txt` & Expose `SkillAdjustTable` on `SkillTable` (`Origin: R-09`, `[Complexity: Medium]`) | [TASK-13-23-02](Task-13-23-02.md) | [x] Completed |

## Task-13-02 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-02-01](Task-13-02-01.md) | Implement pure-Rust declarative SKILL script parser and Link evaluator | TASK-13-01 | [x] Completed |
| [TASK-13-02-02](Task-13-02-02.md) | Wire raw-GBK PAK script resolution into SkillTable and WorldState | TASK-13-02-01 | [x] Completed |

## Task-13-03 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-03-01](Task-13-03-01.md) | Decode learned-skill subtype 0x32/3 and supplemental 0x6e record | TASK-13-01 | [x] Completed |
| [TASK-13-03-02](Task-13-03-02.md) | Implement LocalSkillRoster and wire 0x32/0x6e in jx2-world | TASK-13-02-02, TASK-13-03-01 | [x] Completed |

## Task-13-05 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-05-01](Task-13-05-01.md) | Implement CastTarget, CastDecision, and validate_cast in jx2-combat | TASK-13-04 | [x] Completed |
| [TASK-13-05-02](Task-13-05-02.md) | Mount cooldowns on WorldState and add GameSession::check_cast | TASK-13-05-01 | [x] Completed |

## Task-13-06 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-06-01](Task-13-06-01.md) | Add attack constructors and target decoders to C2sNpcCommandSync and S2cNpcCommandSync | TASK-13-05 | [x] Completed |
| [TASK-13-06-02](Task-13-06-02.md) | Wire typed attack routing in jx2-world and GameSession::request_cast | TASK-13-06-01 | [x] Completed |

## Task-13-07 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-07-01](Task-13-07-01.md) | Implement ActiveCastState, CastReleaseEvent, and Attack/Cast tick stages | TASK-13-06 | [x] Completed |
| [TASK-13-07-02](Task-13-07-02.md) | Wire 0x26 timing fields and GameSession cast stage entry | TASK-13-07-01 | [x] Completed |

## Task-13-10 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-10-01](Task-13-10-01.md) | Implement generational MissileEngine kinematics and sync in jx2-combat | TASK-13-08, TASK-13-09 | [x] Completed |
| [TASK-13-10-02](Task-13-10-02.md) | Mount MissileEngine on WorldState and route 0x2b/0x75 | TASK-13-07, TASK-13-10-01 | [x] Completed |

## Task-13-11 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-11-01](Task-13-11-01.md) | Retire vanished, out-of-bounds, and stale type-1 missiles in jx2-combat | TASK-13-10 | [x] Completed |
| [TASK-13-11-02](Task-13-11-02.md) | Project missile phases and one-shot phase audio in WorldRenderBridge | TASK-13-11-01 | [x] Completed |

## Task-13-13 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-13-01](Task-13-13-01.md) | Implement OverheadFeedbackQueue 20-slot ring in jx2-combat | TASK-13-11-01, TASK-13-12 | [x] Completed |
| [TASK-13-13-02](Task-13-13-02.md) | Wire 0x35-0x37 feedback into WorldEntity, sync, and WorldRenderBridge | TASK-13-11-02, TASK-13-13-01 | [x] Completed |

## Task-13-14 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-14-01](Task-13-14-01.md) | Decode S2C 0x4d, 0x81, and 0x82 local status packets | TASK-13-12 | [x] Completed |
| [TASK-13-14-02](Task-13-14-02.md) | Implement LocalStatusTable and death preservation in jx2-combat and jx2-world | TASK-13-13, TASK-13-14-01 | [x] Completed |

## Task-13-16 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-16-01](Task-13-16-01.md) | Implement QuickBarState and GameSession::assign_quickbar/clear_quickbar | TASK-13-07, TASK-13-15 | [x] Completed |
| [TASK-13-16-02](Task-13-16-02.md) | Add ShellResult::consumed and QuickBarHudModel cooldown overlays in jx2-ui | TASK-13-16-01 | [x] Completed |

## Task-13-17 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-17-01](Task-13-17-01.md) | Implement CombatInputRouter and SkillShortcutBindings in jx2-app | TASK-13-16-01 | [x] Completed |
| [TASK-13-17-02](Task-13-17-02.md) | Wire selected_skill and handle_combat_action into GameSession | TASK-13-16-02, TASK-13-17-01 | [x] Completed |

## Task-13-18 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-18-01](Task-13-18-01.md) | Implement pure-Rust xx_config AES-256-CBC tab loader in jx2-data | TASK-13-08 | [x] Completed |
| [TASK-13-18-02](Task-13-18-02.md) | Wire xx_config tab loader into SkillTable and verify Original archive profile | TASK-13-15, TASK-13-18-01 | [x] Completed |
