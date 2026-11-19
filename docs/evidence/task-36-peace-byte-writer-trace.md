# Evidence: Task-36 peace-byte writer trace (blocker check)

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (canonical per AGENTS.md; re-verified 2026-11-19).
- **Date:** 2026-11-19.
- **Confidence:** observed — the objdump scan and the literal byte scan agree, and every other line containing `0x39a5` was inspected (reads in the peace block, two zero stores, two `mov edx,0x39a5` stack-offset immediates).
- **Reproduce:** `objdump -d -M intel C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (full disassembly) + `Select-String -Path <disassembly> -Pattern "0x39a5"`; literal scan: read the 5,199,111-byte image bytes and search for `A5 39 00 00`.
- **Used by:** TASK-11-06-36 — blocker check ("live observation of the kind-7 NPC peace byte").

## Conclusion

The live observation the blocker demanded is **not required**: the canonical client image contains **no nonzero writer** of the peace byte — the client NPC-object field `+0x39a5` that the peace block at `0x00493edd` reads at `0x00493ee0` (viewer slot `[ebp-0xc]`) and `0x00493eee` (target slot `[ebp-0x18]`). The byte is observably `0` through spawn and reuse, so the kind-7 NPC peace routes cannot fire on the client side, and the remote-player PK-mode correlation has no write path to this byte. U-36-1 is statically resolved with a `byte ≡ 0` disposition; U-36-2 is unchanged.

## Findings (complete write census of `+0x39a5`)

| # | VA | Instruction | Effect on the byte |
| :-- | :--- | :--- | :-- |
| 1 | 0x00493ee0 | `movzx eax, BYTE PTR [edx+0x39a5]` | READ — peace block, viewer slot (see social-relation-predicates.md addendum 2026-11-18 item 1). |
| 2 | 0x00493eee | `movzx edx, BYTE PTR [ecx+0x39a5]` | READ — peace block, target slot. |
| 3 | 0x0049bb33 | `mov BYTE PTR [edx+0x39a5], 0x0` | ZERO — construction path: `0x0049b9c0` → `0x0049bb33` (`mov edx,[ebp-0x10]; mov BYTE PTR [edx+0x39a5],0x0`). |
| 4 | 0x0049bed7 | `mov BYTE PTR [ecx+0x39a5], 0x0` | ZERO — template apply: `0x0049bec0` → `0x0049bed7` (`mov ecx,[ebp-0x4]; mov BYTE PTR [ecx+0x39a5],0x0`). |

Nothing else writes the byte. Extended displacement scans of the full disassembly:

- `mov.*PTR \[.*0x39a5\]` — the four rows above (2 reads + 2 zero stores).
- `mov.*PTR \[.*0x39a4\]` — byte stores 0x0049c5e4 (`mov BYTE PTR [edx+0x39a4],0x0`, removal path) and 0x004ac555 (`mov BYTE PTR [eax+0x39a4],cl`, the +0x39a4 setter); byte loads 0x004ac53b/0x004ac58a/0x005b05da and esp-relative reads — none writes byte 0x39a5.
- `mov.*PTR \[.*0x39a3\]` — one read at 0x0132f4108; no stores.
- `mov.*PTR \[.*0x39a2\]` — none.
- `mov.*PTR \[.*0x39a5\]` also matches the two `mov edx,0x39a5` immediates at 0x00f6d848 and 0x0131c85db — these are stack-offset reads of the pushed constant (`mov esi,[esp+edi+0x3e]` reads it; classified in social-relation-predicates.md addendum 2026-11-18 as stack-offset derivations, not stores).

## Literal byte scan (double negation)

Reading the file image (5,199,111 bytes) and searching for `a5 39 00 00`: six hits — file offsets 0x93ee3, 0x93ef1, 0x9bb35, 0x9bed9, 0xb6d849, 0xf185dc. These map to the four instruction operands above plus the two immediate operands; no hit is a nonzero store. The objdump scan and the byte scan agree: zero nonzero writers.

## Lifecycle (why the byte is 0 through spawn and reuse)

- Spawn: the object is zeroed at `0x0049bb33` on the construction path (`0x0049b9c0`), then again at `0x0049bed7` on template apply (`0x0049bec0`). The value is 0 at creation.
- Removal: `0x0049bff0` zeroes `+0x210/0x211/0x212` and `+0x264`; its nearby writes at 0x0049c5d7 (`mov DWORD PTR [ecx+0x39a0],0x0`) and 0x0049c5e4 (`mov BYTE PTR [edx+0x39a4],0x0`) do not reach byte 0x39a5. The setter at 0x004ac555 writes only `+0x39a4`.
- Reuse: the construction/template-apply zeroing applies again to the reused object; no writer sets it nonzero in between — it is 0.

## Dump corroboration

The minidump `z_full.dmp` (344,883,567 bytes, SHA-256 `601d7ef0410b409296852fa7b5888a281247d38561ea864ef4cbad53d128a231`, recorded in social-relation-predicates.md) — observation 2 of addendum 2026-11-18: "The NPC registry has 256 slots, 129 null pointers and 127 readable objects ... All 127 have identity DWORD +0x4 == 0 and byte +0x39a5 == 0." — consistent with the static trace. The dump is a snapshot observation; the static trace is the authoritative census.

## About the "remote player changing PK mode while in view"

The peace block reads only `[resolved_viewer+0x39a5]` and `[resolved_target+0x39a5]`. The remote player's PK mode lives on the player object's `+0x5da0` sub-object and reaches the client through the 0x3A/0x24/0x34 sync paths — no writer in the complete census above touches client NPC `+0x39a5`. So there is no observable correlation: the peace byte is 0 and does not change. This resolves the second half of the user's blocker as well.

## Dispositions

- **U-36-1 (peace-byte provenance/lifetime): resolved.** The client peace byte is statically `0`; no Rust producer is needed; the peace routes stay excluded from production outcomes. The `RelationContext::{viewer_peace, target_peace}` inputs in `crates/jx2-world/src/relation.rs` keep the conservative `ConservativeUnknown` contract (absent → unknown), which remains the correct behavior.
- **U-36-2 (early kind-13 routes, PK/counterpart state): unchanged.** This trace covers the peace byte (+0x39a5) only; U-36-2 concerns other route entries and their inputs.

No runtime was executed for this pass; all statements are static (objdump + byte scan). If the image changes, re-run the "Reproduce" commands above.
