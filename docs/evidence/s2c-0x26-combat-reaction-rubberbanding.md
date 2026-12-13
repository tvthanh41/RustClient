# Evidence: `S2C 0x26` `cmd 5/6/7` Stationary Combat Reactions & Continuous Rubberbanding Lockout

- **Binary / Artifact:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - Live log `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log` (`11,010` bytes, recorded `2026-12-13T11:35:02Z..11:36:05Z`, `release`, `1024x768`, `paint_fps=100`)
  - Capture `20261213-1135-51.4947926.mp4` (`8.1s`, recorded `2026-12-13 18:35 +07:00`)
  - `RustClient` workspace commit `5a3c9c9` on `feat/FEAT-22-live-client-playability-remediation`
- **Date:** 2026-12-13
- **Confidence:** `observed` (`objdump -d -M intel` disassembly, Ghidra decompilations in `rea_work/`, live log kinematic fit, and static Rust source trace)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004e50e0 --stop-address=0x004e526a $exe
  objdump -d -M intel --start-address=0x004a5720 --stop-address=0x004a5825 $exe
  objdump -s --start-address=0x008733f8 --stop-address=0x00873420 $exe
  objdump -d -M intel --start-address=0x004a1473 --stop-address=0x004a151b $exe
  ```
- **Used by:** [TASK-22-84](../tasks/FEAT-22/Task-22-84.md)

---

## §1. Live Incident Kinematics (`jx2-client.log` & `20261213-1135-51.4947926.mp4`)

1. **Map & Combat Context:** Character `abtest` enters Map `207` (`11:35:15.714974Z`, `region_id=6226005`), mounted on a horse in combat with `Cung Liệp`, `Binh Mộc Bài`, and `Kẻ Ác Nhân` (taking `-1` / `-381` hits).
2. **Repeated Hard-Snap Loop:** Starting at `11:35:32.002399Z`, the server repeatedly hard-snaps the local player back to `new_mps=(43702, 98115)` every `10`, `20`, or `30` simulation ticks (`0.555s`, `1.114s`, `1.667s` at `18 TPS`):
   - `10` ticks (`0.555s`): `old_mps=(43625, 97930)` → `new_mps=(43702, 98115)` (`delta = (-77, -185)`)
   - `20` ticks (`1.114s`): `old_mps=(43549, 97745)` → `new_mps=(43702, 98115)` (`delta = (-153, -370)`)
   - `30` ticks (`1.667s`): `old_mps=(43472, 97560)` → `new_mps=(43702, 98115)` (`delta = (-230, -555)`)
3. **Exact Speed & Heading Fit:**
   - Distance in `10` ticks: $\sqrt{77^2 + 185^2} = 200.38$ MPS = **`20.0` MPS/tick** (`jump_speed = 20`, vs `player_run_speed = 8`).
   - Heading: $\text{dir64\_from\_delta}(0 - 43702,\; 0 - 98115) = 44$ ($247.5^\circ$, $\cos = -0.3827$, $\sin = -0.9239$) — the local client is flying toward world origin **`(0, 0)`** (`~107,000` MPS away).
   - Video matches: mounted player faces up-left (`dir = 44`), snaps back to the mob pack every `~1–2s`, and cannot move, attack, cast, or dismount.

---

## §2. Legacy Binary Ground Truth (`z_unpacked.exe`)

### §2.1 `S2C 0x26` Local-Player Allowlist (`0x004e50e0..0x004e526a`)
`S2C 0x26` (`syncnpccmd`) permits `cmd_kind == 5` (`0x004e5130`), `cmd_kind == 6` (`0x004e5160`), and `cmd_kind == 7` (`0x004e516c`) for the local player and forwards them to `KNpc::SendCommand` (`0x0049ebd0`).

### §2.2 `KNpc::ProcessCommand` (`0x0049f6b0`) & `OnDoing` / `KNpc::Paint` Tables

| Wire `cmd_kind` | `ProcessCommand` Callee | Sets `m_Doing` | Frame Budget Formula | `OnDoing` Table (`0x008733f8`) | `KNpc::Paint` (`0x004a2574`) |
| :---: | :---: | :---: | :--- | :--- | :--- |
| `5` | `0x004a5720` | `2` | `([+0x3902] * (param_y + 100)) / 100` (ignores `param_x`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a1473` → action `0x5` (`被击`, Hurt/Hit flinch) |
| `6` | `0x004a5790` | `3` | `[+0x3904]` (ignores `param_x`, `param_y`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a14b5` → action `0x6` (`闪避`, Dodge) |
| `7` | `0x004a57e0` | `4` | `[+0x3906]` (ignores `param_x`, `param_y`) | `0x004a6b60` (stationary countdown → `OnStand`) | `0x004a14e8` → action `0x7` (`格挡`/`防御`, Block/Defend) |

- **All locomotion is `m_Doing == 1`** (`OnDoing[1] = 0x004a60f0`); `m_Doing == 0` is `OnStand` (`0x004a6010`).
- **None of `cmd 5`, `cmd 6`, or `cmd 7` moves the NPC or reads `(param_x, param_y)` as world coordinates.** When the server broadcasts `S2C 0x26 cmd_kind = 7` (Block/Defend) during combat, `(param_x, param_y)` is `(0, 0)`.

---

## §3. Compounding RustClient Defect Chain (`5a3c9c9`)

1. **Primary regression (`crates/jx2-world/src/sync.rs:1750-1759`, introduced in `TASK-22-62A`):**
   - `on_npc_command_sync` maps `0x07 => NpcCommand::Jump { target_mps_x: p.param_x, target_mps_y: p.param_y }`.
   - When the server sends `cmd_kind = 7` with `(0, 0)`, `WorldEntity::apply_command` (`crates/jx2-world/src/entity.rs:791-807`) sets `doing = NpcDoing::Jump` and `target_mps = Some((0, 0))`, and `world.rs:2506` flies the player at `jump_speed = 20` MPS/tick toward `(0, 0)`.
   - `sync.rs:1730-1749` also mislabels `0x05` / `0x06` as `NpcDoing::Walk` / `NpcDoing::Run` (though with `target_mps = None`, they only misplay animations).
2. **Hard-snap fails to clear `Jump` (`crates/jx2-world/src/sync.rs:1250-1252`, `crates/jx2-world/src/world.rs:2278-2285`):**
   - `on_npc_pos_min_sync` calls `world.halt_walk_run(key)` on server hard-snap, which only matches `NpcDoing::Walk | NpcDoing::Run`, leaving `NpcDoing::Jump` and `target_mps = Some((0, 0))` intact → infinite rubberband loop.
3. **Voluntary-action lockout (`crates/jx2-world/src/fsm.rs:371-373`):**
   - `if current_doing == NpcDoing::Jump && target_mps_active { return matches!(cmd, NpcCommand::Hurt { .. } | NpcCommand::KnockBack { .. }); }` permanently rejects all player movement, attacks, casts, sit, mount, and stand inputs while `Jump` flies toward `(0, 0)`.

## Addendum (2026-12-13) — Dispatch, animation and incident verification

### Verified command mapping

This correction supersedes the labels and unconditional claims in §§1–3. **Observed** in the header's SHA-256-verified x86 PE (REA `open_binary`, JX2-VIP-2022 repack). Use the original commands plus these ranges with the same `$exe`.

```powershell
foreach ($range in '49ecc8:49edd5','49f6b0:49f88e','4a6b60:4a6b7f','4a08b0:4a08d8','4a25f0:4a2644','422620:42263f','4a2369:4a23a8','4e3662:4e36fc','5b2f54:5b2f85','5b3151:5b31df','5b3a8b:5b3a98','49f4db:49f643') {
    $lo, $hi = $range.Split(':')
    objdump -d -M intel --start-address=0x$lo --stop-address=0x$hi $exe
}
objdump -s --start-address=0x49f9a4 --stop-address=0x49f9c4 $exe
objdump -s --start-address=0x4a2574 --stop-address=0x4a25b8 $exe
objdump -s --start-address=0x875200 --stop-address=0x875214 $exe
```

- The local allowlist admits all three commands. `SendCommand` checks acceptance at `0x49ecdf`. Before queueing, `0x49eced..0x49ed57` treats **command 5 with X = −1** specially. It rewrites the local command to attack (3), using the high byte of Z for level, and drops this form for remote entities. Preserve `S2cNpcCommandSync::decode_attack` and the early branch at `sync.rs:1649–1706`.
- `ProcessCommand` indexes `0x49f9a4` by command minus one. For ordinary 5, 6, 7 the targets are `0x49f807`, `0x49f86b`, `0x49f87f`. The callees, numeric states and duration arithmetic in §2.2 are correct. State 2, 3 or 4 waits until signed current frame ≥ total (`0x4a08b0`), then `0x4a25f0` sets state 0. The paint branches assign actions only if `[npc+0x3598] & 2` is clear (`0x422620`). Action selection does not guarantee playback of a specific clip.
- **Derived from the two tables below**, with zero-based data rows after the header. §2.2 swapped the names of actions 6 and 7. The blanket claim about all locomotion in §2.2 also excludes the moving [skill phases](khinh-cong-leap-trajectory.md#skill-types-and-wire-commands).

| Ordinary command | Legacy state | Paint action and table key | Rust logical action | Frame base |
| --- | --- | --- | --- | --- |
| 5 | 2 | 5 `被击` | Hurt | `+0x3902`, scaled by signed Y per §2.2 |
| 6 | 3 | 6 `格档` | Block | `+0x3904` |
| 7 | 4 | 7 `闪避` | Dodge | `+0x3906` |

The same command family occurs at spawn. `0x4e3662..0x4e36f7` maps `0x24` state bytes 2, 3, 4 through `0x875200` to commands 5, 6, 7 and calls `SendCommand`. At `5a3c9c9`, check `jx2-world/src/sync.rs::doing_from_command_id`, `apply_npc_normal` and `tick.rs::apply_decoded_server_packet` (post-preparation duration refresh). The Rust state discriminants for Walk/Run/Jump are unrelated to the legacy reaction labels.

**Observed frame sources.** The template loader stores one-based columns 7, 8, 9 at `[ebp-0x1e5..-0x1e3]` relative to the row base `[ebp-0x234]` (`0x5b2f54`, `0x5b3151..0x5b31de`, `0x5b3a8b`). The lookup at `0x49f4f0` supplies the row. At `0x49f605..0x49f63a` the client sign-extends row bytes `+0x4f, +0x51, +0x50` to the three frame bases respectively. Thus Hurt/Block/Dodge use columns **7/9/8** (zero-based **6/8/7**). `template.rs` currently omits these budgets. Clip duration and the fallback in `action_duration.rs` are Rust policies. **U-1 (TASK-22-84)** — verify the runtime template or alternate source for the local player and missing rows before claiming exact timings.

### Resource checks

**Observed** under `D:\Games\Volam\Client-2021-Offline-Original\data`. Hash archives with `Get-FileHash`. Using `D:\Games\Volam\Client-2021-Offline\tools\pak_reader.py` from its directory, reproduce each row with `python -B -X utf8 -c "from pak_reader import PakArchive as P; a=P(r'..\..\Client-2021-Offline-Original\data\shiina.pak'); k=0xb531ab8c; print(a.entries[k],a.extract_by_hash(k).decode('gbk','replace').splitlines()[:9])"`, substituting the archive and key. Use raw tab-separated bytes for the localized NPC table.

| Archive (bytes) | SHA-256 | Member hashes and decimal data offsets |
| --- | --- | --- |
| `shiina.pak` (38,487,530) | `d7b30c79486689b0d2fe1b668b5d41124a241e1261b6d0db5107e8896eaaff8b` | `0xb531ab8c` at 30025356, `0x38ebcb17` at 16795066, `0xa001a05c` at 28613479 |
| `settings.pak` (2,494,662) | `8ec328874c16c1c8bb1f9aa32e5f2e70e23cbe96e637a4087437e7adff249154` | `0xb531ab8c` at 1698419, `0x38ebcb17` at 1875715, `0xa001a05c` at 2046288 |

- `\settings\npcres\基本动作表.txt` (`0xb531ab8c`) has the same keys in both archives. The mounted Dodge cell is blank in `shiina.pak`. See `jx2-render/src/npcres.rs::LogicalAction` and mounted fallback handling.
- `\settings\npcs.txt` (`0x38ebcb17`) has recovery, dodge and block timing columns. `\settings\player\player_setting.ini` (`0xa001a05c`) has `[Main] Run=14`. The value 8 in §1 comes from a Rust fallback (`jx2-world/src/template.rs`). Neither value measures the player's speed during this incident.

### Template timing checks

Both archives yield the same 621,395-byte `npcs.txt` (SHA-256 `2d61bb7a0cddbacbc56c52c9dc8982565e6442e7535e544da6412a59b5f2196a`). Using the reader above with key `0x38ebcb17`, split the raw output at LF and then tabs. Inspect one-based lines 9–12 and 1915, counting the header. The four player rows (kind 5) give 17/8/8 for Hurt/Block/Dodge. These rows alone cannot detect a swap. Line 1915 stores 20/5/10 in columns 7–9, so the derived command budgets at Y = 0 are **20/10/5** in command order.

At `5a3c9c9`, `jx2-world/src/sync.rs:809–813` can initialize a player with template ID 0. `template.rs::NpcTableParser::parse` skips the first player row when assigning IDs. U-1 concerns runtime selection and missing rows. Preserve the existing template IDs when checking that path.

### What the incident establishes

**Observed.** The header's 11,010-byte log (SHA-256 `ab0e16de76ebcc59d3f4822628cb950abbbfa89a1c2f8c959b06d00399f3c741`) identifies map 207 on line 13. Run `rg -n 'SyncWorld|hard-snapped' <log>`. Lines 78–105 contain 28 corrections to the same point. The first displacement was (−31, −74), omitted from §1. A matching local clip, `C:\Users\Thanh\Videos\Screen Recordings\Screen Recording 2026-12-13 183603.mp4` (1,158,679 bytes, SHA-256 `d3a3eea38b5bf65993921a716ffa792a367f4d70523b87aa4933d086279f49e8`, MP4 `mvhd` duration 243000/30000 s), has a different filename. Identity with the cited capture is unverified. Inspecting frames via WPF `MediaPlayer` at 0.3, 0.9, 3.3, 4.4 and 7.6 seconds shows mounted `abtest` repeatedly separating from and returning to the group, with damage numbers visible. The frames do not establish which entity received every hit or which inputs were attempted.

**Derived.** At `5a3c9c9`, `jx2-nav/src/trig.rs::dir64_from_delta(-43702, -98115)` gives **28** (ratio −935, Q10 vector −391, −946). Direction 44 points right and up. Using `jx2-world/src/movement.rs::move_one_step` with speed 20, floor each component of `n × 20 × (-391, -946) / 1024` after accumulating subcells. The 4/10/20/30-tick predictions exactly reproduce the four old positions (1/7/6/14 occurrences). Tick counts are inferred from displacement and timing.

**Inferred, U-2 (TASK-22-84).** Commit `c548802` introduced the command 7 jump mapping. A zero payload can reproduce the drift, but multiple destinations share this heading. `GameSession::sync_reconciler_events` logs the same message for `0x25` and `0x27` subcommand `0x0e` (`sync.rs:1257,1588`). A local `0x25` delta ≤400 also needs a region, flag or attribute gate to snap. Confirm the incident cause only with correlated command, position packet, gate and actor-state traces. The reproducible protocol error can be fixed independently.

**Source correction to §3.** `WorldEntity::apply_command` clears prior targets for the 5/6 action branches. The next movement tick with no target returns to Stand. For 7, `can_change_doing_for_entity` in `fsm.rs` blocks voluntary FSM commands while the jump target persists. Earlier guards still admit interrupts. The log cannot demonstrate permanent rejection of every user action. `halt_walk_run` also serves chase-to-cast in `jx2-app/src/game_session.rs:7100`, so jump cancellation belongs specifically at the local snap.

## Addendum (2026-12-13) — `U-1` resolved and legacy reaction interrupt rules

**Observed** in `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). Reproduce with:

```powershell
$exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
foreach ($range in '495660:4957a7','494fd0:495060','49c390:49c3c0','49ee20:49f464','49ff64:4a0684') {
    $lo, $hi = $range.Split(':')
    objdump -d -M intel --start-address=0x$lo --stop-address=0x$hi $exe
}
objdump -s --start-address=0x009072a8 --stop-address=0x00907600 $exe
objdump -s --start-address=0x0049f47c --stop-address=0x0049f494 $exe
objdump -s --start-address=0x004a0684 --stop-address=0x004a06b4 $exe
```

- **`U-1` resolved (player runtime templates & missing rows):**
  - `S2C 0x23` (`0x004e2afe..0x004e2b1a`) passes `BYTE [pkt+0x8]` (`body_type`) to `KPlayerSet::Add` (`0x00495660`), which switches on `0..=3` to `g_FileName2Id` (`0x00405e40`) of `"STR_G_MAN_STD"` (`0x009072a8`), `"STR_G_MAN_STRONG"` (`0x009073a8`), `"STR_G_WOMAN_SEXY"` (`0x009074a8`), `"STR_G_WOMAN_AMORETTO"` (`0x009075a8`) (else `-1`) and passes that hash to `KNpcSet::Add` (`0x00494f90`) → `KNpc::Load` (`0x0049f4a0` at `0x00495034`).
  - `KNpc::Load` (`0x0049f605..0x0049f63a`) is the sole non-zero writer to `+0x3902/+0x3904/+0x3906` (loading `17/8/8` ticks for Hurt/Block/Dodge on all 4 player body types from `npcs.txt`). `KNpc::Init` (`0x0049c390..0x0049c3b1`) zeroes all three; if `HasTemplate` (`0x004ae560`) fails, `KNpc::Load` returns `0` and `KNpcSet::Add` aborts spawn (`0x0049503b..0x00495052`).
  - In RustClient, `template.rs:143` skipping row 1 (`STR_G_MAN_STD`) is a Rust parser quirk (legacy `KNpcTemplate::Init` starts at `KTabFile` row 2, which is the first data row after the header). Preserve existing `template_id` numbering (`1..=N`) while indexing the 4 player body-type rows (`0..=3`) separately for player reaction lookups.
- **Legacy reaction interrupt & lockout rules (`KNpc::CanChangeDoing` & `KNpc::CanExecuteCommand`):**
  - **Incoming (`KNpc::CanChangeDoing` `0x0049ee20`, jump table `0x0049f47c` for `cmd - 2`):** `cmd 5` (Hurt) branches to `0x0049f44d` (returns `1`; interrupts any non-terminal state and clears movement targets). `cmd 6` (Block) and `cmd 7` (Dodge) branch to `0x0049f053` (`cmp [ecx+0xfc], 0; jne return 0` — accepted **only** when `m_Doing == 0` (`Stand`) and command queue empty; rejected during Walk/Run/Attack/Jump/Hurt).
  - **Outgoing (`KNpc::CanExecuteCommand` `0x0049fcc0`, jump table `0x004a0684` / index table `0x004a069c` for `m_Doing - 2`):** active `m_Doing == 2` (`Hurt`, index 0 → byte `0x00` → `0x0049ffa6`) returns `0` (blocks voluntary movement/attack until recovery finishes); active `m_Doing == 3` (`Block`, index 1 → byte `0x05` → `0x004a05b3`) and `m_Doing == 4` (`Dodge`, index 2 → byte `0x05` → `0x004a05b3`) fall through and **allow** voluntary movement/attack immediately (`blocks_client_move() == false`).
  - **Non-positive budgets:** `OnDoing` (`0x004a6b60` → `0x004a08b0`) checks signed `cur_frame >= total_frames` on the first tick after entry (`cur_frame = 0`), transitioning to `Stand` on tick 1 — equivalent to clamping scaled reaction durations to `>= 1` in Rust (`step_entity_fsm` uses `total_frames.max(1)`).

## Addendum (2026-12-13) — Synthetic `cmd 7 (0, 0)` replay vs. legacy `Jump { 0, 0 }` model (`TASK-22-84`)

- **Reproduce:** `cargo test -p jx2-world --test s2c_0x26_combat_reaction_tests synthetic_cmd7_replay_vs_legacy_jump_model -- --exact`
- **Observed test output (starting from `origin = (43702, 98115)` on map `207`, `jump_speed = 20`):**
  - **Pre-fix `NpcCommand::Jump { target_mps_x: 0, target_mps_y: 0 }`:** stepping `4`, `10`, `20`, and `30` ticks produces exact displacements `(-31, -74)`, `(-77, -185)`, `(-153, -370)`, and `(-230, -555)` — matching all four live-log hard-snap deltas in §1 and the earlier kinematic fit.
  - **Post-fix `S2C 0x26` `cmd_kind = 7` with `(param_x, param_y) = (0, 0)`:** enters stationary `NpcDoing::Dodge` (`target_mps = None`, `total_frames = 8` from `npcs.txt` player row), produces `(0, 0)` displacement across all `1..=30` ticks, and recovers to `NpcDoing::Stand` on tick `8`.
- **Status of `U-2`:** Remains **open** — this synthetic replay verifies the protocol/FSM fix under `(0, 0)` payloads, while live-incident wire packet capture is still required to confirm the exact packets received during the original `2026-12-13` recording.
