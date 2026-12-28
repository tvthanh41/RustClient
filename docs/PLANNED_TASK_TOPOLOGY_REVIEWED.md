# Planned Task Topology — Already Reviewed Task Docs

> **Scope:** every `[ ] Planned` task document under `docs/tasks/FEAT-*/` whose doc has already passed a task-doc review (the `auto-task-doc-reviewer` pipeline). Companion file: [`PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md`](PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md) — the Planned tasks still awaiting doc review, in dependency order.
> **Generated:** 2026-12-28 from the live tree + git history on branch `main` (refreshed after completing `TASK-15-48-05` and recent merges; 33 Planned tasks remain across FEAT-15, FEAT-16, and FEAT-17). Method: see §1.

## 1. How "already reviewed" was determined (reproducible)

No task doc carries an in-file `Reviewed:` field (0/33 Planned docs contain the word "reviewed"), so review status was recovered from **git history**, which is where the doc-reviewer skill records its work:

| Class | Evidence in git history | Meaning | Count |
|---|---|---|---:|
| `REVIEWED_DIRECT` | a `clarify and harden TASK-XX for entry-level execution` commit names the task | Individually reviewed/hardened after creation (strongest evidence) | 0 |
| `REVIEWED_SPLIT` | the file was **created** by a `docs(FEAT-XX): split TASK-<parent> into atomic sub-tasks…` commit | Reviewed as a slice of that split (staged facts→draft→verify pipeline, swarm-audited in `full` mode) | 33 |
| `REVIEWED_SPLIT_MCPONLY` | split commit subject carries `(MCP-only, not swarm-audited)` | Reviewed by the MCP pipeline only; **no swarm diff audit** — re-audit recommended before execution | 0 |
| `NEEDS_REVIEW` | created by a research/planning/`feat` commit, no harden/split commit ever named it | Not yet doc-reviewed → see companion file | 0 |

Reproduce: for each Planned file, `git log --diff-filter=A -- <file>` (creation commit; do **not** pass `--follow` on split slices, since rename-following maps a new slice back to its parent's creation commit) and `git log --grep=<TASK-ID>` (harden commits naming it).

> [!NOTE] **Limits of this classification.** `REVIEWED_SPLIT` proves the doc was reviewed **at split time**; it does not re-verify anchors against today's `crates/` code. If an upstream task landed code changes after the split, the downstream doc's `STOP`/pre-flight checks are the safety net — treat those as mandatory, not boilerplate.

## 2. Totals

- Planned task docs (header `[ ] Planned`, excluding non-task reports such as `Task-08-07-report.md`): **33** (all match `MASTER_TASK_INDEX.md`)
- Already reviewed: **33** (0 direct-harden + 33 by-split + 0 by-split/MCP-only)
- Still needs doc review: **0** — [docs/PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md](PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md)

### Per-feature summary

| Feature | Planned | Reviewed | Needs review |
|---|---:|---:|---:|
| FEAT-15 | 21 | 21 | 0 |
| FEAT-16 | 3 | 3 | 0 |
| FEAT-17 | 9 | 9 | 0 |
| **Total** | **33** | **33** | **0** |

## 3. Dependency topology (Planned subgraph)

Edges are the `Depends on:` IDs. Dependencies on Completed tasks are treated as satisfied and do not create levels; only Planned→Planned edges order the queue. Result: **36 Planned→Planned edges, 0 dangling task-file references** (every linked task file exists), longest chain **7 levels deep** (L0→L6).

```mermaid
flowchart LR
    FEAT15["FEAT-15 UI screens<br/>21 reviewed"]
    FEAT16["FEAT-16 dialogs/quests<br/>3 reviewed"]
    FEAT17["FEAT-17 chat/guild/trading<br/>9 reviewed"]
    FEAT16 --> FEAT15
    FEAT17 --> FEAT15
```

### Execution levels (topological order within the Planned subgraph)

Within a level, tasks are mutually independent (no Planned→Planned dependency between them) and can be taken in any order. All listed tasks are *Reviewed* (0 *Needs review*).

| Level | Tasks |
|---:|---|
| L0 | [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md); [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md); [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md); [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md); [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md); [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md); [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md); [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md); [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) |
| L1 | [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md); [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md); [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md); [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md); [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md); [TASK-15-48-04](tasks/FEAT-15/Task-15-48-04.md); [TASK-16-08-02](tasks/FEAT-16/Task-16-08-02.md); [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md); [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md); [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md); [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) |
| L2 | [TASK-15-40-02](tasks/FEAT-15/Task-15-40-02.md); [TASK-15-41-03](tasks/FEAT-15/Task-15-41-03.md); [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md); [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md); [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md); [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md); [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) |
| L3 | [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md); [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md); [TASK-15-46-03](tasks/FEAT-15/Task-15-46-03.md) |
| L4 | [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) |
| L5 | [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md) |
| L6 | [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) |

### Cross-feature Planned→Planned edges (10)

| Dependent (Planned) | Depends on (Planned) |
|---|---|
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) | [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) |
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) | [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) |
| [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md) | [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md) |
| [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) | [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) | [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) | [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) |
| [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |

## 4. Reviewed tasks by feature

### FEAT-15 (21 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md) — Wire `KUiRoleButton` (`0x9080_eb56`) dynamic portrait swap on `KUiPlayerBar[BtnRoleInfo]` | SPLIT | L0 | TASK-15-30-01 | `2d3bc481` docs(FEAT-15): split TASK-15-30 into atomic sub-tasks for entry-level execution |
| [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md) — Spawn `KUiSysMsgCentre` (`0x10a1_c4b0`) floating system-notification icon queue | SPLIT | L1 | [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md) | `2d3bc481` docs(FEAT-15): split TASK-15-30 into atomic sub-tasks for entry-level execution |
| [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md) — Live `CraftCatalog` Consumers, PAK Widget Text/Occlusion Sync & `ScreenHost::set_compose_progress` | SPLIT | L0 | TASK-14-14, TASK-15-29-02, TASK-15-36-01, TASK-15-39-01 | `f7402bbe` docs(FEAT-15): split TASK-15-39 into atomic sub-tasks for entry-level execution |
| [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md) — Typed `C2sBaGuaSuit::Sub2` (`BaGuaComposeArgs`) & Legacy `NewGather` Lifecycle (`OperationRequest` `0x2a`/`0x18`/`0x07`) | SPLIT | L1 | TASK-14-14, TASK-15-27-01, TASK-15-36-01, [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md) | `f7402bbe` docs(FEAT-15): split TASK-15-39 into atomic sub-tasks for entry-level execution |
| [TASK-15-40-02](tasks/FEAT-15/Task-15-40-02.md) — Implement `KUiOfflineTrade` (`OpenUiSync 0x0f`, `提交物品框_小.ini` `0xdd76_7221`) & `C2S 0x26` (`0x39`/`0x3a`) Wiring | SPLIT | L2 | TASK-05-15-01, TASK-15-31-02, [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md), TASK-15-40-01 | `1427a322` docs(FEAT-15): split TASK-15-40 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md) — Wire Chat/Progression Routing & Implement `KUiMomentum` (`0x4023ae09`) + `KUiFair`/`KUiFairHelp` (`0x8be35454`/`0x76d0c09b`) | SPLIT | L0 | TASK-11-10-03, TASK-15-36-05 | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) — Implement PAK-Backed `KUiCharmFrame`/`Main`/`Rank` (`0xddac3226`/`0x9a1382f9`/`0x6890f23a`) & `KUiPetBook`/`KUiPetCompose` (`0xd9093900`/`0x409f07a1`) | SPLIT | L1 | TASK-14-16-04, [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md) | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-03](tasks/FEAT-15/Task-15-41-03.md) — Bind `KUiMeridian`, `KUiLeftPearl*` & `KUiCollection*` to R-11 State/Actions and Remove Speculative `S2C 0x92`/`0x9b` Reads | SPLIT | L2 | TASK-14-16-04, TASK-15-36-03, TASK-15-36-04, TASK-15-36-05, [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) — Wire `FriendsUiState` (`S2C 0x3e`) & `MailUiState` (`S2C 0xa6`, `Open("MailBox")`, `KUiSysMsgCentre` Badge) onto `GameSession` (Origin: R-12A) | SPLIT | L2 | [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md), TASK-15-31-02, TASK-15-35-02, TASK-15-35-03, [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md), [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) | `c8288338` docs(FEAT-15): split TASK-15-42 into atomic sub-tasks for entry-level execution |
| [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md) — Wire Remaining 6 Chat HUD Buttons, Hidden Dropdowns & PAK-Backed `KUiFaceSelector` (`0xd210_026c`), Gesture Popup (`0x5f81_df5e`) & Cancel-Interaction (`0xce71_3405`) (Origin: R-12A) | SPLIT | L3 | [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md), [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md), [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md), TASK-18-09 | `c8288338` docs(FEAT-15): split TASK-15-42 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) — Wire PAK-Backed Tong Sub-Screens, `WndEdit` Inputs & `UiTongTotem` (`tongtotem.txt` / `S2C 0x78`) | SPLIT | L4 | [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md), [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md) — Wire Party Wheel Scroll (`handle_party_scroll`) & Activate 11-Action `ExtendedPlayerSocialMenuState` | SPLIT | L5 | [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md), [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) — Wire Master-Prentice Routing & `CDC 0x80` Refresh and Incoming `S2C 0x52` Interactive Prompt | SPLIT | L6 | [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md), [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md), [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md) — Wire F11 KUiTaskCan (Non-Overlapping Layout) & All 6 SCRIPT_QUEST_* Controls | SPLIT | L1 | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) — Wire NPC Talk Portrait [NpcPic]/[ImgHead] on 提示.ini (0x6c932e86) & 提示2.ini (0x9e4a9744) | SPLIT | L2 | [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md), TASK-16-07-01, [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md) — Route DiceWeave, Promote BountyUiState Setters & Wire C2S 0x6a/0x52/0x55/0x09 + MonthlyGoals/Activity Tables | SPLIT | L1 | TASK-05-19-03, TASK-05-20-01, TASK-15-31-02, TASK-15-37-03, [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md) — Implement PAK-Backed KUiPopFrame (0x3c63d8e0) & KUiLargeMsg (0x75dd6f86) Table Consumers | SPLIT | L3 | [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md), [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md), [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md) — Migrate F3 Tab 0 to `KWndNpcView` (`set_model_view`) & Wire F3 Tab 2 `TabPage_2_PetView` 3D Preview | SPLIT | L2 | TASK-10-19-02, [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md), TASK-15-46-01 | `01aef3ec` docs(FEAT-15): split TASK-15-46 into atomic sub-tasks for entry-level execution |
| [TASK-15-46-03](tasks/FEAT-15/Task-15-46-03.md) — Wire `KUiIbPreview` (`0xe497f5d8`) 3D Try-On & Generic `KWndModel` / `KWndModel_Dice` / `KWndEffect` Preview Bindings | SPLIT | L3 | TASK-15-26-02, [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md) | `01aef3ec` docs(FEAT-15): split TASK-15-46 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md) — Wire Bishop 2FA (`KUiInputDynamicPassword`) & AntiPlug (`KUiAntiPlug` -> `C2S 0x49`) | SPLIT | L0 | TASK-15-48-02 | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-04](tasks/FEAT-15/Task-15-48-04.md) — Add GameServer Receive-Idle Timeout & `KUiConnectInfo` World-Disconnect Modal | SPLIT | L1 | [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md) | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |

### FEAT-16 (3 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md) — Wire Merchant Coin Purchases (`validate_buy_with_coin`) & Buy Modal Xu/Coin Toggle | SPLIT | L0 | TASK-16-07-03, TASK-05-20-03 | `ef80de24` docs(FEAT-16): split TASK-16-08 into atomic sub-tasks for entry-level execution |
| [TASK-16-08-02](tasks/FEAT-16/Task-16-08-02.md) — Wire Live Repair Price Estimation, `JudgeBtn` Identify Mode (`C2S 0x2d`) & Shop `BtnHelp` | SPLIT | L1 | [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md), TASK-05-20-03 | `ef80de24` docs(FEAT-16): split TASK-16-08 into atomic sub-tasks for entry-level execution |
| [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) — Wire QuestTriggerTables, Acceptable Quests, Checked Task Values, Config Tables & Extended Say (C2S 0x65) in GameSession | SPLIT | L0 | TASK-16-09-01, TASK-05-20-03, TASK-16-07-01, TASK-16-07-03 | `61e3bbc6` docs(FEAT-16): split TASK-16-09 into atomic sub-tasks for entry-level execution |

### FEAT-17 (9 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) — Wire Trade Yinpiao Extra-Currency Pipeline & `KUiTrade` (`0x69104ac6`) `BtnHelp` | SPLIT | L0 | TASK-14-11-02, TASK-15-34-03 | `952e7833` docs(FEAT-17): split TASK-17-11 into atomic sub-tasks for entry-level execution |
| [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md) — Enable `KUiStallManage` (`BtnViewMessage`/`BtnHelp`) & `KUiStall` (`BtnLeftMessage`/`BtnHelp`) Controls | SPLIT | L1 | [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md), TASK-14-11-02, TASK-15-34-03 | `952e7833` docs(FEAT-17): split TASK-17-11 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) — Unify `GameSession` `FriendListStore`, Expand Blacklist Filtering & Persist Blacklist INI (Origin: R-12A) | SPLIT | L0 | TASK-05-19-03 | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) — Wire `GameSession` `MailStore` (`S2C 0xa6`), Chat Filter/Cost/Interval/Ban Policies & Vitals Gate (Origin: R-12A) | SPLIT | L1 | TASK-05-18-03, [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md) — Parse Emote & Gesture PAK Tables (`EmoteCatalog`) & Wire into `GameSession` (Origin: R-12A) | SPLIT | L2 | [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) — Wire Guild Totem Catalog, `S2C 0x78` `TongBaseRefresh` & `C2S 0x48` Guild Action Alignment | SPLIT | L0 | TASK-05-17-04, TASK-05-20-02, TASK-05-20-03 | `8c4239f1` docs(FEAT-17): split TASK-17-13 into atomic sub-tasks for entry-level execution |
| [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md) — Wire `ROOM_GUILD_BOX = 19` into `GameSession` Storage & Item Move Flow | SPLIT | L1 | [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | `8c4239f1` docs(FEAT-17): split TASK-17-13 into atomic sub-tasks for entry-level execution |
| [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) — Wire Party MemberAttrSync/Overrides, Prompt TTL Expiry, and Master-Prentice S2C 0x7f Control & C2S 0x57 Emitters (Origin: R-12B) | SPLIT | L1 | TASK-05-20-01, TASK-05-20-03, [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | `b081f4d3` docs(FEAT-17): split TASK-17-14 into atomic sub-tasks for entry-level execution |
| [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) — Wire Interactive Player Action Handshake (S2C 0x52..0x54/0x7d, C2S 0x3d..0x3f) & ParityS2cEvents in GameSession (Origin: R-12B) | SPLIT | L2 | TASK-17-14-01, [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) | `b081f4d3` docs(FEAT-17): split TASK-17-14 into atomic sub-tasks for entry-level execution |
