# Evidence: Custom-Camp Relation Routing (GetRelation tail)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-14 (extracted from Task-11-06-34 §§1/5, which recorded observations dated 2026-11-13 and 2026-11-14; key ranges re-disassembled and hash re-checked during the extraction session)
- **Confidence:** observed for instructions, widths and branches; derived for Rust equivalence and for the ordered-pair container semantics (inferred from key construction, find/end checks and mutation). No runtime capture. The binary is the JX2-VIP-2022 repack; nothing here establishes official VNG parity.
- **Reproduce:** `objdump -d -M intel --start-address=<start> --stop-address=<end> C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` for each range below; full function: `--start-address=0x00493450 --stop-address=0x00494100`
- **Used by:** TASK-11-06-34 (rows 4, 5, 8 of the branch matrix; claims 1–9), TASK-11-06-35 (rows 1–3, 9), TASK-11-06-36 (rows 6, 7)

## Claims

1. **Custom lookup call site** (`GetRelation`, `0x00493a05..0x00493a48`): the evaluator loads viewer and target NPC `+0xb0` DWORDs, sets `ecx = 0x00a64e8c` (the shared table) and calls `0x005b5220` at `0x00493a1e`. The returned DWORD is compared at `0x00493a26` against `4` (jump `0x00493f35`) and at `0x00493a38` against `8` (jump `0x00493edd`, conditional peace). Any other value falls through to `0x00493a48`. A lookup result of `1` is therefore not automatically the final relation `1`.
2. **Lookup semantics** (`0x005b5220..0x005b528c`): if either ordered key is zero, return literal `1` (`0x005b5229..0x005b5235`). Otherwise build the ordered two-DWORD key (`0x00472280`), find it (`0x005709d0`): found → return the DWORD at payload `+0x8` (`0x005b527d`); absent → return literal `1` (`0x005b5284`). Raw 32-bit result, not a boolean and not a fixed-dimension matrix.
3. **Mutation semantics** (handler `0x004ed4a0..0x004ed4d1` forwards packet DWORDs `+0x1/+0x5/+0x9`; method `0x005b5290..0x005b5331`): for an existing pair, a signed negative value deletes it and zero/non-negative overwrites it; for an absent pair, only a positive value inserts, zero/negative does nothing.
4. **Result-4 gate** (`0x00493f35..0x00493f62`): `IsDoing(5)` / `IsDoing(6)` on the target via `0x00422660` — if either is true return `0x10`, else return `0x4`.
5. **Post-lookup kind routes** (`0x00493a48..0x00493a90`): viewer kind (`+0x108`, `i32`) `== 5` with target kind in `0..=4` jumps to `0x00493edd` (conditional peace); then target kind `== 12` jumps to `0x00493fcb` (the kind-6-style gate: doing 5/6 → `0x10`, else `0x40`). The two branches are disjoint (a kind-12 target is never in `0..=4`), so their relative order has no observable effect.
6. **Per-entity writers of `+0xb0`**: packet `0x24` reads packet DWORD `+0xc7` and stores it to NPC `+0xb0` at `0x004e3734..0x004e3740`, with no nonzero guard (zero is stored). A second handler at `0x004ed4e0..0x004ed54d` resolves an entity and writes packet DWORD `+0x5` to `+0xb0` (store at `0x004ed547`).
7. **Dispatch correction** (supersedes an earlier mapping that used a wrong `+0x200` base): the S2C handler table is one flat array — dispatcher `movzx edx,[packet]; mov edx,[this+edx*4]; call edx` at `0x004e2020..0x004e202c`, size table at `0x008F758C + opcode*4`. Handler `0x004ed4a0` is slot `+0x220` = opcode **`0x88`**, size 13 (size-table entry `0x008F77AC`); handler `0x004ed4e0` is slot `+0x224` = opcode **`0x89`**, size 9 (`0x008F77B0`). Slot `+0x228` (`0x8a`, size 10) had no registration in `0x004e17ed..0x004e1ec8`.
8. **Spawn default — U34-1 resolved** (disposition owned by Task-11-06-46): the NPC base construction/reset writes zero to `+0xb0` at `0x0048eec5` (`mov DWORD PTR [edx+0xb0],0x0`, function range `0x0048ee40..0x0048eed3`), reached through construction/removal, so fresh and recycled entities start from a known zero, not an unobserved value. This supersedes the "fresh generation starts unobserved" wording in Task-11-06-34 §§5.1–5.2 (2026-11-13).
9. **Table lifecycle — U34-2 resolved** (disposition owned by Task-11-06-46): a byte scan of the entire canonical image plus a scan of every possible pointer into `0x00a64e8c..0x00a64eab` found only two direct references to the table — query `0x00493a19` and update `0x004ed4c4` — and no reset in the supported removal/map-sync paths (map sync `0x004e2830` calls NPC removal iteration `0x00494430` at `0x004e284f`, then map loading at `0x004e2877`; removed NPCs reset only their own `+0xb0` via claim 8). The shared table is retained across those events and released with the owning world. This resolves the old search-boundary limit; it is not a claim about arbitrary computed pointers or unmodeled future session APIs.

## Ordered branch matrix (GetRelation tail)

Rows run in binary order after the verified prefix (self, viewer-doing, kind-6, pet/master substitution — owned by Tasks 11-06-05/33 and earlier). Widths: kinds are `i32` at `+0x108`, camp is a byte at `+0xaa` tested zero/nonzero only (no same-camp comparison observed), custom keys/results are `u32`, update values are signed `i32`.

| # | Binary predicate (ordered) | Raw outcome | Owner |
| :--- | :--- | :--- | :--- |
| 1 | Local-controller/team check (`0x0049396d..0x004939c7`: `0x0048eee0`, `0x00409ec0`/`0x00409ee0`, team `+0x5d78` via `0x0055ad90`) true | Jump `0x00493f35` (result-4 gate) or continue | Task 35 — until implemented, the Rust evaluator returns `ConservativeUnknown` whenever a local controller exists, instead of skipping these rows |
| 2 | Target flag `0x40000` via `0x00422620` (`0x004939c7..0x004939e8`) true | Jump `0x00493f35` | Task 35 |
| 3 | Target flag `0x8000000` via `0x00422620` (`0x004939ea..0x00493a00`) true | Jump `0x00493edd` (peace) | Task 35 (flag) / Task 36 (peace consumption) |
| 4 | Custom lookup (claim 1–2) on ordered `[viewer+0xb0]`, `[target+0xb0]` | `4` → row 5; `8` → row 6; else row 7 | Task 34 (implemented) |
| 5 | Custom result `4` + target doing 5/6 (claim 4) | `0x10` else `0x4` | Task 34 (implemented) |
| 6 | Custom result `8` | Jump `0x00493edd` (peace) | Task 36 (evaluator returns `ConservativeUnknown`) |
| 7 | Viewer kind `5`, target kind `0..=4` (claim 5) | Peace entry `0x00493edd` | Task 36 (evaluator returns `ConservativeUnknown`) |
| 8 | Target kind `12` → gate at `0x00493fcb`, target doing 5/6 | `0x10` else `0x40` | Task 34 (implemented) |
| 9 | Both-nonzero Player camps and all other continuations (team/PK/duel/tong, `0x00493aea..0x00493ddd`) | Continue | Task 35 (evaluator returns `ConservativeUnknown`) |

## Unknowns

None open inside Task 34's scope: U34-1 and U34-2 are resolved by claims 8–9. Rows 1–3 and 9 stay `ConservativeUnknown` in Rust until Task 35 supplies their predicates; rows 6–7 stay `ConservativeUnknown` until Task 36 implements conditional peace. Fixture IDs/values used in tests (e.g. pair `(111, 222) = 4` with `(222, 111)` absent) are chosen test inputs, not a recovered static dataset — the table's runtime contents were never observed.

## Addendum (2026-11-14): Player prerequisite for the kind-12 target gate

This corrects claim 5 and branch-matrix row 8: the target-kind-12 gate is reachable only when the **resolved viewer kind is 5**. The earlier summary omitted its dominating branch. Binary identity remains the header's canonical repack, independently rechecked at 19,681,280 bytes with the same SHA-256. Confidence: observed control flow and literal returns; derived Rust mismatch. No runtime execution was observed.

| Observation | VA range / file offset | Consequence |
| :--- | :--- | :--- |
| After lookup results other than 4/8, compare resolved viewer kind against 5; `jne 0x00493ddd` at `0x00493a52` | `0x00493a48..0x00493a58` / `0x00093a48..0x00093a58` | Non-player viewers skip the target-kind-12 comparison entirely. |
| In the player-only block, target kind 12 jumps to the doing gate | `0x00493a7a..0x00493a90` / `0x00093a7a..0x00093a90` | Only this player route justifies raw `0x40` for a standing kind-12 target, or `0x10` for doing 5/6. |
| Kind-0 viewer with kind-12 target enters conditional peace | `0x00493e15..0x00493e4f` / `0x00093e15..0x00093e4f` | With clear peace bytes, standing/death return `0x8`/`0x20`; with either byte set, return `0x1` (`0x00493edd..0x00493f35`). None of these is the current `0x40`/`0x10`. Rust must keep this route unknown until its existing tail owners implement it. |
| Kind-12 viewer with kind-12 target bypasses the peace branch and reaches the ordinary doing gate | `0x00493e53..0x00493ed3` / `0x00093e53..0x00093ed3` | Standing returns `0x1`, not `0x40`; this independently demonstrates that target kind alone does not select the player gate. |

Reproduce with the header's `objdump -d -M intel` command for ranges `0x0049396d..0x00493a90`, `0x00493ddd..0x00493f35`, and `0x00493fcb..0x00493ffd`. Section mapping was confirmed with `objdump -h`: code section VMA `0x00401000`, file offset `0x1000`; REA `inspect_with_objdump(operation="section_headers")` retained identity/mapping evidence `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752` (exit 0, unchanged artifact). The bounded disassembly commands ran separately through the same GNU objdump executable.

Source proof: `evaluate_verified_prefix_with_lookup` in `crates/jx2-world/src/relation.rs` tests only `resolved_target_kind_raw == 12`. The public `WorldState::evaluate_relation` calls it unchanged. With a kind-0 viewer, known custom inputs and an absent/zero-key pair, it therefore returns raw `0x40`/`0x10` instead of preserving the deferred tail. `custom_camp_relation_uses_authoritative_inputs` explicitly asserts both wrong words for a kind-0 viewer; `custom_camp_packets_reach_relation` and `custom_camp_lifecycle_follows_binary` also assert `0x40` after a kind-12 target's custom key becomes zero or absent. All 17 relation tests pass, demonstrating that these expectations lock in the defect. Locate every affected assertion with `rg -n 'kind12|kind-12|0x40' crates/jx2-world/tests/world_relation_tests.rs` and inspect its viewer fixture.

Severity: Medium. Remediation is owned by [TASK-11-06-49](../tasks/FEAT-11/Task-11-06-49.md): require the resolved player viewer at the existing gate and correct all three affected tests, retaining their packet-delivery and lifecycle controls. Custom result 4 remains earlier and applies to non-player viewers too; result 8 and the remaining non-player tail stay with Tasks 35/36. This correction does not authorize implementing that tail.
