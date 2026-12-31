# Evidence: Book Skill Damage and Live Cast Observability

- **Artifacts** — `D:/Games/Volam/Client-2021-Offline-Original/data/shiina.pak` SHA-256 `d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b`. Decoded table sizes and digests appear below. Live test VM loose tables and scripts were read over its configured SSH connection. The canonical local `SO2GameSvrD_unpacked.bin` is 25,399,296 bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`.
- **Date** — 2026-12-31.
- **Confidence** — Observed for the data, server disassembly, existing log and offline probes at commit `e662fdfa7285cc562fd1e234f3b7830d22a2bed7`. Derived for the effect of the client defects on presentation and the attack request. The current report's authoritative damage outcome remains open.
- **Reproduce** — Use the read-only steps in §§1–4 and the retained probe linked in §3.
- **Used by** — [TASK-22-104A](../tasks/FEAT-22/Task-22-104A.md), [TASK-22-105](../tasks/FEAT-22/Task-22-105.md), [TASK-22-106](../tasks/FEAT-22/Task-22-106.md).

## 1. Installed and live test VM data

The installed profile selects `EopiVip.ini`. Its first archive is `shiina.pak`, and the install has no loose override for the three tables below. The live test VM's loose files returned identical digests. The local `Dev2021` server mirror has a separate loose-data profile, so use the live digests when diagnosing this incident.

| Relative path | Bytes | SHA-256 |
| --- | ---: | --- |
| `settings/skill/skills.txt` | 422,664 | `94b5ab4e29436ef7273d2122033179375ce53981c177088b86ae35da6103ee02` |
| `settings/item/book.txt` | 72,978 | `e77430be0f260c1dcf9c5095ffe741b23a3d9dd23aad8ed0c6ddd4a9feb80fd1` |
| `settings/skill/missles.txt` | 30,017 | `8aa5f98825468cd5eecf49164d1bb6a05fdc9d1e1bd2495974758e39de633360` |

| Skill IDs | Selected client script | Live loose script SHA-256 | Observation |
| --- | --- | --- | --- |
| `30235`, `992`, `1438` | `script.pak` `0x94e8a596` | `597f92d9939d7b75fc9b012a3c91a25329b05e17f98abdeca7a58fb652b8385d` | Same 1,012-byte dash script. `30235` has no missile and no life-damage attribute. |
| `993` | `update_c.pak` `0x8f2e171a` | `dd9722c0dfb3791f5b41894e1b4fc89a22533be6c9ce80cb725aef241a30ab1c` | Damaging follow-up for those three roots. `damage_life` is positive through levels 1–10. The row uses missile `105` and subskill `994`. |
| `994` | `update_c.pak` `0xd21923ab` | `ba6389b0eb7a954606b56e2b19794598c61d312228f819473e492be1844c899f` | Positive life-damage attributes through levels 1–10. `30235`, `993`, and `994` all cap at level 10 in the checked data. |
| `451` | `0x5ee0578b` | `0e753c362964e1362710a3b57b4e8311d57c6b0f92bea46c97c912cdb69edcdd` | Direct-damage root using missile `99`, `TargetType=2`, no following or next skill. Main book `(0,107,52)`, minimum character level 6, unrestricted route, gloves, eligible for both mouse slots. |
| `113` | `0x638ba186` | `095fda46ba8e9552bf1e3e72bafb3467a08e7c5b507dbeb6b9b693299a8f0206` | Route 11 damage control with a positive root and `NextSkillID=528`; sub-book `(0,112,107)` requires existing base level ≥10. |

Local census at this profile joined 227 keyed book rows to 209 unique positive skill IDs. All 209 exist in the skill table. Six grants are Type 20: `428 → 407`, `992 → 993`, `1438 → 993`, `30235 → 993`, plus `732` and `1032` with no following ID. Other direct-damage roots include `30237` (book `(0,107,30052)`, Route 12, staff) and `1883` (book `(0,112,236)`, Route 31). Of 21 Type 1 book grants with a positive missile ID, no next or following ID, and no client-only missile flag, 15 have `damage_life` or `damage_life_monster` in the root script. This census covers equipped-book grants, including secondary IDs. It establishes coverage of the data and the available control cases.

To repeat the census, decode the three table paths using `PakArchive::open` and the VFS or the existing `Client-2021-Offline/tools/pak_reader.py` `PakArchive.extract_by_path` reader for `shiina.pak`. Split raw rows on LF, then TAB. Index skills by numeric cell 0. Keep book rows with numeric cells 1–3 and at least 28 cells. Split book cell 7 on `;`, retain positive IDs, deduplicate, then join against the skills. Filter joined rows by `Type`, `MissleID`, `NextSkillID`, `FollowingSkillID`, and `MissleClientOnly`. Extract script IDs by their PAK hashes above and hash decoded bytes. On the configured test VM, run `sha256sum settings/skill/{skills,missles}.txt settings/item/book.txt` from the GameServer directory. Resolve `LvlSetScript` from column headers, normalize the path separators, and hash the matching loose file. The hashes describe files on disk. The server's authoritative behavior during the reported casts requires a live trace.

## 2. Where the damage can occur

`30235` is the movement cast. [Rush and follow-up evidence](rush-skill-type20-and-following-skill-chain.md#3-legacy-followingskillid-chain-contract-observed) establishes that the server enters `993` itself after the dash. Rechecking `SO2GameSvrD` at `0x5bedb2..0x5beecd` confirms the chain reads the following ID, packs the original cast level, and calls `DoAttack` directly at `0x5beeb1`. Reproduce with `objdump -D -M intel -b binary -m i386:x86-64 --adjust-vma=0x400000 --start-address=0x5bedb2 --stop-address=0x5beed2 SO2GameSvrD_unpacked.bin`.

For the initial root, `GameSession::admitted_cast_wire_target` preserves an in-range hostile `dwID`, `queue_cast_packet` creates `C2S 0x23`, and the host sends eligible packets after `SyncEnd`. `SO2GameSvrD` at `0x5bfecf..0x5c005b` checks the requested player skill level against its own enabled level, with exceptions for the current default attack and the permitted following skill. At `0x5b8d01..0x5b8d20` the zero command tail takes the ordinary cast path. The client must send one root cast and keep its presentation distinct from health. `WorldSyncHandler` applies authoritative target life percentages via `NpcPosMinSync` (`0x25`), `NpcMinSync` (`0x6d`), `NpcMedSync` (`0x7e`) and `NpcSyncWithoutPos` (`0x40`). `build_overhead` reads the resulting entity life percent. Client-side missile and follow-up effects alone cannot establish server damage.

## 3. Reproduced client defects

The scratch probe uses the current checkout, the installed `DiskFirst` archive order from `EopiVip.ini`, the real Main Book templates and an encoded S2C item sync. It supplies synthetic NPC/server position packets locally. Run `cargo test --offline --manifest-path <probe>/Cargo.toml --test incident incident_ -- --nocapture` with the [probe fixture](file:///C:/Users/Thanh/.gemini/antigravity/brain/79c62398-41fb-480e-acae-3768ff0a7a4c/scratch/book-cast-probe/tests/incident.rs). Both tests assert the observed baseline behavior. The separate tests in the repository still pass with `cargo test -p jx2-app --test equipped_book_skills_tests --test combat_cast_stages_tests --test combat_input_routing_tests --locked` (29 passed).

**Rush stopped by a position correction.** An eligible book-only level-6 `30235` cast at a stationary hostile 360 MPS away queues the root. With a same-position `0x25` and `flag_bit30=false` the actor advances 300 MPS and starts `993` on tick 3. With `flag_bit30=true` the actor advances 0 MPS and starts `993` on tick 54. `WorldSyncHandler::snap_position` calls `WorldState::halt_local_movement`. Its catch-all clears `rush` while leaving an unreleased `Attack` cast alive, so `step_rush_tick` stops and the ordinary frame deadline controls release. The legacy `0x25` position correction at `0x004e4e04..0x004e4e9d` calls `0x0050f2e0` with zero for the optional command, and its successful path at `0x0050f5fc..0x0050f63c` updates position-related state without issuing that command. The legacy rush tick uses the actor's current coordinates for movement and arrival checks at `0x0059c80f..0x0059c8f1`. The local probe has no GameServer and its NPC HP remains 100 in both runs. This defect establishes a delayed local follow-up and movement discrepancy.

**Left click borrows the right-slot level.** On a level-6 main-book grant of direct-damage `451`, bind level 2 on the left and level 5 on the right. Both left and right attacks queue `EntityId(8193)` at level 5. Reverse the bindings and both attacks queue level 2. `GameSession::handle_combat_action` discards the selected tuple's level, then `resolve_skill_level_and_range` searches right before left by ID. This affects any skill permitted in both slots. `30235` has `CastInLeftKey=0`, so this defect concerns the broader book-skill audit. Legacy core operation 2 selects the left or the right slot with `param2` and passes its level to `SetActiveSkill`, confirmed in the [left-click evidence](left-click-auto-attack-and-burst-time-gate.md) and `z_unpacked.exe 0x0040c649..0x0040c88b`.

## 4. Current incident and open verification

The existing installed log `logs/jx2-client.log` is 43,877 bytes, SHA-256 `6fdf20a6c9fbeaa2bb5607646c77d0853a8b53bcb74341e57d9d08d958868c70`. It shows `SyncEnd` at `04:06:51Z`, local `Attack` state and small or zero position corrections during the session. It was recorded at INFO. `ScreenHost::tick_world_simulation_and_outbound` writes `NpcCommandSync` metadata at DEBUG, before handing bytes to the transport, and `GameSession::trace_s2c_packet` DEBUG logs generally omit NPC IDs and HP. This log cannot attribute a particular click to `30235`, a given position correction to its rush, or a health change to a particular target. The earlier December 15 incident is historical evidence for [TASK-22-99A/B/C](rush-skill-type20-and-following-skill-chain.md), which are implemented in the current checkout.

- **U-22-104-1** — [TASK-22-104B](../tasks/FEAT-22/Task-22-104B.md) (after [TASK-22-104A](../tasks/FEAT-22/Task-22-104A.md) lands instrumentation) owns a live comparison of `30235`, a shared-chain peer, and the independent `451` control. Capture the selected level, target kind and `dwID` or ground coordinates, successful transport enqueue, target life before and after, and local rush or chain timing. If the request is correct and authoritative health stays unchanged, GameServer admission or collision remains to be localized. A local `Attack` state, visual hit effect, or the absence of a local attack echo is insufficient evidence of success or failure.

## 2026-12-31 TASK-22-106 chase fixture tick bound

The real `451` fixture granted effective mastery 6 without a learned-skill record. With the hostile NPC 700 MPS away, the 80-tick simulation ended after movement was queued but before the first attack. A 180-tick bound passed on the same fixture. Extending the simulation window preserves the prescribed target distance and uses the session's ordinary movement timing. The test stops at the first attack for successful chases and runs the full bound after book removal.

Reproduce with `cargo test -p jx2-app --test equipped_book_skills_tests book_mouse_cast_uses_invoking_slot_level`.

## Addendum (2026-12-31) — Live verification and retirement of `TASK-22-104B`

After `TASK-22-104A`, `TASK-22-105`, and `TASK-22-106` merged to `main` (`bf02fd8b`), the user confirmed in live play that book skill `30235` ("Hỗn Độn Trấn Nhạc Chưởng") works normally. `U-22-104-1` is closed as no longer reproducing, and the non-code live-playtest ticket `TASK-22-104B` has been retired and removed from `FEAT-22/INDEX.md`. Opt-in `jx2::combat_trace` logging from `TASK-22-104A` remains available if a live cast discrepancy recurs.
