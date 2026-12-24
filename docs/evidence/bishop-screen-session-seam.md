# Evidence: Bishop login and role-screen session seam

- **Artifact:** crates/jx2-net/examples/live_login.rs — 10,660 bytes — SHA-256 a8bc73cfa11593185f5742983239a9508a4b84de68c4eb52d55f83e88d14ef1c. Workspace source at 6619f34336fb538990c4157854d2ac0eca01d269.
- **Date:** 2026-11-28
- **Confidence:** observed for the codec source, example flow, and fixture test results. Live UI and server responses were unobserved during this research.
- **Reproduce:** cargo test -p jx2-protocol bishop
- **Used by:** [TASK-15-09](../tasks/FEAT-15/Task-15-09.md), [TASK-15-10](../tasks/FEAT-15/Task-15-10.md), [TASK-15-11](../tasks/FEAT-15/Task-15-11.md), [TASK-15-12-01](../tasks/FEAT-15/Task-15-12-01.md), [TASK-15-12-02](../tasks/FEAT-15/Task-15-12-02.md), [TASK-15-13](../tasks/FEAT-15/Task-15-13.md)

| ID | Source location | Observation |
| --- | --- | --- |
| L1 | bishop_login in [live_login.rs](../../crates/jx2-net/examples/live_login.rs), BishopLoginRequest::new_2021 and BishopVerifyResult::decode in [bishop.rs](../../crates/jx2-protocol/src/bishop.rs) | The example distinguishes Bishop authentication from connecting to the game server. The codec test exercises the account request and verification result. |
| L2 | main in live_login.rs, BishopRoleList, BishopEnterGameRequest, BishopEnterGameInfo, and [GameServerLoginRequest](../../crates/jx2-protocol/src/game_login.rs) | The example decodes a returned role list and requests entry for a selected role. The game-server request is built from the returned entry information. Use the decoded list length for selection rather than hard-coding a draft capacity. |
| L3 | BishopCreateRoleRequest / BishopCreateRoleResult in bishop.rs | The existing codec suite covers creation using the checked-in fixture bytes. The example exercises creation for an empty account. The behavior for all appearance parameters, deletion, and visual preview is unverified here. |

All ten filtered Bishop tests passed. This was a replay of checked-in fixtures. No live sign-in or traffic capture was performed.

- **U-1** — Deletion, extra create-role parameters and preview asset identity need separate contracts. [TASK-15-13](../tasks/FEAT-15/Task-15-13.md) owns the evidence decision and implements only the fixture-backed creation flow.

## Addendum (2026-11-29)

- **U-1 concrete follow-up probes and owners:**
  - `KUiNewPlayer` UI layout and 3D preview bindings (`z_unpacked.exe` `VA 0x008fc8e4`, cited in [kui-type-and-config-inventory.md](kui-type-and-config-inventory.md) `B2`): owned by `TASK-15-20`.
  - Bishop `C2S 0x22` (`BISHOP_OPCODE_DELETE_ROLE`) deletion body and non-default `BishopCreateRoleRequest` appearance params (`params != [3, 0, 0]`): owned by a follow-up Bishop RE probe (`TODO(FEAT-15-U1-BISHOP)` — static/dynamic trace of `KUiNewPlayer` / `KUiSelPlayer` callers of `SendData`).

## Addendum (2026-12-16) — R-18A Dynamic Password (S2C 0x8a / C2S 0x5d, 0x5e), SRD Clarification & DNS Resolution

See [`startup-auth-cipher-and-network-resilience.md`](startup-auth-cipher-and-network-resilience.md) for full binary/PAK/source anchors.

- **Bishop Dynamic Password 2FA (`KUiInputDynamicPassword`, `\ui\第三版\动态密码.ini` `0xedfa442b`, `ui.pak` `1,803` B):** Triggered by **`S2C 0x8a`** (`z_unpacked.exe` `0x622e26 -> 0x639ca0`, exact `10` bytes: `[0]=0x8a`, `[1]=show_last_error`, `[2]=try_times_left`, `[7..10]=series` copied up to 8 B). `Confirm` (`0x639400..0x639457`) sends **`C2S 0x5e`** (`33` bytes `0x21`: `[0x5e, sprintf("%s%s", series, input)[0..32]]`). `ReSend` (`0x6394a0..0x6394b4`) sends **`C2S 0x5d`** (`1` byte: `[0x5d]`). `Cancel` (`0x639768..0x6397a2`) returns to Login.
- **SRD clarification (not 2FA):** `SRD\ogsldr.dll` (`0x658302`, `CreateLseClient`, `LocalResourceCheck`, `CRCcode`) is Kingsoft's anti-cheat/local-resource CRC checker, not a 2FA mechanism, and is absent from the 2021 client (`0` hits). Hiding `*_SRD` widgets in `login.rs:1035-1049` is correct.
- **DNS hostname endpoints:** Legacy `rainbow.dll` imports `WS2_32.dll` ordinal 52 (`gethostbyname`, `6` xrefs `0x100087a4..0x10015ee8`) alongside ordinal 11 (`inet_addr`); Rust `install_root.rs:236-273, 496-497, 584` (`RealmEntry.addr: SocketAddr`) rejects DNS hostnames. Owned by `TASK-04-07-01` (`NetworkSession::connect_host`) and `TASK-15-48-01` (`ServerEndpoint`).
- **IdentifyMode:** `enable_identify_only` hardcoded at `bishop_session.rs:570` matches legacy `rainbow.dll:0x100037ee` (`IdentifyMode = 1`, generator `0x10009280`, `verify = NULL`); `TASK-15-48-01` replaces the raw hardcode with an explicit `SessionSecurityMode` defaulting to `IdentifyOnly`.
- **Used by:** [R-18A](../tasks/RESEARCH/R-18A.md), [TASK-04-07-01](../tasks/FEAT-04/Task-04-07-01.md), [TASK-04-07-02](../tasks/FEAT-04/Task-04-07-02.md), [TASK-15-48-01](../tasks/FEAT-15/Task-15-48-01.md), [TASK-15-48-03](../tasks/FEAT-15/Task-15-48-03.md).
