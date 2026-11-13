# Task-11-06-05 Implementation Review - 2026-11-13

Reviewed commit: `c21a3e7` ("feat(FEAT-11): implement evidence-based relations"),
based on `f620714`; task document [Task-11-06-05.md](Task-11-06-05.md).
**Verdict: Changes required.** Two Medium branch-order/coverage findings remain
open in the claimed "verified prefix"; one Low batch covers raw-value provenance,
over-specific names and a constant-false guard. Documentation-only corrections
were fixed in-review.

The 256-entry base table, its orientation and the invalid-kind `None` behavior
are accepted as implemented. The verified self/kind-6 returns are correct as far
as they go; the defects are missing or misordered branches around them.

## Findings

### M1 - Missing viewer `IsDoing(5)`/`IsDoing(6)` early return

`crates/jx2-world/src/relation.rs:243-278` never reads `viewer.doing`. The binary
reads it immediately after the self check and before any kind test:

```text
0x004934d9  push 0x5
0x004934db  mov ecx,[ebp-0xc]        ; resolved viewer
0x004934de  call 0x00422660          ; IsDoing: [npc+0xfc] == arg
0x004934e5  jne 0x004934f5           ; doing 5 -> 0x004940ee
0x004934e7  push 0x6
0x004934ec  call 0x00422660
0x004934f3  je  0x004934ff
0x004934f5  jmp 0x004940ee            ; 0x004940ee = mov eax,1
```

The same gate is duplicated after master/pet substitution at
`0x004938dd..0x004938f9`. `0x00422660` is confirmed as `[this+0xfc] == arg`
(`0x0042266a..0x00422675`).

Independent reproduction (temporary probe, removed):

| Input | Committed result | Binary result |
| :--- | :--- | :--- |
| viewer `Player`/`Skill`, target `Dialoger`/`Stand` | `Raw(0x40)` | `0x1` at `0x004940ee` |
| viewer `Player`/`Magic`, target `Player`/`Stand` | `ConservativeUnknown` | `0x1` at `0x004940ee` |

Because `NpcDoing::Skill`/`Magic` are common player states, this is a verified
raw the prefix omits for every target.

### M2 - Peace byte is applied before the kind gate and to unreachable pairs

`relation.rs:261-263` returns `Raw(0x1)` when either peace byte is `Some(true)`,
before the kind gate at `265-273`. The only two `[npc+0x39a5]` loads in
`KNpcSet::GetRelation` are `0x00493ee0` and `0x00493eee`, inside the
`0x00493edd..0x00493f30` block. That block is entered only from later
camp/party/battlefield branches; the kind gate at `0x004934ff..0x00493517`
jumps to `0x00493fcb` first, so a kind-6 pair never reaches peace.

```text
0x004934ff  cmp [viewer+0x108],6
0x00493509  je  0x00493517
0x0049350b  cmp [target+0x108],6
0x00493515  jne 0x00493521
0x00493517  jmp 0x00493fcb            ; 0x40 / 0x10 path, no 0x39a5 read
...
0x00493edd  movzx eax,[viewer+0x39a5]
0x00493ee7  test eax,eax
0x00493ee9  jne 0x00493ef9            ; 0x00493ef9 = mov eax,1
0x00493eeb  movzx edx,[target+0x39a5]
0x00493ef7  je  0x00493f03
0x00493ef9  mov eax,1
0x00493f1f  mov eax,0x20              ; target doing 5/6
0x00493f2b  mov eax,0x8               ; otherwise
```

The block is also bypassed by shapes that return other values:

- `Player` vs `Guard` (8): `0x00493e7f..0x00493e97` -> `0x0049402f` (`0x10` / `0x100`).
- `Player` vs kind `12`: `0x00493a7d` -> `0x00493fcb` (`0x10` / `0x40`).

Reproduction (temporary probe, removed): viewer `Player`/`Stand`, target
`Dialoger`/`Stand`, `target_peace = Some(true)` returns `Raw(0x1)`; the binary
returns `Raw(0x40)`. Passing the same peace byte with a Guard or kind-12 target
also returns `Raw(0x1)` in Rust, while the binary never reads peace on those
paths.

### L1 - Raw-value provenance, names and dead guard (Low batch)

- `display_category_for_raw` maps any `8` to `HostileBase`, although `0x8` is
  also returned at `0x00493f2b` and `0x00494079`. `RELATION_RAW_OTHER_8` exists
  while the match uses a literal `8`; `RELATION_RAW_OTHER_4` has no reader.
- `Kind6Alive`/`DoingNeutralized`/`PeaceNeutral` each name one source for values
  returned by several branches. `0x00493ff3` returns `0x40` for a dead dialoger
  (`NpcDoing::Death = 10`) too, and `0x00493fcb` is also reached for target
  kind `12`. `RELATION_RAW_PEACE_NEUTRAL` ignores the viewer-casting and
  `0x004940b8`/`0x004940d7` returns.
- `mode_val_has_no_relation_consumer()` is a `const fn` that always returns
  `false`; `mode_guard_is_explicit` only re-asserts it. It cannot guard a future
  consumer and has no production reader.
- `relation_branches_preserve_verified_values` creates an unused
  `dialoger_target` and then executes `let _ = (dialoger_target,
  RELATION_RAW_KIND6_DOING_5_6);`; the comment claims a distinct doing-6 arm the
  test never observes.
- Fixed in-review: the module return inventory omitted `0x1` at
  `0x004940b8`/`0x004940d7` and `0x8` at `0x00493f2b`.

## Accepted scope and deviations

- `BASE_RELATION_TABLE` matches the independent `0x008f8160` dump exactly:
  1024 bytes, values only `1`/`8`, 35 hostile entries, rows `0..4`/`5`/`7`/`12`
  as documented. Orientation `viewer * 16 + target` matches
  `shl eax,6; mov eax,[eax+edx*4+0x008f8160]` at `0x00493426..0x00493432`.
- `NpcKind::relation_index` correctly rejects `Unknown` and `Other(16..=255)`;
  no clamping is present.
- Self `0x2` (`0x00493ed3`) and the kind-gate target-doing `0x10`/`0x40`
  (`0x00493fe7`/`0x00493ff3`) are accepted.
- A null viewer/target returns `0x1` in the binary (`0x004934b1..0x004934bd` ->
  `0x004940ee`), while Rust intentionally returns `ConservativeUnknown` for
  `None`. This is accepted as the task's declared conservative deviation for
  missing/stale keys, not as binary parity.
- U-9 (`KNpc+0xf8`, `FUN_004ae130`, guard `FUN_004ae2b0`) remains an explicit
  unknown. `mode_val` does not influence any result, which satisfies the
  "before naming semantics" condition. The two `TODO(FEAT-11-06-05)` anchors
  name the task that is about to close; task 28 must either give the surviving
  TODO a named open owner or the reviewer must keep 05 open for that probe.
- No production caller is claimed; the library handoff to `TASK-11-06-07`
  remains the parent's explicit wiring exception.

## Verification

- `cargo test -p jx2-world --test world_relation_tests`: 3/3 passed.
- `cargo test -p jx2-world`: 110/110 passed (8+9+40+18+8+3+8+3+5+8+0).
- `cargo test --workspace`: completed with 107 `test result: ok` groups, zero
  `FAILED`/`error:` lines (log: `target/review-11-06-05-workspace.log`). The
  known `Task-20-01` teardown crash did not reproduce on this run.
- `cargo clippy -p jx2-world --all-targets -- -D warnings`: clean.
- `cargo fmt -p jx2-world -- --check`: clean.
- Canonical executable re-verified: 19,681,280 bytes,
  `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
  Reproducible commands:
  `objdump -s --start-address=0x008f8160 --stop-address=0x008f8560` and
  `objdump -d -M intel --start-address=0x00493450 --stop-address=0x00494100`.
- Independent probes reproduced the three divergences and were removed; the
  working tree is clean.

## Triage and execution order

| ID | Severity / Verdict | Evidence | Disposition |
| :--- | :--- | :--- | :--- |
| M1 | Medium / Valid | Missing viewer `IsDoing(5/6)` gate at `0x004934d9..0x004934f5`; probe `0x40`/`ConservativeUnknown` vs `0x1` | [Task-11-06-26](Task-11-06-26.md) `[x]`; fix accepted 2026-11-13 ([evidence](Task-11-06-26.md#fix-review--2026-11-13)) |
| M2 | Medium / Valid | Peace applied before the kind gate; only `+0x39a5` reads at `0x00493ee0`/`0x00493eee` in `0x00493edd`; probe `0x1` vs `0x40`; Guard/kind-12 bypasses | [Task-11-06-27](Task-11-06-27.md) `[x]`; fix accepted 2026-11-13 ([evidence](Task-11-06-27.md#fix-review--2026-11-13)) |
| L1a | Low / Valid | Raw `8` mapped to `HostileBase`; literal `8` duplicates `RELATION_RAW_OTHER_8`; `RELATION_RAW_OTHER_4` unread | [Task-11-06-28](Task-11-06-28.md) |
| L1b | Low / Valid | `Kind6Alive`/`DoingNeutralized`/`PeaceNeutral` over-name multi-source raw values | [Task-11-06-28](Task-11-06-28.md) |
| L1c | Low / Valid | Constant-false guard and tautological test | [Task-11-06-28](Task-11-06-28.md) |
| L1d | Low / Valid | Unused `dialoger_target` and no-op tuple in the relation test | [Task-11-06-28](Task-11-06-28.md) |
| L1e | Documentation / Valid | Module return inventory incomplete | Fixed in-review in `relation.rs` comments |
| U-9 / camp / master / peace TODO | Closure condition | `TODO(FEAT-11-06-05)` names the task being closed | Task 28 must repoint it to a named open owner, or 05 stays open; no research-only child is created |

Execute **26 -> 27 -> 28 -> re-review 05 -> 06**. Tasks 26 and 27 edit the same
function and integration target and must run sequentially; 28 renames the public
constants touched by both. The reviewed task is reopened; no AC is accepted by
this allocation.
