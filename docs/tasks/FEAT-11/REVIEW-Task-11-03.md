# REVIEW REPORT — Task-11-03 (Character FSM, 64-Dir Stepping, `LogicalAction` Bridge)

> **Reviewer:** Saffron (Perch)
> **Date:** `2026-11-10`
> **Target:** `crates/jx2-world/src/fsm.rs`, `movement.rs`, `entity.rs`, `world.rs`, `tests/fsm_and_movement_tests.rs`
> **Binary of record:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
> (`SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, image base `0x00400000`)
> **Verdict:** `NOT READY` — 1 critical, 3 high, 3 medium findings. Test suite is green but 2 of 6 tests lock in incorrect behaviour.

---

## 0. What was verified as CORRECT

Confirmed bit-exact against the binary — no action needed:

| Item | Evidence |
| :--- | :--- |
| `DIR64_COS_Q10` / `DIR64_SIN_Q10` (all 64 entries) | Dumped from `VA 0x008F7AB0` / `0x008F79B0`; byte-identical to `movement.rs:14-27`. |
| 29-entry state dispatch table | `VA 0x008733f8` → `0x4a6010, 0x4a60f0, 0x4a6b60, …` matches `Task-11-03.md` §1 exactly. |
| `NpcDoing` discriminants `0..=28` | Match dispatch table index order. |
| cos→X, sin→Y step assignment | `0x4a5ae3` calls `0x45db70` (→ `ds:0x8f7bb4` = `g_DirCos`) → `[ebp-0x8]` → `[ecx+0x68]` (`m_OffX`); `0x4a5af9` calls `0x45db50` (→ `g_DirSin`) → `[ecx+0x6c]` (`m_OffY`). |
| Step magnitude `cos_q10 * speed` added raw to Q16.10 offsets | `0x4a5aeb: imul eax, [ebp+0xc]` then `0x4a5b67: add [ecx+0x68], eax`. No `/1024`. |
| Cell wrap at `0x8000` (32 MPS), region wrap at 16×32 | `0x4a5bff..0x4a5ca8` (`add/sub 0x8000`), `0x4a5cfe` (`add 0x10`), `0x4a5db0` (`add 0x20`). |
| `dir64_from_delta` compass convention (0=S, 16=W, 32=N, 48=E) | Matches `g_DirCos`/`g_DirSin` sign convention in `RE-FINDINGS.md` §7.2.1. |
| `from_u8` unknown → `Stand` | Allowed by spec §4.2. |

---

## 1. CRITICAL — `can_change_doing` inverts the Skill/Magic interrupt rule

**File:** `crates/jx2-world/src/fsm.rs:230-236`

```rust
if (current_doing == NpcDoing::Skill
    || current_doing == NpcDoing::Magic
    || current_doing == NpcDoing::SpecialSkill)
    && cur_frame < total_frames.max(1)
{
    return matches!(cmd, NpcCommand::KnockBack { .. });
}
```

**Binary truth** — `CanChangeDoing` `VA 0x0049ee20`, `this` in `ecx`, incoming command at `[ebp+0x8]`, return `1` = allowed / `0` = blocked:

```asm
49ee3f: cmp DWORD PTR [eax+0xfc],0x5   ; m_Doing == 5 (do_skill)?
49ee46: jne 0x49ee4e                   ; no -> check magic
49ee48: cmp DWORD PTR [ebp+0x8],0x9    ; incoming cmd == 9 (do_hurt)?
49ee4c: jne 0x49ee5d                   ; no -> RETURN 0 (blocked)
49ee4e: cmp DWORD PTR [ecx+0xfc],0x6   ; m_Doing == 6 (do_magic)?
49ee5b: jne 0x49ee64
49ee5d: xor eax,eax                    ; RETURN 0 (blocked)
49ee5f: jmp 0x49f452
49ee64: cmp DWORD PTR [ebp+0x8],0x8    ; cmd == 8 (do_sit)?
49ee68: je  0x49ee70                   ; -> RETURN 1
49ee6a: cmp DWORD PTR [ebp+0x8],0x9    ; cmd == 9 (do_hurt)?
49ee6e: jne 0x49ee7a
49ee70: mov eax,0x1                    ; RETURN 1 (allowed)
```

Decoded truth table:

| `m_Doing` | Allowed incoming commands |
| :--- | :--- |
| `5` (`Skill`) | **only `9` (`Hurt`)** — everything else blocked |
| `6` (`Magic`) | **none** — all commands blocked |

The implementation has this **exactly backwards**: it blocks `Hurt` during `Skill`/`Magic` and permits `KnockBack`. Consequences in game:

- A skill cast can never be interrupted by damage (client interrupts it).
- A skill cast can be interrupted by knockback (client cannot).
- `Magic` is currently interruptible by knockback, client has it fully locked.

**Fix:** replace the branch with the binary's rule. Do not carry `SpecialSkill` (13) into it — `13` is not tested at `0x49ee3f`/`0x49ee54`; it falls through to the later `0x49ee7a` path.

**Also note:** the doc claim in `Task-11-03.md` §4 ("`Hurt` interrupts any state EXCEPT active `Skill`/`Magic`", "Protected from `Hurt`") is itself wrong and is the source of the bug. Correct `RE-FINDINGS.md` §7.1.1 rows `5` and `6` at the same time, otherwise the next agent reintroduces it.

---

## 2. HIGH — `to_logical_action` is asserted, not derived; 4 states provably wrong

**File:** `crates/jx2-world/src/fsm.rs:106-133`

`Task-11-03.md` cites `KNpc::Paint` at `VA 0x004a2574` as the source of the mapping. That address is **not** a `LogicalAction` table — it is the 29-entry **paint-handler table**. Each handler sets its own action constant at `[ebp-0x88]`. Dumped handler table:

| `m_Doing` | Handler |
| :---: | :--- |
| `7` attack | `0x004a1827` |
| `8` sit | `0x004a1827` |
| `20` revive | `0x004a1567` |
| `22` movepos | `0x004a1567` |
| `18` manyattack | `0x004a21c0` |
| `26` none2 | `0x004a21c0` |
| `19` jumpattack | `0x004a20e0` |
| `25` special4 | `0x004a2139` |
| `13` specialskill | `0x004a1697` |
| `27` runattackmagic | `0x004a1697` |
| `23` knockback | `0x004a15fc` |
| `24` drag | `0x004a15fc` |

Divergences against the implementation:

| State | Implementation | Binary handler sharing | Consequence |
| :--- | :--- | :--- | :--- |
| `Sit` (8) | `NormalStand` (`fsm.rs:125`) | **same handler as `Attack` (7)** → `0x4a1827` | Sitting renders as idle stand instead of the attack/sit clip. Contradicts `RE-FINDINGS.md` §7.1.2, which the task itself cites. |
| `MovePos` (22) | `Run` (`fsm.rs:130`) | **same handler as `Revive` (20)** → `0x4a1567` | Forced reposition plays a run cycle instead of the get-up/move clip. |
| `JumpAttack` (19) | `CritAttack` (`fsm.rs:124`) | distinct handler `0x4a20e0` | Lumped with `Special1..4`; wrong clip. |
| `Special4` (25) | `CritAttack` (`fsm.rs:124`) | distinct handler `0x4a2139` | Same. |
| `None2` (26) | `NormalStand` (`fsm.rs:108`) | **same handler as `ManyAttack` (18)** → `0x4a21c0` | Low impact, but inconsistent with the cited evidence. |

**Fix:** derive the mapping from the handler table above (states sharing a handler share an action), then map each handler's `[ebp-0x88]` constant onto `LogicalAction`. Do not hand-pick per state. Add a test that asserts *handler-equivalence* (states sharing a handler must map to the same `LogicalAction`) rather than the current per-state literal list.

---

## 3. HIGH — Forced-movement states only block voluntary commands for ONE tick

**Files:** `crates/jx2-world/src/entity.rs:319-329`, `crates/jx2-world/src/world.rs:508-509`, `crates/jx2-world/src/fsm.rs:239-243`

```rust
// entity.rs:319-329 — KnockBack
NpcCommand::KnockBack { target_mps_x, target_mps_y, speed: _ } => {
    self.doing = NpcDoing::KnockBack;
    self.target_mps = Some((target_mps_x, target_mps_y));
    ...
    self.total_frames = 0;          // <-- never set
}
```

```rust
// fsm.rs:239-243
if (current_doing == NpcDoing::KnockBack || current_doing == NpcDoing::Drag)
    && cur_frame < total_frames.max(1)   // total_frames == 0 -> max(1) == 1
{
    return false;
}
```

`total_frames` is `0` for `KnockBack`, `Drag` and `Jump`, so `total_frames.max(1) == 1`. `step_entity_fsm` increments `cur_frame` on the first movement tick (`world.rs:541`), so from tick 2 onward the guard stops blocking. A player can walk out of a knockback after one 18-TPS tick (~55 ms).

`RE-FINDINGS.md` §7.1.1 rows `4`, `23`, `24` all state these states block voluntary commands until the displacement ends.

**Second bug in the same block:** `NpcCommand::KnockBack` carries a `speed: u16` field that is discarded (`speed: _`), and `world.rs:508-509` steps the entity at `entity.walk_speed` instead. The command's own speed is dead data.

**Fix:**
1. Give `KnockBack`/`Drag`/`Jump` a real `total_frames` (derived from the displacement length / `speed`, or from the clip), so the guard covers the whole displacement.
2. Store the `KnockBack` speed on the entity (or in `target_mps` alongside a speed) and use it in `step_entity_fsm` instead of `walk_speed`.
3. Add a test: issue `KnockBack`, then attempt `Walk` on ticks 2..N and assert it stays rejected until arrival.

---

## 4. HIGH — `total_frames` hardcoded to `18` for every timed action

**File:** `crates/jx2-world/src/entity.rs:280, 292, 299, 311, 317`

```rust
NpcCommand::Attack { .. } => { ... self.total_frames = 18; }
NpcCommand::Skill  { .. } => { ... self.total_frames = 18; }
NpcCommand::Magic  { .. } => { ... self.total_frames = 18; }
NpcCommand::Death         => { ... self.total_frames = 18; }
NpcCommand::Revive        => { ... self.total_frames = 18; }
```

The binary compares `m_CurFrame` against **`m_TotalFrames` at `+0x38f4`**, which is a per-action value written when the action/clip is bound (`KNpcRes`), not a constant:

```asm
4a08b0: mov edx,[eax+0x38f8]     ; m_CurFrame
4a08c3: cmp edx,[ecx+0x38f4]     ; m_TotalFrames
4a08c9: jl  0x4a08d2             ; cur < total -> not finished
```

Hardcoding `18` makes **every** attack, skill, cast, death and revive animation last exactly 1.0 s at 18 TPS, regardless of clip length. Fast attacks and long casts will visibly desync from the client.

**Bug-locking test:** `tests/fsm_and_movement_tests.rs:489-495` steps exactly 18 ticks and asserts return to `Stand`. This test asserts the constant, not the behaviour, and will have to be rewritten with the fix.

**Fix:** add `total_frames` to the `NpcCommand` payload (or resolve it from the `NpcRes` action clip when the command is applied), and delete the `18` literals.

---

## 5. MEDIUM — Missing speed clamp to `0x1F` (cell skipping)

**File:** `crates/jx2-world/src/movement.rs:116-118`

```rust
let step_off_x = dir64_cos_q10(dir) * (speed as i32);
let step_off_y = dir64_sin_q10(dir) * (speed as i32);
```

**Binary** — `KNpc::MoveOneStep` `VA 0x004a5a00`:

```asm
4a5a42: cmp DWORD PTR [ebp+0xc],0x0
4a5a46: jg  0x4a5a4f              ; speed <= 0 -> return 0 (no move)
4a5a48: xor eax,eax
4a5a4a: jmp 0x4a6000
4a5a4f: cmp DWORD PTR [ebp+0xc],0x20
4a5a53: jl  0x4a5a5c              ; speed < 32 -> keep
4a5a55: mov DWORD PTR [ebp+0xc],0x1f   ; else CLAMP to 31
```

The client clamps the per-tick step to 31 MPS specifically so a single step can never skip a whole 32-MPS cell (and therefore can never skip a `KRegion` handover). `move_one_step` takes an unclamped `u16`; at `speed >= 32` one tick advances ≥ 1 full cell, and at `speed >= 512` it jumps an entire region, silently skipping `DecNpcRef`/`AddNpcRef` bookkeeping.

**Fix:** clamp `speed` to `0..=31` at the top of `move_one_step`, mirroring `0x4a5a42..0x4a5a55`. Add a test asserting `move_one_step(_, _, _, 32)` advances by at most 31 MPS.

---

## 6. MEDIUM — `dir64_from_delta` uses `f64::atan2` instead of the integer `g_GetDirIndex`

**File:** `crates/jx2-world/src/movement.rs:45-57`

```rust
let angle = (-dx as f64).atan2(dy as f64);
...
let step = normalized / std::f64::consts::TAU * 64.0;
((step.round() as u32) % 64) as u8
```

The compass convention is right (verified: 0=S, 16=W, 32=N, 48=E), but the client resolves direction with an **integer** routine and, critically, `MoveOneStep` receives the direction as an **argument** (`[ebp+0x8]`, sign-extended byte) rather than recomputing it per tick:

```asm
4a5adc: push 0x40
4a5ade: movsx eax,BYTE PTR [ebp+0x8]   ; dir argument
4a5ae2: push eax
4a5ae3: call 0x45db70                  ; g_DirCos lookup
```

Two consequences: (a) float rounding differs from the integer table at octant boundaries, so `dir` can differ by ±1 from the client for the same delta; (b) recomputing toward the target every tick means a moving target re-aims the entity mid-step, which the client does not do — it steps along the stored `m_Dir` (`+0x33a4`).

**Fix:** implement `dir64_from_delta` with integer octant comparison (no floats), and store `dir` on the entity so `move_one_step` steps along the stored facing rather than recomputing from the live delta.

---

## 7. MEDIUM — Arrival uses Euclidean snap; client wraps per-axis offsets

**File:** `crates/jx2-world/src/movement.rs:104-114`

```rust
let dist_sq = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
let speed_sq = (speed as i64) * (speed as i64);
if dist_sq <= speed_sq {
    let next_spatial = mps_to_map(WorldMpsCoord::new_2d(target_mps_x, target_mps_y));
    return MoveStepResult { next_spatial, dir, reached: true };
}
```

`MoveOneStep` never snaps to the target. It adds the step and then wraps each axis independently:

```asm
4a5bff: cmp DWORD PTR [ecx+0x68],0x0    ; m_OffX < 0 ?
4a5c01: jge 0x4a5c23
4a5c0a: sub DWORD PTR [ecx+0x5c],1      ; m_MapX -= 1
4a5c16: add DWORD PTR [ecx+0x68],0x8000 ; m_OffX += 0x8000
4a5c26: cmp DWORD PTR [ecx+0x68],0x8000 ; m_OffX > 0x8000 ?
4a5c35: add DWORD PTR [ecx+0x5c],1      ; m_MapX += 1
4a5c44: sub DWORD PTR [ecx+0x68],0x8000 ; m_OffX -= 0x8000
```

The target-reached transition is a separate concern handled by the state handler. Snapping to the exact target on the final tick produces a position discontinuity the client does not have (most visible on diagonal approaches, where the Euclidean test fires while per-axis offsets are still off by up to `speed`).

Minor related detail: the client wraps on `> 0x8000` (strict), so an offset of exactly `0x8000` is left unwrapped; `rem_euclid` maps it to the next cell. One-value edge case, low impact, but note it when rewriting.

**Fix:** drop the Euclidean snap; step and wrap per axis, and let the state handler decide arrival (e.g. when the remaining per-axis delta is below one step).

---

## 8. LOW — DoD claims production callers that do not exist yet

**File:** `docs/tasks/FEAT-11/Task-11-03.md` §5.1 item 1

The DoD states `send_command` / `step_entity_fsm` are called by `WorldSyncHandler` (Task-11-05) and `WorldSimulation::step_ticks` (Task-11-07), and `to_logical_action` by `WorldRenderBridge` (Task-11-06). Verified by repo-wide search: **the only callers of all three are `tests/fsm_and_movement_tests.rs`.** Tasks 11-05/11-06/11-07 are still `[ ] Planned` in `INDEX.md`.

This is expected given task ordering, but per `ENGINEERING_QUALITY_GATE.md` Q1 the honest answer is "no production caller yet". State it as forward-looking rather than as satisfied evidence, so the gate is not marked green on an unproven seam.

---

## 9. Recommended fix order

1. **§1** guard polarity — gameplay-breaking, 20-line change, and fix the doc rows at the same time.
2. **§3** forced-movement duration + discarded `KnockBack.speed` — gameplay-breaking, small.
3. **§4** `total_frames` — needs a `NpcRes` clip-length source; coordinate with Task-11-06.
4. **§2** `to_logical_action` — mechanical once the handler table above is used as the source.
5. **§5**, **§6**, **§7** movement fidelity — group into one `movement.rs` pass.
6. **§8** DoD wording.

After §1–§4, re-run `cargo test -p jx2-world --test fsm_and_movement_tests`; expect the `skill_casting_poise_blocks_hurt_until_complete` and `doing_to_logical_action_maps_all_states_to_npcres_logical_action` tests to fail by design and require rewriting.
