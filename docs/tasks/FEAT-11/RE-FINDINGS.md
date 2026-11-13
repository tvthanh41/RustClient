# FEAT-11 Research Reference

**Status:** Planning complete; frozen. This compact reference replaces research already covered by task documents. Implementation, review, and later research updates belong in the owning task or source review, per [AGENTS.md](../../../AGENTS.md#documentation-ownership--token-efficient-navigation-mandatory).

[Task index](INDEX.md) · [Feature specification](../../features/FEAT-11-ENTITY-AND-WORLD-SIM.md) · [Binary research workflow](../../REVERSE_ENGINEERING_WORKFLOW.md)

## Source provenance

Use the canonical client binary specified in [AGENTS.md](../../../AGENTS.md#mandatory-rules-for-reverse-engineering-re--preventing-false-conclusions). It is the private-server repack; its behavior does not establish official VNG gameplay rules.

Server artifact: `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin`, `25,399,296` bytes, SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`. ELF mapping: `LOAD0`: `vaddr 0x400000..0x1a1c72e -> foff 0x0`; `LOAD1`: `vaddr 0x1c1c740..0x1f5af40 -> foff 0x161c740`.

## Research already covered

Read the linked task's evidence and dated corrections directly. Later corrections take precedence over historical plans. Legacy section numbers below preserve navigation from older task references; the detailed tables, dumps, formulas, and review narratives are no longer duplicated here.

| Research topic / former section | Evidence location |
| :--- | :--- |
| Protocol dispatch, packet sizes and layouts (§2, §3.1–§3.7) | [Task-11-04](Task-11-04.md), [Task-11-05](Task-11-05.md) |
| Command/flag extraction and ordering (§3.8–§3.10) | [Task-11-05 review logs](Task-11-05.md#8-independent-review-verification-2026-11-10), [source review](REVIEW-Task-11-05.md) |
| Player identity, tail fields and strings (§3.7, §3.10) | [Identity](Task-11-05-01.md), [tail](Task-11-05-02.md), [strings](Task-11-05-03.md), [state flags](Task-11-05-13.md) |
| Position interpolation and login branch selection (§4, U-2) | [Task-11-05](Task-11-05.md), [Task-11-05-14](Task-11-05-14.md) |
| Coordinate hierarchy and region layout (§5) | [Task-11-02](Task-11-02.md) |
| Template loading and NPC fields (§6) | [Task-11-01](Task-11-01.md), [paperdoll/secondary-name offset correction](Task-11-05-11.md) |
| State/command IDs, guards and paint actions (§7.1, §9.3) | [Task-11-06-29 corrected evidence](Task-11-06-29.md#1-validated-finding--binary-evidence); supersedes the original [Task-11-03](Task-11-03.md) state labels |
| Direction tables and sub-cell movement (§7.2) | [Task-11-03](Task-11-03.md), [movement implementation](../../../crates/jx2-world/src/movement.rs) |
| Simulation cadence and double-tick guard (§8.1) | [Task-11-07](Task-11-07.md); [duration sources](Task-11-06-04.md) |
| Kind-relation table and branch semantics (§8.2.1–§8.2.3) | [Task-11-06-05](Task-11-06-05.md), [source review](REVIEW-Task-11-06-05.md), [viewer gate](Task-11-06-26.md), [peace/kind gate](Task-11-06-27.md) |
| Overhead projection, names and health bars (§8.2.4) | [Task-11-06-07](Task-11-06-07.md) |
| Research questions and deferred ownership (§9, §9.1–§9.2) | [Task-11-06 ownership table](Task-11-06.md#4-inherited-unknown-and-todo-ownership), [U-1..U-6 evidence](REVIEW-Task-11-05.md#4-open-unknowns-evidence-recorded-conclusion-deferred) |
| Player resource-state and mode probes (U-8/U-9) | [Resource-state evidence](Task-11-05-15.md), [mode-nibble correction and reader probe](Task-11-05-17.md) |

## Remaining planning leads

These retain source locations from the original research, without treating them as a verified presentation specification or a live task-status list.

- **Overhead rendering:** candidate ranges `0x004ab530..0x004abb4a`, `0x004f6dc0..0x004f6fb9`, and `0x004f7a50..0x004fb050`. Exact colors, line order, level thresholds, and HP-bar dimensions require the re-verification specified in [Task-11-06-07](Task-11-06-07.md); the removed historical color/geometry summary is not authoritative.

Do not copy covered research or task/review results back into this file. Follow [INDEX.md](INDEX.md) to the active task for new evidence or current status.
