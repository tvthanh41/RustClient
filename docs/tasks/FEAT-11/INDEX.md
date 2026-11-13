# TASK INDEX: FEAT-11 — World Entity Simulation & State Machine (`crates/jx2-world`)

> **Feature Metadata:**
> - **Feature ID:** `FEAT-11`
> - **Feature Specification:** [`docs/features/FEAT-11-ENTITY-AND-WORLD-SIM.md`](../../features/FEAT-11-ENTITY-AND-WORLD-SIM.md)
> - **Reverse Engineering Evidence:** [`docs/tasks/FEAT-11/RE-FINDINGS.md`](RE-FINDINGS.md)
> - **Target Crate:** `crates/jx2-world` (plus protocol wire corrections in `crates/jx2-protocol`)
> - **Architecture Layer:** Layer 5 (Core Gameplay Logic & World Simulation)
> - **Status:** `[ ] In Progress (5/7 primary tasks completed; all 18 Task-11-05 remediation children completed; Task-11-06 has nine implementation children plus twenty-two review remediation tasks; 11-06-01..04 and their remediation accepted; 11-06-05 implemented, 26/27/30/31 accepted; 29 completed awaiting re-review; 28/05 re-review pending; legacy timing-parity probe assigned to 09 AC-7; Task-11-07 planned. Plan approval and per-child review required.)`
> - **Last Updated:** `2026-11-13`

---

## 1. Architectural Overview & Scope Boundaries

`FEAT-11` implements the core client-side world entity simulation (`KSubWorld`, `KRegion`, `KNpcSet`, `KNpc`, `KPlayer`) in a dedicated `crates/jx2-world` crate, bridging network packets (`crates/jx2-protocol`) to visual scene rendering (`crates/jx2-render`) and typography/UI (`crates/jx2-text`).

```mermaid
flowchart LR
    NET["crates/jx2-protocol<br/>0x22..0x2a, 0x40, 0x6d, 0x7e"] --> SYNC["jx2-world::sync<br/>WorldSyncHandler &<br/>C2S 0x26/sub0 Request Queue"]
    CFG["settings.pak<br/>\\settings\\npcs.txt<br/>player_setting.ini"] --> TMPL["jx2-world::template<br/>NpcTemplateTable"]
    TMPL --> WORLD["jx2-world::WorldState<br/>SlotMap<EntityKey, WorldEntity>"]
    SYNC --> WORLD
    WORLD <--> SUB["jx2-world::subworld<br/>KSubWorld & 9x KRegion<br/>16x32 Cell Ref Counts"]
    WORLD <--> FSM["jx2-world::fsm<br/>29-State NpcDoing FSM &<br/>Q16.10 Sub-Cell Movement"]
    WORLD --> BRIDGE["jx2-world::render_bridge<br/>SceneQueue & Paperdoll<br/>+ Overhead Nameplate/HP"]
    BRIDGE --> RENDER["crates/jx2-render<br/>Isometric Scene & Paperdoll"]
```

### Scope Boundaries (`FEAT-11` vs Downstream Features)
- **In Scope (`FEAT-11`):**
  1. Generational `SlotMap<EntityKey, WorldEntity>` storage + `dw_id -> EntityKey` hash index + `\settings\npcs.txt` template table loader (`KNpcTemplate::Init` at `VA 0x005b2e70`).
  2. `KSubWorld` and `KRegion` (`3x3 = 9` active regions, `16x32` cells per region, per-cell `npc_ref` occupancy counter, `Q16.10` sub-cell fixed-point coordinate conversion `Mps2Map` / `Map2Mps`, and cross-region boundary handovers).
  3. Character Finite State Machine (`NpcDoing` `0..28`, `NpcCommand`, 64-direction trigonometry `MoveOneStep`, state priority guards, and `NpcDoing -> jx2_render::npcres::LogicalAction` mapping).
  4. S2C Opcode Table, Protocol Framing & Codec Corrections in `crates/jx2-protocol` (`0x22` `S2cSyncWorld`, `0x23` `S2cPlayerNormalSync`, `0x24` `S2cNpcNormalSync` `u32` len + full `+0x19..+0x12b` header incl. equipment/camp/`state_byte`/tong/stall, `0x25` `S2cNpcPosMinSync` 17B, `0x26` `S2cNpcCommandSync` 23/31B, `0x27` `S2cNpcSecondarySync` 23B, `0x28`/`0x31`/`0x39` `VariableU32AtOffset1` + `0x48` `Fixed(5)` + `0x55` `Fixed(25)` client-framer alignment, `0x29` `S2cNpcRemoveSync` 9B on wire, `0x2a` `S2cNpcDeathSync` 9B, `0x40` `S2cNpcSyncWithoutPos` 25B per-axis 24-bit coords, `0x6d` `S2cNpcMinSync` 9B **state-only** with bit-20 invariant validation, `0x7e` `S2cNpcMedSync` 21B incl. `life_percent`/`dir`, `PackedNpcPosition` 24-bit `mps_x`/`mps_y`, and `C2sNpcRequest` = **C2S `0x26` sub-opcode 0, 6B**). Explicit debt tracking (`// TODO(FEAT-12-OBJECTS-MISSILES)`) for `0x2b..0x2f`.
  5. Authoritative world entity synchronization (`WorldSyncHandler` handling `0x22..0x2a`, `0x40`, `0x6d`, `0x7e`), voluntary action dispatch via `0x26` (`Walk`, `Attack`, `Skill`, `Sit`, `Stand`, `Jump`, `Death`; direct `Run` sync deferred `TODO(FEAT-11-05F)`), unknown-NPC recovery via `0x26` sub-opcode 0, and client rubber-banding/interpolation (`50 < delta <= 200` walk while standing, `> 200` remote snap, `> 400` local player snap; **`0x6d` is not interpolation input**).
  6. Visual bridge from `WorldEntity` to `jx2_render::npcres::NpcResRegistry` and `jx2_render::scene_queue::SceneQueue`, plus relation classification (`KNpcSet::GetRelation` at `VA 0x00493450`; `Dialoger = Kind 6`), overhead nameplate/health bar render descriptors, and dynamic animation clip frame derivation (`// TODO(FEAT-11-06-ANIM)` for `m_TotalFrames` at `+0x38f4`).
  7. Fixed-step 18 TPS simulation (`WorldSimulation` + `jx2_app::GameSession` as the sole timing owner), `last_active_tick` double-tick prevention guard (`m_LastActiveTime` at `+0x3918`), and end-to-end integration seam verification.
- **Out of Scope (Deferred to Downstream Features):**
  - A* obstacle pathfinding and click-to-move prediction (`FEAT-12`).
  - Object/Missile wire packets (`0x2b` Missile 21B, `0x2c` ObjAdd variable `u32` min 33B, `0x2d` ObjState 6B, `0x2e` Trap variable `u32` min 33B, `0x2f` ObjRemove 6B) tracked as `// TODO(FEAT-12-OBJECTS-MISSILES)` in `crates/jx2-protocol`; parsers stay `Unsupported`/`RawUnknown` until FEAT-12.
  - Skill execution trees and combat damage popups (`FEAT-13`).
  - Full inventory/equipment item attribute tables (`FEAT-14`).

---

## 2. Evolution Phases & Task Breakdown

| Task ID | Phase | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-01** | Phase 1: Data & Storage | Core Entity Data Model, `SlotMap` Arena & `\settings\npcs.txt` Template Loader | `P0` | `4.0h` | `[x] Completed` | [`Task-11-01.md`](Task-11-01.md) |
| **TASK-11-02** | Phase 1: Spatial Grid | Spatial Partitioning (`KSubWorld`, 9-Region Window, `jx2_render::coords` Integration & Region Handover) | `P0` | `3.5h` | `[x] Completed` | [`Task-11-02.md`](Task-11-02.md) |
| **TASK-11-03** | Phase 2: FSM & Motion | Character Finite State Machine (`NpcDoing`, `NpcCommand`, 64-Dir Stepping & `LogicalAction` Bridge) | `P0` | `4.0h` | `[x] Completed` | [`Task-11-03.md`](Task-11-03.md) |
| **TASK-11-04** | Phase 2: Protocol Codecs | S2C Opcode Table, Protocol Framing & Wire Codec Corrections (`crates/jx2-protocol`) | `P0` | `4.0h` | `[x] Completed` | [`Task-11-04.md`](Task-11-04.md) |
| **TASK-11-05** | Phase 2: Net Sync | World Entity Network Synchronization, Interpolation & `0x26` Rate-Limited Request | `P0` | `5.5h` | `[x] Completed` | [`Task-11-05.md`](Task-11-05.md) |
| **TASK-11-06** | Phase 3: Visual Bridge | Entity Visual Bridge (`NpcResRegistry` Paperdoll/Model Sync, Relation Bits, Overhead Nameplates & Health Bars) | `P0` | `34.0h total` | `[ ] Planned parent` | [`Task-11-06.md`](Task-11-06.md) |
| **TASK-11-07** | Phase 4: Tick & Audit | World Simulation Tick, Double-Tick Guard & `jx2-app` Composition Seam | `P0` | `3.5h` | `[ ] Planned` | [`Task-11-07.md`](Task-11-07.md) |

### 2.1 Third-Review Remediation Sub-Tasks (`Task-11-05-01..07`, added `2026-11-11`)

Source review: [`REVIEW-Task-11-05.md`](REVIEW-Task-11-05.md) §2 / §6. Every HIGH and MEDIUM finding
gets its own task; all LOW findings are consolidated into one batch task
(rule: [`docs/02_TASK_EXECUTION_FRAMEWORK.md`](../../02_TASK_EXECUTION_FRAMEWORK.md) §6).

| Sub-Task | Finding | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-01** | HIGH-1 | `0x23` Identity Header Remap (`sex` / `figure` / `level`) | `P0` | `3.0h` | `[x] Completed` | [`Task-11-05-01.md`](Task-11-05-01.md) |
| **TASK-11-05-02** | HIGH-2 | `0x23` Tail Remap (Attributes, Flag Word, Money Candidate & Stat Dwords) | `P0` | `3.0h` | `[x] Completed` | [`Task-11-05-02.md`](Task-11-05-02.md) |
| **TASK-11-05-03** | MEDIUM-2 | `0x23` String Slots (`stall_name` / `name` / `secondary_name`) | `P1` | `1.5h` | `[x] Completed` | [`Task-11-05-03.md`](Task-11-05-03.md) |
| **TASK-11-05-04** | MEDIUM-3 | `0x23` Login Position (`map_x` / `map_y`) | `P1` | `1.5h` | `[x] Completed` | [`Task-11-05-04.md`](Task-11-05-04.md) |
| **TASK-11-05-05** | MEDIUM-1 | `0x25` Non-Local Flag Trio & Attribute-1 Baseline | `P1` | `1.5h` | `[x] Completed` | [`Task-11-05-05.md`](Task-11-05-05.md) |
| **TASK-11-05-06** | MEDIUM-4 | Command 8 Death-Cast Side Effects & Buff-Purge Tracking | `P1` | `2.5h` | `[x] Completed` | [`Task-11-05-06.md`](Task-11-05-06.md) |
| **TASK-11-05-07** | LOW-1..5 | Consolidated LOW Batch (Naming, Orphan Anchors & U-3/U-4 Docs) | `P2` | `2.0h` | `[x] Completed` | [`Task-11-05-07.md`](Task-11-05-07.md) |

**Recommended execution order:** `01 → 02 → 03` (shared `S2cPlayerNormalSync` migration), then
`04 → 05 → 06 → 07`. Sub-tasks `01`–`03` must not be interleaved with other `0x23` struct edits.

### 2.2 Task-11-05-01 Fix-Review Remediation (`Task-11-05-08`, added `2026-11-11`)

Fix review: [`REVIEW-Task-11-05-01.md`](REVIEW-Task-11-05-01.md) — fix commit `a0237b1` is
**accepted** (AC-1..AC-7 met, both canonical binaries re-derived); four Low findings F1–F4 remain.
Per framework §6.1 they are consolidated into one batch task.

| Sub-Task | Findings | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-08** | F1–F4 | LOW Batch — Telemetry Path, Orphan Series Enum, FEAT-05 Spec Correction, Level Wording | `P2` | `1.5h` | `[x] Completed` | [`Task-11-05-08.md`](Task-11-05-08.md) |

### 2.3 Task-11-05-02 Fix-Review Remediation (`Task-11-05-09`, added `2026-11-11`)

Fix review: in-session review of fix commit `39ef10e` (no separate review document) — the `0x23` tail
remap is **accepted** (AC-1..AC-7 met; the `+0xec..+0x110` map re-derived from `z_unpacked.exe` and
`SO2GameSvrD_unpacked.bin`; 9/6/16 targeted tests, workspace/clippy/fmt clean). Three Low findings
F1–F3 remain and are consolidated into one batch task per framework §6.1. The source review's §6.3
status for HIGH-2 was corrected to `[x] Completed` during the review.

| Sub-Task | Findings | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-09** | F1–F3 | LOW Batch — Feature-Flag Test Mask, `+0xee` Sign-Extension Note & `rg` Evidence Correction | `P2` | `1.0h` | `[x] Completed` | [`Task-11-05-09.md`](Task-11-05-09.md) |

### 2.4 Task-11-05-03 Fix-Review Remediation (`Task-11-05-10..12`, added `2026-11-11`)

Fix review: in-session review of the `Task-11-05-03` fix (no separate review document) — the `0x23`
string-slot rename is **accepted**. The three slots were re-derived from `z_unpacked.exe`
(`+0x8c` → `0x004e2eb9..0x004e2ee6`; `+0xac` → `0x004e2b8f..0x004e2bc3`; `+0xcc` →
`0x004e2eec..0x004e2ef8`, with no write to `npc+0x33f4` anywhere in `0x004e2a90..0x004e3046`), all
six ACs are met, and the gates are green (11/6 + 19/9 targeted tests, affected-crate
workspace/clippy/fmt clean — the two PNG-evidence demo tests are blocked only by the sandbox write
denial on `target/`). Two Medium findings and four Low items remain.

**Update `2026-11-11`:** `TASK-11-05-10` (M-1) is **completed** — `apply_npc_normal` now guards the
`0x24` `+0x10b` title copy on a non-empty wire field (client `VA 0x004e320e..0x004e3217`), with the
seam test `npc_normal_sync_empty_title_preserves_existing_title`; 31/31 `network_sync_tests`,
workspace/clippy/fmt green (see [`Task-11-05-10.md`](Task-11-05-10.md) §5.2). `M-2` and `L1–L4`
remain open.

**Update `2026-11-12`:** `TASK-11-05-11` (M-2) is **completed** — `RE-FINDINGS.md` §6 now lists the
`+0x2cc..+0x2f2` paperdoll block (all five setter `VA`s), the `+0x2ac..+0x2cc` secondary-name row
(`FUN_004abc00`, both producers), and `+0x294..+0x2ac` as an explicit unknown, with a dated
correction preserving the old `+0x294..+0x2f0` wording; the gap is also recorded in §9 and in
`INDEX.md` §5, and `Task-11-05-03` §0 links here. Only `L1–L4` (`Task-11-05-12`) remain open
from this fix review.

| Sub-Task | Finding | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-10** | M-1 | `0x24` `+0x10b` Title Copy — Restore the Client's Non-Empty Guard | `P1` | `1.0h` | `[x] Completed` | [`Task-11-05-10.md`](Task-11-05-10.md) |
| **TASK-11-05-11** | M-2 | `KNpc` Field Map Correction — Paperdoll Equipment Starts at `+0x2cc`, Not `+0x294` | `P1` | `1.5h` | `[x] Completed` | [`Task-11-05-11.md`](Task-11-05-11.md) |
| **TASK-11-05-12** | L1–L4 | LOW Batch — Consumer Anchor/`U-7`, Copy Semantics, Guard Deviation, Index Totals | `P2` | `1.5h` | `[x] Completed` | [`Task-11-05-12.md`](Task-11-05-12.md) |

**Recommended order:** `11 → 12` (the evidence map, then the docs batch). `11` and `12` both touch
`RE-FINDINGS.md` §6/§9; `12` still touches `apply_npc_normal` comments/tests.

### 2.5 Task-11-05-04 Fix-Review Remediation (`Task-11-05-13..14`, added `2026-11-11`)

Fix review of the committed login-position fix (no separate review document) — the `0x23`
`+0x35/+0x39` application is **accepted**: AC-1..AC-5 met, 23/23 `network_sync_tests`, workspace
tests/clippy/fmt clean, and the region/cell conversion matches `FUN_00553840` (`>> 9` / `>> 10`).
The review found one new field-map defect in the same handler plus Low documentation/tracking debt.

| Sub-Task | Finding | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-13** | M-1 | `0x23` `+0x3d` State-Flags Remap — Apply the Login Player State Word | `P1` | `2.0h` | `[x] Completed` | [`Task-11-05-13.md`](Task-11-05-13.md) |
| **TASK-11-05-14** | L1–L4 | LOW Batch — U-2 Wording, `SetMpsPos` Side-Effect Debt, Failure Doc & Tracking | `P2` | `1.0h` | `[x] Completed` | [`Task-11-05-14.md`](Task-11-05-14.md) |

**Recommended order:** `13 → 14` (rename/apply the `state_flags` field first; the doc-only batch then
uses the final names). `13` is the only task touching `S2cPlayerNormalSync`; `14` touches
`sync.rs` docs and the U-2 owner rows.

**Update `2026-11-12`:** `TASK-11-05-13` (M-1) is **completed** — `S2cPlayerNormalSync.state_flags`
replaces `sub_world_id` (wire-identical, 273 bytes), one shared `apply_player_state_flags`
helper (13 masks set/clear, sex last-write-wins + log, `hidden_by_state_flag` +
`TODO(FEAT-11-06A)`) wired on spawn + both update paths; 14 `player_tests` / 34
`network_sync_tests` / full packages / workspace (excl. render/ui per review precedent) /
clippy `-D warnings` / fmt green (see [`Task-11-05-13.md`](Task-11-05-13.md) §5–§6). Only
`L1–L4` (`Task-11-05-14`) remain open from this fix review.

**Update `2026-11-12` (fix review):** [`TASK-11-05-13`](Task-11-05-13.md) is **accepted** after an
independent re-derivation from both canonical binaries (client `0x23` read/call order + the
`FUN_0050ab70` 15-bit map; server `FUN_0064e624` inverse map + `+0x3d` store). AC-1..AC-6 met;
gates re-run green (14/6/34 targeted, full workspace, workspace clippy `-D warnings`, fmt). Five
documentation/comment-only findings were **fixed in-review** (test-doc bind-path claim, anomalous-raw
overclaim, `entity.rs` raw/bool + polarity caveat, bit `0x8000` and player-kind-gate precision); no
code behavior changed and **no new task** was opened, so the task counts do not move. Caveat: the
`hidden_by_state_flag` polarity is a hypothesis owned by `TODO(FEAT-11-06A)`; the in-session
verdict is recorded in `Task-11-05-13.md` §6.

### 2.6 Task-11-05-05 Fix-Review Remediation (`Task-11-05-15..17`, added `2026-11-11`)

Fix review of commit `2f04e33` (no separate review document) — the `0x25` non-local flag trio and the
implicit attr-1 baseline are **accepted**: the `flags1` bit `6/5/7` → `0x0020_0000` / `0x0800_0000` /
`0x0004_0000` mapping was re-derived from `z_unpacked.exe` (`VA 0x004e48a6..0x004e48da`,
`0x004e4970..0x004e499e`), the `0x6d` sources were re-derived (`VA 0x004e438c..0x004e43ba`), and the
gates are green (26/26 `network_sync_tests`, `cargo test --workspace`, clippy `-D warnings`, fmt). The
review found one new `0x25` field gap in the same handler plus Low documentation/test debt. A second
review pass (after `Task-11-05-06` landed) re-accepted the fix and found one more `+0xf8` mirror-fidelity
gap; both passes are logged in [`Task-11-05-05.md`](Task-11-05-05.md) §6.

| Sub-Task | Finding | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-15** | M-1 | `0x25` `flags1` Bit 3 — Player State Flag & `KNpcRes` Mode Toggle | `P1` | `2.0h` | `[x] Completed` | [`Task-11-05-15.md`](Task-11-05-15.md) |
| **TASK-11-05-16** | L1–L4 | LOW Batch — Test Mask Typo, AC-4 Anchor, Attr-1 Range & DoD Consumer Claim | `P2` | `1.0h` | `[x] Completed` | [`Task-11-05-16.md`](Task-11-05-16.md) |
| **TASK-11-05-17** | M-1 (2nd pass) | `0x25` `flags2` Mirror Fidelity — Client Stores the 4-bit Mode Nibble, Not the Raw Word | `P1` | `1.5h` | `[x] Completed` | [`Task-11-05-17.md`](Task-11-05-17.md) |

**Recommended order (update `2026-11-12`):** `16 → 17 → 15` — all three completed
(`16` test mask/docs, `17` `+0xf8` mirror correction, `15` bit-3 deviation counter).
All three edited `network_sync_tests.rs` and the same `sync.rs` handler, so they were
never run in parallel.

**Fix review `2026-11-12`:** `Task-11-05-16` remains completed. The verdict, L1–L4 closure,
documentation corrections, and validation evidence are recorded in
[`Task-11-05-16.md` §6](Task-11-05-16.md#6-execution-log--living-bug-fix-log).
No new task was opened; counts and the remaining `17 → 15` execution order are unchanged.
**Update `2026-11-12`:** `TASK-11-05-17` is **completed** — `WorldEntity.mode_val: u8` replaces
`flags2` (nibble stored for every entity, `VA 0x004e4918`), the raw-word assertion is replaced
by `assert_eq!(entity.mode_val, 3)`, new seam test `pos_min_stores_mode_nibble` added, and the
`+0xf8` claims in `Task-11-05.md`/`REVIEW-Task-11-05.md` are corrected with dated notes
(`RE-FINDINGS.md` §3.8/§9 already carried them). Gates: 70/70 `jx2-world`, workspace `ok`,
clippy clean, fmt clean (see [`Task-11-05-17.md` §5–§6](Task-11-05-17.md#6-execution-log--living-bug-fix-log)).
**Update `2026-11-12`:** `TASK-11-05-15` is **completed** — U-8 bounded (no gameplay name
proven for `0x3a60102` / `+0x668c` bit `0x4`), kind-gated
`SyncStats::unapplied_player_state_bit3` deviation counter + `TODO(FEAT-11-05-15)` /
`TODO(FEAT-11-06A)`, new seam test `pos_min_flags1_bit3_player_state` (36/36
`network_sync_tests`, workspace `ok`, clippy `-D warnings`, fmt clean). The original three tasks are complete; additional reporting parity is tracked
in Task-11-05-18, with actual U-8 behavior still deferred to Task-11-06.

**Fix review `2026-11-12`:** verdict and triage are in [Task-11-05-17 §6](Task-11-05-17.md#6-execution-log--living-bug-fix-log). Documentation/comment corrections only; no new tasks or count changes. U-9 is deferred to planned `Task-11-06`, with app ingress owned by planned `Task-11-07`.

**Fix review 2026-11-12:** [Task-11-05-15 §6](Task-11-05-15.md#6-execution-log--living-bug-fix-log) records the verdict and triage. The permitted counter fallback is accepted with caveat; it does not implement player-state transitions. One Medium finding opens the task below; documentation/comments were corrected in-review.

| Sub-Task | Finding | Task Title | Priority | Est. Hours | Status | Specification File |
| :---: | :---: | :--- | :---: | :---: | :---: | :--- |
| **TASK-11-05-18** | M-1 | Track the `0x6d` Bit-28 Player-State Deviation | `P1` | `1.5h` | `[x] Completed` | [Task-11-05-18.md](Task-11-05-18.md) |

**Fix review `2026-11-12` (`7b9e2fd`):** accepted the packet-diagnostic fallback
with U-8 deferred to Task-11-06 and app diagnostics to Task-11-07. No new code
findings/tasks; the missing wiring inventory was fixed in-review. See the existing
[Task-11-05-18 execution log](Task-11-05-18.md#6-execution-log) for triage,
re-disassembled binary evidence and passing workspace/clippy/scoped-fmt checks.
Task counts are unchanged.

Recommended order: remaining `06` (U-7/U-8/U-9 probe + shared consumer) → `07` (app ingress/diagnostics).
FEAT-11 totals: 25 tasks, 23 completed, 0 in progress, 2 planned.

**Task-11-05-09 fix review (`2026-11-12`):** accepted within its tests/documentation scope;
one wording correction fixed in-review. Triage and validation are in its existing §6 log.
Full workspace validation encountered the already tracked Task-20-01 atlas-process crash;
non-render workspace tests, clippy and scoped fmt pass. No new tasks or count changes.

**Task-11-05-12 fix review (`2026-11-12`):** accepted after documentation/comment corrections recorded in its existing §6 log. The `0x24` name copy is guarded in the client; U-7 is explicitly deferred to planned Task-11-06 (§4 / AC-9). No new tasks; totals remain `25/20/0/5`.


### 2.7 Task-11-05-07 Fix Review (`2026-11-11`)

Fix review of commit `aae1a46` (no separate review document) — the LOW-1..LOW-5 batch is **accepted**:
every cited VA was re-disassembled from the canonical `z_unpacked.exe` (digest re-verified), the attr-1
= 100 asymmetry was additionally proven at the `0x25` (`VA 0x004e4946..0x004e496b`) and `0x6d`
(`VA 0x004e4362..0x004e4387`) write sites, `+0x0b` is confirmed unread by two independent scan methods,
and the gates are green (13/10/6/30 targeted, workspace/clippy/fmt clean). The review found only
documentation/comment issues, which were **fixed in-review** per framework §6.1 (no sub-task): the
`Task-11-05-07.md` §1.1 snippet labels (`movsx` at `4e2d92`) and the stale `raw_0c` comment in
`player_tests.rs:140` → `aux_0c`. The stale §6.3 rows of [`REVIEW-Task-11-05.md`](REVIEW-Task-11-05.md)
were corrected to `[x] Completed` in the same pass.

### 2.8 Task-11-05-10 Fix Review (`2026-11-11`)

Fix review of commit `c9f9642` (no separate review document) — the `0x24` `+0x10b` non-empty title
guard is **accepted**: the canonical `z_unpacked.exe` digest was re-verified, the guard block
`0x004e320b..0x004e325a` re-disassembled exactly as cited, whole-handler scans
(`0x4e3050..0x4e47b0`, `0x4e2a90..0x4e3046`) confirmed `npc+0x33f4` has no writer outside the
guarded block and `0x23` carries none, and the Rust guard is exactly equivalent to the client's
first-byte test (`read_fixed_tcvn3_str` trims at the first NUL; the writer zero-fills the rest).
Gates re-run green (31/13 targeted, workspace/clippy/fmt). One Low doc-only finding — the
`MASTER_TASK_INDEX` TOTAL Completed cell read `86` where the per-feature rows sum to `85` (a `+1`
drift carried since the `Task-11-05-17` recomputation) — was **fixed in-review** per framework
§6.1 (no sub-task).

### 2.9 Task-11-05-13 Fix Review (`2026-11-12`)

Fix review of commit `af9d10e` — the `0x23` `+0x3d` state-flags remap is **accepted**. The canonical
`z_unpacked.exe` and `SO2GameSvrD_unpacked.bin` digests were re-verified; the client read/call order
(`VA 0x004e2bde` sex, `0x004e2daa` word read, `0x004e2dbc` `FUN_0050ab70` call, `0x004e2e70` position)
and the full 15-bit map, the server inverse map (`FUN_0064e624`, `VA 0x0064e646..0x0064e7ff`) and the
`+0x3d` store (`VA 0x0064907a`) were re-disassembled exactly as cited. AC-1..AC-6 met; gates are green
(14/6/34 targeted, full `cargo test --workspace`, workspace clippy `-D warnings`, fmt). The review
found only documentation/comment issues, **fixed in-review** per framework §6.1 (no sub-task): the
stale bind-path claim in `player_normal_sync_maps_sex_figure_level`; the AC-3/DoD overclaim that the
anomalous-sex test proves the raw `+0x07` path (the raw value is overwritten and intentionally
unobservable at the seam); the `entity.rs` "stored raw" wording plus the unproven
`hidden_by_state_flag` polarity; and the missing notes for reserved bit `0x8000` and the
`KNpc+0x108 == 5` gate on bits `0x8`/`0x1000`. The `0x1000` polarity caveat remains owned by
`TODO(FEAT-11-06A)`. No new task, no count movement; the in-session verdict and evidence are
recorded in `Task-11-05-13.md` §6.

---

### 2.10 Task-11-06 Implementation Decomposition (2026-11-12)

The [planning review](REVIEW-Task-11-06.md) rejected the four-hour monolith. Documentation defects were Fixed in-review; these are nine planned slices of existing scope, not nine code-bug findings. The primary remains planned and counted; children are counted separately. Task-11-06-01 was implemented in c11fc54; its review requires changes before acceptance.

| Sub-Task | Bounded Deliverable | Estimate | Status |
| :--- | :--- | :---: | :--- |
| [TASK-11-06-01](Task-11-06-01.md) | Normal NPC resource loading | 3.0h | [x] Completed - reviewed |
| [TASK-11-06-02](Task-11-06-02.md) | Player paperdoll and mount composition | 4.0h | [x] Completed - fix reviewed |
| [TASK-11-06-03](Task-11-06-03.md) | Action mapping and visual playback | 4.0h | [x] Completed - fix reviewed |
| [TASK-11-06-04](Task-11-06-04.md) | Deterministic FSM duration integration | 4.0h | [x] Completed - reviewed after 24/25 |
| [TASK-11-06-05](Task-11-06-05.md) | Relations and U-9 mode consumer | 4.0h | [ ] Changes required - remediation 26..28 |
| [TASK-11-06-06](Task-11-06-06.md) | Visibility/resource state and U-8 | 4.0h | [ ] Planned |
| [TASK-11-06-07](Task-11-06-07.md) | Overhead descriptors and U-7 | 4.0h | [ ] Planned |
| [TASK-11-06-08](Task-11-06-08.md) | Cache, world transforms and scene collection | 4.0h | [ ] Planned |
| [TASK-11-06-09](Task-11-06-09.md) | Packet-to-render assembly audit/handoff | 3.0h | [ ] Planned |

Default order: **01 -> 02 -> 03 -> 04 -> 05 -> 06 -> 07 -> 08 -> 09 -> Task-11-07**, with user review after each child. Resources from 01/02 feed 03; 03 metadata feeds 04; 05 feeds 07; 06 controls shared visibility in 07/08; 08 composes them and 09 audits all seams. Re-plan before a child exceeds five hours.

**Update `2026-11-12` (TASK-11-06-02):** player body selection and paperdoll/mount
composition implemented in `crates/jx2-world/src/player_visual.rs`
(`select_player_body`, `build_player_visual`, `PlayerVisualRequest::from_entity`,
`PlayerMountComposition`, `PlayerEquipmentNote`) with 5/5 target tests, full
`jx2-world` 87/87, workspace exit 0, clippy `-D warnings` and scoped fmt clean.
Real mount assets expose no rider socket, so mounted characters anchor at the
root transform; the gap is reported and owned by `TASK-11-06-08` (AC-7).

**Current FEAT-11 totals:** 53 tasks = 7 primary + 18 Task-11-05 children + 28 Task-11-06 children; **43 completed, 1 in progress, 9 planned** (01..04 accepted; 05 reopened by its implementation review; 06..09 plus remediation 26..28 planned). The parent 34.0h is the original implementation-child subtotal, not additional effort. Earlier dated totals are historical.

**Authoritative unknown owners:** U-7 -> 11-06-07, U-8/visibility -> 11-06-06, U-9/pet/peace -> 11-06-05, playback -> 11-06-03, FSM duration policy -> 11-06-04, legacy duration slot-scaling parity -> 11-06-09 AC-7, identity/default equipment -> 11-06-02. The [parent ownership table](Task-11-06.md#4-inherited-unknown-and-todo-ownership) supersedes broad historical 11-06A/B assignments. Code anchors migrate during implementation.

### 2.11 Task-11-06-01 Implementation Review (2026-11-12)

Changes required; verdict/triage in the [existing task log](Task-11-06-01.md#61-implementation-review---2026-11-12). No review-result document created.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-10](Task-11-06-10.md) | M1 / Medium | Reject Non-Finite NPC Geometry | 2.0h | [x] Completed |
| [TASK-11-06-11](Task-11-06-11.md) | M2 / Medium | Share Parsed Normal NPC Resources | 3.0h | [x] Completed - reviewed |
| [TASK-11-06-12](Task-11-06-12.md) | M3 / Medium | Persist Independent NPC Fixture Expectations | 2.0h | [x] Completed - reviewed |
| [TASK-11-06-13](Task-11-06-13.md) | L1 / Low batch | LOW Findings Batch - Builder Failure Coverage | 1.5h | [x] Completed |

Order: 10 -> 11 -> 12 -> 13 -> re-review 01 -> 02. No new binary semantic unknown; U-7/U-8/U-9 owners unchanged. Implementation requires approval.

### 2.12 Task-11-06-01 Fix Review (2026-11-12)

Reviewed 6598c53; changes required. Full triage is in the [existing parent log](Task-11-06-01.md#62-fix-review---2026-11-12). Tasks 10/13 accepted; 11/12 reopened. No new review-result document.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-14](Task-11-06-14.md) | F1 / Medium | Reject invalid cache entries and recover after repair | 2.0h | [x] Completed - reviewed |
| [TASK-11-06-15](Task-11-06-15.md) | F2 / Medium | Propagate true archive precedence into loader manifests | 2.0h | [x] Completed |

Order: 14 -> 15 -> re-review 01 -> 02. Both tasks edit loader/test contracts. Existing U-7/U-8/U-9 owners stay unchanged. Five target tests, full workspace, jx2-world clippy and fmt pass.

### 2.13 Task-11-06-01 Residual Fix Review (2026-11-12)

Reviewed e6f1b80; provenance fix accepted (12/15 closed), cache recovery still requires changes (14 reopened; 11/01 remain open). [Existing task log](Task-11-06-01.md#64-residual-fix-review---2026-11-12) contains the full triage. No review-result document created.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-16](Task-11-06-16.md) | F3 / Medium | Evict invalid resources already retained by cache | 2.0h | [x] Completed |

Order: 16 -> re-review 14/11/01 -> 02. Six target tests, full workspace and world/VFS clippy pass; world fmt passes, VFS baseline fmt drift recorded. No new binary unknown.

### 2.14 Task-11-06-01 Final Fix Review (2026-11-12)

Accepted 23bcd1d within the CPU resource-loading scope. Tasks 16/14/11 and parent 01 closed; no new findings/tasks. Full verdict/triage in the [existing task log](Task-11-06-01.md#66-final-fix-review---2026-11-12). Eight target tests, full workspace and world/VFS clippy pass; world fmt passes, VFS baseline fmt drift remains recorded. Production bridge wiring remains 08. Next planned slice is 02, subject to user approval; no implementation started during review.

## 3. Dependency Graph & Execution Order

```mermaid
flowchart TD
    T1["TASK-11-01<br/>Entity Model, SlotMap &<br/>npcs.txt Template Loader"] --> T2["TASK-11-02<br/>KSubWorld, 9x KRegion &<br/>Q16.10 Coordinate Grid"]
    T2 --> T3["TASK-11-03<br/>29-State NpcDoing FSM &<br/>64-Dir Sub-Cell Movement"]
    T4["TASK-11-04<br/>S2C Opcode Table, Framing &<br/>Wire Codecs (jx2-protocol)"]
    T3 --> T5["TASK-11-05<br/>World Entity Network Sync,<br/>Interpolation & 0x26 Request"]
    T4 --> T5
    T3 --> T6["TASK-11-06 parent<br/>Nine implementation sessions"]
    T5 --> T6
    T6 --> V1["01 Resources"] --> V2["02 Players"] --> V3["03 Playback"]
    V3 --> V4["04 FSM Durations"] --> V5["05 Relations / U-9"]
    V5 --> V6["06 Visibility / U-8"] --> V7["07 Overheads / U-7"]
    V7 --> V8["08 Cache / Transforms / Scene"] --> V9["09 Assembly Audit"]
    T5 --> T7["TASK-11-07<br/>18 TPS Simulation &<br/>GameSession Composition"]
    V9 --> T7
```

### 3.1 Third-Review Remediation Flow

```mermaid
flowchart TD
    R["REVIEW-Task-11-05.md<br/>HIGH-1, HIGH-2,<br/>MEDIUM-1..4, LOW-1..5"]
    R --> S1["TASK-11-05-01<br/>0x23 identity header<br/>(sex / figure / level)"]
    S1 --> S2["TASK-11-05-02<br/>0x23 tail<br/>(attrs / flags / money candidate)"]
    S2 --> S3["TASK-11-05-03<br/>0x23 strings<br/>(stall / name / secondary)"]
    S3 --> S4["TASK-11-05-04<br/>0x23 login position"]
    S4 --> S5["TASK-11-05-05<br/>0x25 flag trio"]
    S5 --> S6["TASK-11-05-06<br/>cmd 8 side effects"]
    S6 --> S7["TASK-11-05-07<br/>LOW batch"]
```

> Tasks `01`–`03` share the same `S2cPlayerNormalSync` struct migration; `04`–`07` are independent and
> may be reordered after that pass. All seven must land before Task-11-06 consumes the corrected
> `sex`/`figure`/`title`/`stall_name`/`secondary_name` fields.

---

## 4. Technical Risk Matrix & Mitigations

| Risk ID | Risk Description | Severity | Mitigation Strategy (Grounded in `RE-FINDINGS.md`) |
| :---: | :--- | :---: | :--- |
| **R-11-01** | Double-ticking an entity when `MoveOneStep` crosses a region boundary during `KSubWorld::Activate` (entity moves from `m_Region[0]` into `m_Region[1]` before `m_Region[1]` is ticked). | **High** | Replicate Kingsoft's `m_LastActiveTime` guard (`KNpc::Activate` at `VA 0x0049c690`, offset `+0x3918`): stamp `entity.last_active_tick = Some(current_tick)` before stepping and skip entities already stamped for `current_tick`. |
| **R-11-02** | Stale entity indices or dangling references when `0x29` (`S2C_NpcRemoveSync`) despawns an NPC while targeted or referenced by a region list. | **High** | Use `slotmap::SlotMap<EntityKey, WorldEntity>` generational keys + atomic unlinking from `KRegion` cell occupancy (`DecNpcRef`) and entity lists inside `WorldState::remove_entity`. |
| **R-11-03** | Coordinate desynchronization caused by legacy `PackedNpcPosition` misinterpreting 24-bit `(mps_x, mps_y)` as `(map_x, off_x, map_y)`. | **Critical** | Fix `PackedNpcPosition` in `crates/jx2-protocol/src/npc.rs` per `SO2GameSvrD` (`VA 0x006493ac`) and `z_unpacked.exe` (`VA 0x004e3122`), and verify with cross-binary bit-exact roundtrip tests in `Task-11-04`. |
| **R-11-04** | Protocol desynchronization from legacy opcode misnomers (`0x22` CurPlayerSync, `0x25` variable 200+, `0x29` SysMsgSync, `0x2a` PlayerDeathSync 6B). | **Critical** | Overhaul `S2cOpcode` table in `crates/jx2-protocol` in dedicated `Task-11-04` matching `z_unpacked.exe` client registration table (`VA 0x004e181a`), fixing all protocol unit tests before world simulation is wired. |
| **R-11-05** | Unknown NPC delta sync (`0x25` or `0x6d`) arriving before full spawn (`0x24`), leaving ghost/invisible entities. | **High** | Queue rate-limited **C2S `0x26` sub-opcode 0, 6 bytes `[0x26, 0x00, dw_id]`** per `VA 0x00507c90`, with the 254-entity cap and per-ID cooldown in `Task-11-05`. **Do not** use `0x31` (reserved for `CleanEnhance2Room`). |
| **R-11-06** | Incomplete object/missile opcode handling causing unhandled packet framing stalls. | **Medium** | Track `0x2b..=0x2f` with `// TODO(FEAT-12-OBJECTS-MISSILES)` and mark parsers `Unsupported`/`RawUnknown`; fix their framing names/lengths now. |
| **R-11-07** | Two sources of truth failure between `jx2-world`, `jx2-render::coords`, and `jx2-app::game_loop`. | **Critical** | Ingest canonical coordinate types directly from `jx2_render::coords`; use `jx2_app::GameLoop` as the sole timing accumulator via `GameSession`. |
| **R-11-08** | `npcs.txt` schema/source regression: 103-column assumption, legend rows parsed as data, mixed TCVN3/GBK decoded incorrectly. | **Critical** | Task-11-01 parses the shipped 53/54-column KTabFile with the 7-row legend block, per-column TCVN3/GBK decoding, and `settings_c.pak` → `settings.pak` precedence. |
| **R-11-09** | `0x24`/`0x40`/`0x6d`/`0x7e` partial field maps silently inventing unverified semantics or dropping real spawn fields (`camp`, `state_byte`, `tong_name`/`tong_title`/`stall_name`, `+0x27..+0x3a` equipment, `0x7e` `life_percent`/`dir`). | **High** | Decode all binary-verified fields (`S2cNpcNormalSync`, `NpcNormalEquipRaw`, `S2cNpcMedSync`, `NpcMinFlags`), enforce bit-20 consistency in `0x6d`, and track only genuinely unmapped bytes in `TODO(FEAT-11-05A..I)`. |
| **R-11-10** | `0x26`/`0x27` semantics invented from the wrong dispatch tables (`0x27 cmd_state 0x17` out of range, `0x25` walk gate read as `do_stand` instead of `do_none`, `0x27` `+0x01` treated as a length header, `INITIAL_DOING_TABLE[27] = 30` out of `NpcDoing` range). | **High** | Re-derive every command/secondary state from the client dispatch tables (`0x0049d170` + `0x0049eb70`, `0x0049ebd0`/`0x0049ee20`, `0x00422660`) and the server packers; keep unresolved states counted instead of synthesized (`TODO(FEAT-11-05G/H/I)`). |
| **R-11-11** | Third-review `0x23` field-map drift (packed sex/series instead of `sex`/`figure`/`level`; attributes mislabelled as money; stall/secondary strings mislabelled as title/nick; login position never applied) propagates to every downstream UI/stat consumer. | **High** | Land `Task-11-05-01..04` as one `S2cPlayerNormalSync` migration; keep the `+0xf0..+0xf9` block labelled a **money candidate** (U-6) and the `0x24` `+0x18` slot unresolved (U-4). |

---

## 5. Known Unknowns / Deferred Work

These are tracked as code TODOs (see [`RE-FINDINGS.md`](RE-FINDINGS.md) §9) and must not be guessed:

- `TODO(FEAT-11-01A/B/C)` — `update_c.pak` hex `npcs.txt`, unparsed template columns, run/jump/stature/frame fallbacks.
- ~~`TODO(FEAT-11-02A)`~~ — **Resolved 2026-11-09:** `0x22` `region_id` is the packed `RegionId` (`LoadMap` `VA 0x005541F0`); covered by Task-11-02 AC-12.
- `TODO(FEAT-11-04A)` — `0x21`/`0x39` sub-commands `0..=13` / `0x48` (`Fixed(5)`) / `0x55` (`Fixed(25)`) / `0x60..=0x69` (`0x67 -> Unverified0x67`) residual opcode audit (`0x20` `SyncTime`, `0x28` `u32` len + `msg_type`, `0x31` `u32` len resolved 2026-11-10).
- `TODO(FEAT-11-04B)` — `0x23` fields `+0x15..+0x1f` (`u16` stat names) and `+0x1f`/`+0x27` 32-bit meanings (inferred max life/mana); `+0x3f`/`+0x43` are now known to be attribute payloads whose semantics are **U-1** (`Task-11-05-02`). The layout itself is aligned with `FUN_004e2a90` (corrected 2026-11-11).
- `TODO(FEAT-11-05A)` — `0x24` `NpcNormalEquipRaw` ID-to-paperdoll slot mapping & remaining `stats_3d_41` / `aux_*` semantics in FEAT-14/16 (`camp`, `state_byte`, `command_params`, `tong_name`, `tong_title`, `stall_name`, `+0x27..+0x3a` equip fields now decoded 2026-11-10).
- `TODO(FEAT-11-05B)` — `0x40` `+0x11..+0x18` state flags.
- `TODO(FEAT-11-05C)` — `0x7e` `related_id`/aux field semantics.
- `TODO(FEAT-11-05D)` — `0x6d` `camp_raw`/`value3` attribute targets, `0x25` sit/stand command `8`/`0xd` polarity and `doing_hint == 1` (`0x4abb70`) application, `0x2a`/cmd-8 attribute `0xc2` and `+0xf0` effects, plus the 18-tick cooldown approximation.
- `TODO(FEAT-11-05E)` — `0x23` absolute life -> percent conversion relies on the inferred `+0x1f` maximum (U-3); confirm against the server packer in FEAT-14.
- `TODO(FEAT-11-05-14)` — `0x23` login position: the client's `FUN_0050f6f0` positions on **both** branches (teleport `FUN_0050f2e0` when `method == [npc+0x4c]`; walk `0x50f805` otherwise) and both set entity flag `0x1000000` + call `FUN_0049d170(npc, 0xd, …)` (the walk branch also sets `0x800000` and binds `KNpc+0x50/+0x4c/+0x58`); U-2 owns the first-login probe. The shipped Rust teleports unconditionally and does not model these side effects.
- `TODO(FEAT-11-05F)` — direct `0x26`/`0x60`/`0x61` `Run` sync and the `0x25` cached-last-position `SetMpsPos(...,1)` fast path (no observable position difference).
- `TODO(FEAT-11-05G)` — `0x26` command 4 (target selection) parameter roles, `+0x17`/`+0x1b` semantics for ids other than `3`/`0x19`, and the remaining unmodelled ids (the numeric `NpcCommandKind` table was remapped to the verified dispatcher ids on 2026-11-10). Cmd `2` maps to `Walk` in our FSM even though the client handler ends in `Stand` + separate pathfinding; tracked with `TODO(FEAT-11-06A)`.
- `TODO(FEAT-11-05H)` — `0x27` secondary states `1..=0x14` beyond `9` (face-source) and `0x0e` (forced move), plus `GetDirIndex` argument order / `param3` role.
- `TODO(FEAT-11-05I)` — `0x24` `command_params` -> movement/skill dispatch (the `state_byte` -> command id -> `NpcDoing` mapping is now implemented; `INITIAL_DOING_TABLE[27] = 30` maps to `SetDoing(27)`).
- **Open unknowns (U-1..U-9, `2026-11-11`)** — U-1..U-6 from the third review
  (owned by `Task-11-05-02/04/06/07`), U-7 from the `Task-11-05-03` fix review (owned by
  `Task-11-05-12`), U-8 from the `Task-11-05-05` fix review (bounded by `Task-11-05-15`, deferred to planned `Task-11-06`), and
  U-9 from the second `Task-11-05-05` fix-review pass (deferred by `Task-11-05-17` to `Task-11-06`):
  - **U-1** — attribute 2/3 semantics on the `player+0x200` container (`Task-11-05-02` remapped the
    fields to raw `attr_2_payload`/`attr_3_payload` on 2026-11-11; the semantics probe is still open).
  - **U-2** — `[npc+0x4c] == method` gate / first-login applier for the `0x23` login position
    (`Task-11-05-14` L-1/L-4; probe `FUN_00494f90` `+0x4c` init and whether the fresh player
    teleports or walks). The reviewed position fix intentionally applies unconditionally.
  - **U-3** — absolute-vs-percent attr 2 / attr 1 life model (`Task-11-05-07`).
  - **U-4** — `0x24` `+0x18` figure id vs five-element series (`Task-11-05-07`).
  - **U-5** — `FUN_004aa8a0` / `FUN_004aa660(npc,4,-1)` cmd-8 helpers (`Task-11-05-06`).
  - **U-6** — whether `+0xf0..+0xf9` (`player+0x65f0`) is the money block (`Task-11-05-02` mirrored
    it as `MoneyCandidate` only on 2026-11-11; the `FUN_005a6d50` probe is still open).
  - **U-7 (new, `Task-11-05-03` fix review `2026-11-11`) — does the client render `KNpc+0x2ac`
    (the secondary-name slot filled by `0x23` `+0xcc` and `0x24` `+0xcb`), and where?** Owned by
    planned `Task-11-06` (`TODO(FEAT-11-06A)`): the completed `Task-11-05-12` probe found no sampled
    reader. Trace the remaining renderer-side readers and identify a consumer or explicitly reassign
    U-7 to a named open downstream task. No draw claim is established.
  - **U-8 (new, `Task-11-05-05` fix review `2026-11-11`) — what do `0x25` `flags1` bit 3,
    `KPlayer+0x668c` bit `0x4`, and the `KNpcRes(+0xe64)` constant `0x3a60102` mean?** Deferred to planned
    `Task-11-06` (`TODO(FEAT-11-06A)`); Task-11-05-15 provides packet diagnostics only. The equivalent `0x6d` bit28 reporting gap is Task-11-05-18. Evidence: the client applies the bit only for player entities
    (`npc+0xf0 & 0x200`, `VA 0x004e4f3a..0x004e4ff0`) and Rust drops it. Probe the `FUN_00422b70(npc,4)`
    readers and `FUN_0054f780`/`FUN_00550000`; do not guess a field name.
  - **U-9 (new, `Task-11-05-05` second fix-review pass `2026-11-11`) — what consumes `KNpc+0xf8`?**
    Deferred to planned `Task-11-06` (`TODO(FEAT-11-06A)`): the `0x25` handler stores only the 4-bit `mode_val` nibble there
    (`VA 0x004e4918`), and the only observed readers are the three WORD loads in the comparison helper
    `VA 0x004ae240..0x004ae26f` (guarded fallback: "same non-zero mode"). **Correction `2026-11-12`:** the enclosing function starts at `0x004ae130`, has other true-return paths, and gates this fallback through `FUN_004ae2b0`. Probe its caller chain and
    name the behaviour before any consumer is claimed; do not model the comparison in `sync.rs`.
- **Mount rider/seat anchor (observed `2026-11-12`, `TASK-11-06-02`)** — no real mount
  mesh exposes `s_rider`/`Bone01`; every horse mesh (`RD_HORSE_*`, `zuoji-*`, `ma_0*`)
  reports an empty socket list, so `PaperdollCharacter::update` anchors character parts at
  the paperdoll root. `PlayerMountComposition::rider_anchor_is_root` reports the fallback.
  Owner: planned `TASK-11-06-08` (AC-7, `TODO(FEAT-11-06-08)`); do not claim correct rider
  placement until a seat/bone anchor is derived.
- `TODO(FEAT-13-BUFFS)` — buff/aura container and the cmd-8 purge ranges `0x96..0x9a` / `0x9b..0xa3` (`Task-11-05-06`); consume `DEATH_PURGE_BUFF_ID_RANGES` in FEAT-13.
- `KNpc +0x294..+0x2ac` gap (`Task-11-05-11`, `2026-11-11`) — 24 bytes with no verified writer between the tong-title block and the `+0x2ac` secondary-name slot; the paperdoll block starts at `+0x2cc`. Keep as an explicit unknown; FEAT-14/16 must not read it as `m_HelmType`.
- `TODO(FEAT-11-06-ANIM)` / `TODO(FEAT-11-06A/B)` — missing `LogicalAction` clips, template-derived frame counts (cmd `5/6/7/9/14` currently use 18), pet-master resolution, peace-mode source, and consumption of the mirrored `mode_val`/`doing_hint`/`aux_33dc`/command/skill fields.
- `TODO(FEAT-12-OBJECTS-MISSILES)` — `0x2b..0x2f` object/missile codecs.
- `TODO(FEAT-14-EQUIP)` — equipment raw → paperdoll slot mapping.

### 2.15 Task-11-06-02 Implementation Review (2026-11-12)

Changes required; [review evidence and triage](REVIEW-Task-11-06-02.md).

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-17](Task-11-06-17.md) | M1 / Medium | Reject unresolved required player parts | 2.0h | [x] Completed |
| [TASK-11-06-18](Task-11-06-18.md) | M2 / Medium | Reject non-finite player geometry | 2.0h | [x] Completed |

Order: 17 -> 18 -> re-review 02 -> 03. Both edit the player builder/error/tests.
D1/D2 comments/documentation Fixed in-review.

**Update `2026-11-12`:** both remediation tasks are implemented. 17 adds
`PlayerVisualError::UnresolvedPart` + `require_part` (head/body/leg always, mount
when mounted, weapon sides optional); 18 adds the shared `visual_validation`
module (mesh, pose, socket and transform scans) used by the player builder and,
unchanged in message/order, by the normal-NPC boundary. Target 7/7,
`jx2-world` 89/89, workspace exit 0, clippy `-D warnings` and scoped fmt clean.
Current totals: 43/33/1/9; 02 awaits re-review; all original unknown owners
remain unchanged. Earlier dated implementation counts and verification results are historical.

### 2.16 Task-11-06-17/18 Fix Review (2026-11-12)

c744d43 accepted for M1/M2; 17/18 closed after review. [Joint review/triage](REVIEW-Task-11-06-02.md#fix-review---2026-11-12).

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-19](Task-11-06-19.md) | R1 / Medium | Reject unusable player animation timing | 2.0h | [x] Completed |

Order: 19 -> re-review 02 -> 03. Parent 02 remains in progress.

**Update `2026-11-12`:** 19 is implemented. `PlayerVisualError::InvalidAnimationTiming`
and `require_usable_clip` gate the body animation (shared by head/body/leg) and the
mount animation at their load sites, rejecting a selected clip with no frames or a
non-positive/non-finite interval or duration; static weapons stay legitimate and the
normal-NPC boundary is untouched. Target 8/8, `jx2-world` 90/90, workspace exit 0,
clippy `-D warnings` and scoped fmt clean. Current totals: 44/34/1/9. Prior dated
totals are historical. No original unknown ownership changes.

### 2.17 Task-11-06-19 Final Fix Review (2026-11-12)

Accepted b84aada; 19 and parent 02 closed. [Evidence and triage](Task-11-06-19.md#fix-review---2026-11-12).
Original reproduction now rejects invalid timing; 8/8 player and 8/8 NPC resource
tests, workspace, world clippy/fmt pass. No new behavior findings or tasks; D4
wording Fixed in-review. Current FEAT-11 totals: 44/35/0/9. Next planned child 03
requires approval; existing downstream unknown owners unchanged. Earlier dated
counts/verdicts remain historical.

### 2.18 Task-11-06-03 Implementation Review (2026-11-12)

Reviewed 9739ffd: changes required for acceptance evidence. Full finding triage
and binary corrections are in the [existing task log](Task-11-06-03.md#implementation-review---2026-11-12).
No new review-result document was created.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-20](Task-11-06-20.md) | M1 / Medium | Independent animation metadata expectations | 2.0h | [x] Completed - fix reviewed |
| [TASK-11-06-21](Task-11-06-21.md) | L1-L3 / Low batch | Playback and mount assertion coverage | 2.0h | [x] Completed - fix reviewed |

Order: 20 -> 21 -> re-review 03 -> 04. No new runtime behavior defect confirmed;
resource-transition loading remains owned by 08. Evidence comments and wiring
inventory were Fixed in-review. Target 4/4 and world+render clippy pass; workspace
renderer text target exits abnormally (isolated rerun 9/9), renderer fmt retains
baseline drift. Current FEAT-11 totals: **46/36/0/10**; project **161/108/1/52**.

**Update `2026-11-12` (20/21 implemented):** test-only fixes in
`world_visual_animation_tests` — independent wooden/player metadata constants
with a strict comparator (4x80/duration/speed/action wrong-variant controls),
full malformed-timing rejection, golden bone0 pose with head/body/leg
partition equality, wooden Stand<->Hurt switches and Walk-name sibling
isolation. Target 4/4, world 94/94, full workspace ok (no abnormal exit this
run), world clippy/fmt clean. Re-review of 03 pending before 04. Current
FEAT-11 totals: **46/38/0/8**; project **161/110/1/50**. Earlier dated totals
are historical.

### Task-11-06-22 Implementation Update (2026-11-12)

Reviewed 6616198: three Low residuals grouped in one batch — R1 unresolved
player/mount switches, R2 coincidentally equal mounted metadata, R3
zero-difference comparator. Full triage is in the [existing 21 log](Task-11-06-21.md#fix-review---2026-11-12);
the [22 task](Task-11-06-22.md) owns the implementation. No new runtime
defect; no production files change.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :---: | :--- |
| [TASK-11-06-22](Task-11-06-22.md) | R1-R3 / Low batch | Residual playback test assertions | 3.0h | [x] Completed - fix reviewed |

**Update `2026-11-12` (22 implemented):** test-only fixes — merged Stand+Walk
body/mount sets with resolved switches and restored same-mount no-op (R1);
controlled mount-interval overlay (160->80ms) proving seam swap failure (R2);
hardened `poses_equal`/`max_palette_diff` (empty/mismatch/non-finite reject,
`INFINITY` diff) plus dedicated negative-control test (R3). Target 5/5,
world 95/95, world clippy/fmt clean. Workspace hits the known tracked
Task-20-01 `terrain_tests` 0xc0000409 teardown crash (no jx2-render sources
touched). Re-review of 21/03 pending before 04. Current FEAT-11 totals:
**47/39/0/8**; project **162/111/1/50**. Earlier dated totals are historical.

### 2.19 Task-11-06-20/21 Fix Review (2026-11-12)

Reviewed 6616198: [20 accepted](Task-11-06-20.md#fix-review---2026-11-12);
[21 requires changes](Task-11-06-21.md#fix-review---2026-11-12). Metadata M1
is closed. Actual mounted-source interchange, successful player/mount clip
switches and the new missing/non-finite-palette comparison gap form one Low batch.

| Sub-Task | Findings | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-22](Task-11-06-22.md) | R1-R3 / Low batch | Residual playback test assertions | 3.0h | [x] Completed - fix reviewed |

Order: 22 -> re-review 21/03 -> 04. No new runtime behavior defect or binary
claim. Evidence/AC/status overclaims and stale current totals were Fixed
in-review; no review-result document. Target 4/4, world 94/94, workspace exit 0,
world clippy/fmt pass. Current FEAT-11 **47/38/0/9**; project **162/110/1/51**.

### 2.20 Task-11-06-22 Fix Review (2026-11-12)

Reviewed 1151399: changed-clip selection, metadata-source isolation and palette
comparison fixes accepted. One Low residual: same-mount no-restart is asserted
at time zero, so a hidden restart still passes all five tests. Full triage is
in the [existing 22 log](Task-11-06-22.md#fix-review---2026-11-12).

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-23](Task-11-06-23.md) | R4 / Low batch | Observe mount no-restart at nonzero elapsed time | 0.5h | [x] Completed - fix reviewed |

Order: 23 -> re-review 22/21/03 -> 04. Target 5/5, world 95/95, workspace
exit 0, world clippy/fmt pass. Source-swap negative control fails as intended;
restart-on-false regression still passes. Probes removed. No production code
change or new review-result document. Current FEAT-11 **48/39/0/9**; project
**163/111/1/51**. Earlier dated totals are historical.

**Update `2026-11-12` (23 implemented):** same-mount no-restart now observed
at 200ms elapsed with bit-for-bit pose hold and 300ms continuation with moved
pose; a throwaway restart-on-false simulation fails at the 200ms assertion
(got 0.0) and was removed. Target 5/5, world 95/95, world clippy/fmt clean.
Workspace green on a clean run; the intermittent tracked Task-20-01 teardown
crash appeared on other runs (no jx2-render sources touched). Re-review of
22/21/03 pending before 04. Current FEAT-11 totals: **48/40/0/8**; project
**163/112/1/50**. Earlier dated totals are historical.

### 2.21 Task-11-06-23 Final Fix Review (2026-11-12)

Accepted 47d48dc. Independently replayed the restart-on-false wrapper that
previously left every test green; it now fails at elapsed preservation
(`Some(0.0)` vs `Some(200.0)`). Healthy hold/pose/300ms continuation checks pass.
[Full final triage](Task-11-06-23.md#fix-review---2026-11-12).

23, 22, 21 and parent 03 accepted for their bounded library/test scopes; no new
findings or tasks. Stale statuses, ACs and current evidence were Fixed in-review.
Target 5/5, world 95/95, workspace exit 0, world clippy/fmt pass. Production
composition remains 08 and FSM duration integration remains 04. No new review
document or count movement: FEAT-11 **48/40/0/8**; project **163/112/1/50**.
Next planned child 04 requires the existing per-child approval before execution.

### 2.22 Task-11-06-04 Implementation Review (2026-11-12)

Reviewed `8e7d1ec`: changes required. [Existing task log and triage](Task-11-06-04.md#implementation-review---2026-11-12).
No new review-result document.

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-24](Task-11-06-24.md) | M1 / Medium | Preserve explicit initial-spawn command durations | 2.0h | [x] Completed |

Order: **24 -> re-review 04 -> 05**. Initial commands 8/10/11 receive 18 ticks
without metadata or 26 with the conflicting prepared fixture, instead of
54/65536/54. Six packet-seam probes fail; probes removed. Original duration
3/3 and network 39/39 pass; workspace exit 0, world clippy/fmt clean. AC-2/3/4
reopened; resolver comments and overclaimed documentation Fixed in-review.
Composition remains 08/11-07; legacy slot-scaling proof remains open in 04.
Current FEAT-11 **49/41/1/7**; project **164/113/2/49**.

### 2.23 Task-11-06-24 Fix (2026-11-12)

Implemented M1. `apply_npc_normal` now selects the initial-command budget by command id:
8/11 keep the literal `0x36` (54), 10 keeps the full-width `param_y` dword floored at one
tick, and every other command keeps the metadata-then-fallback precedence.
`npc_normal_initial_command_keeps_explicit_durations` covers fresh and duplicate spawns with
absent and conflicting prepared metadata, asserts `duration_fallbacks == 0` on explicit paths,
steps the 65536-tick stagger for 30 ticks and checks the one-tick zero floor.
Full initial-command side effects and legacy slot parity remain open (05/08, 04 §6.1).
Duration target 3/3, network 40/40, world 104/104, workspace exit 0, world clippy/fmt pass.
Current FEAT-11 **49/41/1/7**; project **164/113/2/49**.

### 2.24 Task-11-06-24 Fix Review (2026-11-12)

Reviewed `c318c3d`: original M1 runtime fix accepted; one Low test gap remains.
[Existing 24 log and triage](Task-11-06-24.md#fix-review---2026-11-12).

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-25](Task-11-06-25.md) | L1 / Low batch | Conflicting prepared Hurt/Death assertions | 1.0h | [x] Completed - fix reviewed |

Independent six-case replay passes; a test-local simulation overriding explicit
Hurt/Death with prepared metadata leaves the committed regression test green,
while independent prepared probes fail at 26 vs 65536/54. Probes removed.
Order: **25 -> re-review 24/04 -> 05**. No new runtime defect; no new review
report. Network 40/40, duration 3/3, workspace exit 0, world clippy/fmt pass.
04 AC-2 and 24 AC-1/2 retain the missing permanent coverage in 25; documentation
and comments corrected in-review. Slot-parity remains open in 04; composition
remains 08/11-07. FEAT-11 **50/41/1/8**; project **165/113/2/50**.

**Update `2026-11-12` (TASK-11-06-25 implemented test-only):**
`network_sync_tests::npc_normal_initial_command_keeps_explicit_durations` now also
prepares conflicting 1400ms (`26`-tick) `Death`/`Hurt` metadata and replays duplicate
`0x24` packets for commands 11/10 (full-width `65536` plus `30`-tick persistence,
zero-floor `1` plus one-tick completion, Death `0x36` plus `30`-tick pinning), all with
`duration_fallbacks == 0`. No production file changed. Test/clippy/fmt verification is
blocked in this session by Windows PTY capture unavailability; AC-4 and the final
24/04 re-review remain open pending a Linux/macOS run.

### 2.25 Task-11-06-25 Final Fix Review (2026-11-12)

Accepted the working-tree extension on base `7c2bddb`. [Existing 25 log and
triage](Task-11-06-25.md#fix-review---2026-11-12). Separate Hurt-only and
Death-only metadata-override simulations now fail the new assertions at
26 vs 65536/54; temporary target removed. Healthy network 40/40, duration
3/3, workspace exit 0, world clippy/fmt pass on Windows via the shell runner.
The earlier PTY blocker is superseded; no Linux/macOS-only requirement exists.

25/24 and parent 04 closed for their bounded library/test scopes; no new
findings/tasks or review-result document. Inherited slot-scaling parity
research transfers explicitly from 04 to existing open 09 AC-7, with code
TODOs and parent/index ownership updated. Composition remains 08/11-07.
Current FEAT-11 **50/43/0/7**; project **165/115/1/49**. Next planned child
05 requires the normal per-child approval; no implementation started.

### 2.26 Task-11-06-05 Implementation (2026-11-13)

Implemented the verified relation prefix on base `f620714`: `relation.rs`
(`BASE_RELATION_TABLE`, `base_relation_value`, `evaluate_verified_prefix`,
`RelationContext/Outcome`, `display_category_for_raw`) plus
`world_relation_tests` 3/3. U-9/mode and camp/master/peace/party/battlefield
stay `ConservativeUnknown` with `TODO(FEAT-11-06-05)`; no new tasks. Target
3/3, `jx2-world` 110/110, `cargo test --workspace` exit 0, world clippy/fmt
clean. Current FEAT-11 **50/44/0/6**; project **165/116/1/48**. Awaiting
review before 06; no implementation started beyond this child.

### 2.27 Task-11-06-05 Implementation Review (2026-11-13)

Reviewed `c21a3e7` on base `f620714`: **changes required.** The 256-entry base
table, orientation, invalid-kind `None`, self `0x2` and kind-6 `0x10`/`0x40`
returns are accepted. Two Medium findings remain in the claimed verified prefix:
the missing viewer `IsDoing(5/6)` early `0x1` return and the peace byte applied
before the kind gate / on pairs that bypass `0x00493edd`. One Low batch covers
raw-`8` provenance, over-specific names, the constant-false guard and dead test
code. L1e (module return inventory) and other documentation defects were fixed
in-review. [Full evidence and triage](REVIEW-Task-11-06-05.md).

| Sub-Task | Finding | Deliverable | Estimate | Status |
| :--- | :--- | :--- | :--- | :--- |
| [TASK-11-06-26](Task-11-06-26.md) | M1 / Medium | Viewer raw `m_Doing` 5/6 early return | 1.5h | [x] Completed - fix reviewed |
| [TASK-11-06-27](Task-11-06-27.md) | M2 / Medium | Peace byte removed from prefix; kind-6 precedence kept | 2.0h | [x] Completed - fix reviewed |
| [TASK-11-06-28](Task-11-06-28.md) | L1 / Low batch | Raw-value provenance, names, dead guard, raw `m_Doing` 5/6 verdict | 3.0h | [ ] In Progress - Task 31; build blocker 30 resolved |
| [TASK-11-06-29](Task-11-06-29.md) | High audit finding | Realign `NpcDoing` `5..=12`, `NpcCommand` `8..=11`, and FSM transitions | 4.0h | [x] Completed (awaiting re-review) |
| [TASK-11-06-30](Task-11-06-30.md) | M1 / Medium | Restore duration unit test after FSM rename | 1.0h | [x] Completed - fix reviewed |
| [TASK-11-06-31](Task-11-06-31.md) | L1 / Low batch | Finish condition-focused display category rename | 1.0h | [x] Completed - fix reviewed |

Order: **26 -> 27 -> 28 -> re-review 05 -> 06** (26/27 edit the same function;
28 renames the constants they touch). AC-2/AC-4/AC-5 of 05 are reopened; AC-1/AC-3
remain accepted. U-9/camp/master/peace must receive a named open owner in 28 or
05 stays open. No production caller is claimed. Current FEAT-11 **53/43/1/9**;
project **168/115/2/51**. No implementation started during review.

**Update `2026-11-13` (TASK-11-06-30):** test-only repair of
`table_shares_one_budget_per_logical_action` (five current Attack1 states,
`prepared_states() == 5`, `Hurt`/`Hurt2`/`Death`/`Corpse` negative asserts).
Target 1/1, `jx2-world` 111/111, workspace exit 0, world clippy/fmt clean;
stale-variant search 0 matches; no production change. Next: `TASK-11-06-31`
after user approval, then re-review 28/05.

**Update `2026-11-13` (TASK-11-06-26):** implemented `RAW_DOING_5`/`RAW_DOING_6`,
the viewer raw `m_Doing` `5`/`6` early `0x1` return before the peace/kind-6 gates
in `evaluate_verified_prefix`, doc updates with `TODO(FEAT-11-06-28)`, and
`viewer_doing_raw_5_or_6_returns_raw_1_before_kind6_gate` (verified to fail at
`0x40` vs `0x1` when the gate is removed). Target `4/4`, `jx2-world` 8 unit +
103 integration (`111` total), `cargo test --workspace` exit 0, world
clippy/fmt clean. Current FEAT-11 **53/44/1/8**; project **168/116/2/50**.
Next: `TASK-11-06-27` after user approval.

### 2.28 Task-11-06-26 Fix Review (2026-11-13)

Accepted `786b1fa` for M1; [evidence and triage](Task-11-06-26.md#fix-review--2026-11-13)
are in the existing task log. Canonical binary confirms the viewer raw 5/6
gate and precedence. Removing the gate or either arm independently fails the
committed test; restored target 4/4, world 111/111, workspace exit 0 (107
successful result groups), world clippy/fmt clean. D1 stale peace-remediation
wording Fixed in-review. No new findings/tasks or count change.
Existing M2 and L1 remain in 27/28; parent 05 stays in progress. Order:
27 -> 28 -> re-review 05 -> 06. Library wiring still belongs to 07; raw-state
naming research remains 28. FEAT-11 **53/44/1/8**; project **168/116/2/50**.

**Update `2026-11-13` (TASK-11-06-27):** removed peace consumption from
`evaluate_verified_prefix` (`ctx` -> `_ctx`) in `relation.rs`, updated the four
doc blocks for the conditional `0x00493edd` peace block, fixed the bug-locking
peace assertion in `relation_branches_preserve_verified_values`, and added
`peace_bytes_do_not_override_kind6_gate_or_fabricate_neutral` (negative
self-check fails at `Raw(1)` vs `Raw(64)` / `ConservativeUnknown` if the
peace block is re-inserted). Target `5/5`, `jx2-world` 8 unit + 104 integration
(`112` total), `cargo test --workspace` exit 0 (107 test result groups), world
clippy/fmt clean. Current FEAT-11 **53/45/1/7**; project **168/117/2/49**.
Next: `TASK-11-06-28` after user approval.

### 2.29 Task-11-06-27 Fix Review (2026-11-13)

Accepted `a707b71` for M2; [evidence and triage](Task-11-06-27.md#fix-review--2026-11-13)
are in the existing task log. Canonical binary confirms kind-6 precedence and
conditional peace-block entry. Three restored-peace mutations fail the
committed regression; restored relation 5/5, world 112/112, world clippy/fmt
clean. Workspace stopped at the existing Task-20-01 `terrain_tests` teardown
crash (`0xC0000409`, after its passing result); no all-workspace success claim.
No new findings/tasks or count change. Existing Low issues stay in 28;
parent 05 and its unknowns stay open. Order: 28 -> re-review 05 -> 06,
after user approval. FEAT-11 **53/45/1/7**; project **168/117/2/49**.

**Update `2026-11-13` (TASK-11-06-28):** completed Steps A–G across `relation.rs`,
`lib.rs`, `world_relation_tests.rs`, and `RE-FINDINGS.md` §9.3: applied the six
§3.1 renames + condition-based docs; removed `RELATION_RAW_OTHER_4`/`8`,
`RelationDisplay::HostileBase` (+ `8 =>`), `mode_val_has_no_relation_consumer`
(+ `mode_guard_is_explicit`), and `dialoger_target` / `let _ = (...)`; added
the Step G RE verdict confirming raw `m_Doing` `5`/`6` are Death / corpse-or-revive
(`cmd 8`/`9`, paint action `0xa` = `死亡` at `0.0f`/`1.0f`, server `0x25` `flags1`
bit 4 and `0x6d` bit 15 clear iff `5`/`6`); replaced all 4 `TODO(FEAT-11-06-28)`
anchors referencing `TODO(FEAT-11-06-05)`; left `fsm.rs` untouched and logged the
new `HIGH` `fsm.rs` `NpcDoing`/`NpcCommand` audit finding for `TASK-11-06-05`
re-review. Relation `5/5`, `jx2-world` `7` unit + `104` integration (`111` total),
`cargo test --workspace` exit `0` (`107` test result groups), world clippy/fmt
clean, zero `crates` grep leftovers. Current FEAT-11 **53/46/1/6**; project
**168/118/2/48**. Next: `TASK-11-06-05` re-review after user approval.

**Update `2026-11-13` (TASK-11-06-29):** remediated the `HIGH` `fsm.rs`
`NpcDoing`/`NpcCommand` audit finding opened during `TASK-11-06-28` Step G
(under `TASK-11-06-05` parent triage): re-verified `SendCommand` (`0x0049ebd0`),
`CanChangeDoing` (`0x0049ee20..0x0049ee75`), `OnDoing` (`0x008733f8`), and
`KNpc::Paint` (`0x004a2574`) in `z_unpacked.exe`; realigned `NpcDoing` `5..=12`
(`Death`, `Corpse`, `Attack`, `Cast`, `Hurt`, `Knockdown`, `GetUp`, `Hurt2`),
`NpcCommand` (`Death/Corpse/Cast/Knockdown`), and `jx2_protocol::NpcCommandKind`
(`8..=11`); aligned `can_change_doing` and `step_entity_fsm` (`Death`/`Corpse`
terminal, `Knockdown -> GetUp (0x1b = 27 ticks) -> Stand`), `sync.rs` alive/cmd
handlers, `visual_action.rs` (`5..=12` promoted to `MappingAssurance::Verified`),
`action_duration.rs`, `RE-FINDINGS.md` §7.1.1/§9.3, and all protocol/world tests.
`jx2-world` `111/111` (`7` unit + `104` integration), `cargo test --workspace`
`107` groups / `995` passed / `0` failed, scoped fmt & clippy `-D warnings`
clean on `jx2-protocol` + `jx2-world`. Current FEAT-11 **54/47/1/6**; project
**169/119/2/48**. Next: `TASK-11-06-05` re-review after user approval.

### 2.30 Task-11-06-28 Fix Review (2026-11-13)

See [Task 28's dated verdict](Task-11-06-28.md#fix-review--2026-11-13) and [finding triage](REVIEW-Task-11-06-28.md#mandatory-triage). New Medium Task 30 fixes a Task 29 follow-on regression: stale enum variants prevent world/workspace tests and all-target clippy from compiling. New Low batch Task 31 completes the omitted display category rename. Tasks 28/29 are reopened; documentation/comment-only errors were fixed in-review. Relation tests pass 5/5; world fmt passes. Production relation wiring stays in Task 07 and parent relation unknowns stay in Task 05. Execute **30 -> 31 -> re-review 28/05**, with approval between implementations. Current totals: FEAT-11 **56/45/3/8**; project **171/117/4/50**. Earlier dated totals are historical.

**Task-11-06-30 fix review (2026-11-13):** accepted `da3192b` for the test-only scope; [dated evidence and triage](Task-11-06-30.md#fix-review---2026-11-13). Target 1/1, world 111/111, stale-variant search no matches, world all-target clippy and scoped fmt pass. First workspace run crashed after `map_render_integration` reported success (`0xc0000409`); isolated target and full workspace rerun pass. Existing Task-20-01 owns the intermittent graphics-exit symptom; common root cause was not re-established. DoD/library-caller wording fixed in-review. No new tasks; Task 31 still owns the remaining three-occurrence display rename, then re-review 28/05. Task 29's build blocker is cleared; broader re-review remains pending. Counts unchanged: FEAT-11 **56/46/3/7**, project **171/118/4/49**.

**Update `2026-11-13` (TASK-11-06-31):** renamed the three remaining occurrences of `Doing5Or6Neutralized` -> `Kind6TargetDoing5Or6` in `relation.rs` (variant + `display_category_for_raw` arm, removing `TODO(FEAT-11-06-31)`) and `world_relation_tests.rs` (`relation_branches_preserve_verified_values`). No raw constants, branches, `RelationContext`, or `fsm.rs` changed. `git grep` 0 matches; `world_relation_tests` 5/5; `jx2-world` 111/111; `clippy` 0 warnings; `fmt` clean; `cargo test --workspace` exit 0 (`107` groups / `995 passed` / `0 failed`). Next: re-review 28/05 (and broader 29 review) after user approval. Counts: FEAT-11 **56/47/3/6**, project **171/119/4/48**.

**Task-11-06-31 fix review (2026-11-13):** accepted `e7fef53` for the rename-only scope; [evidence and triage](Task-11-06-31.md#fix-review---2026-11-13). Old name/Task 31 TODO absent in crates; canonical binary gate and other raw-0x10 sites re-disassembled. World 111/111 (relation 5/5), workspace 995/995 across 107 groups, world clippy and scoped fmt pass. Stale source comment and section heading fixed in-review. No new tasks. Original L1 remediated; parent 28/05 and broader 29 reviews remain separate. Counts unchanged: FEAT-11 **56/47/3/6**, project **171/119/4/48**.

**Update `2026-11-13` (TASK-11-06-29 AC-6 closure):** re-verified `z_unpacked.exe` (`CanChangeDoing`, `OnDoing` table/handlers, `KNpc::Paint`, `SendCommand(8)`, `SetDoing`); updated `RE-FINDINGS.md` §3.3/§7.1.1/§7.1.2/§9.3 with dated `TASK-11-06-29` corrections and resolution; cleaned residual stale comments in `sync.rs:702` and `network_sync_tests.rs`. `jx2-protocol` (`82`) + `jx2-world` (`111`) tests, clippy `-D warnings`, fmt `--check`, `git grep` stale check (0 hits), and `cargo test --workspace` (`107` groups, `995` passed, `0` failed, `3` ignored) all pass. Next: broader re-review of `29` / `28` / `05` after user approval. Counts: FEAT-11 **56/48/2/6**, project **171/120/3/48**.
