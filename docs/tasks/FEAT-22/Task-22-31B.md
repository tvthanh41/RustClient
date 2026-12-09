# TASK-22-31B: Add rate-safe trace points for session, protocol, item/NPC/move rejections, resize, and asset fallbacks

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — diagnostics)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-31A (must be Completed; `main.rs`, `diagnostics` module and subscriber helpers come from it)
- **Evidence:** [docs/evidence/hud-autoalign-and-client-logging.md](../../evidence/hud-autoalign-and-client-logging.md) — §3 items 3, 4

## Goal
Make the log of one live session show login, GameServer lifecycle, sent/received packets, local rejections, resolution changes and asset fallbacks. INFO marks state transitions, WARN marks failures once per key, DEBUG carries per-tick traffic.

## STOP — report back, do not improvise, if:
- A snippet does not match its anchor symbol, or a `Cargo.toml` edit seems necessary (none is: `jx2-app` and `jx2-screens` already depend on `tracing`; `tracing-subscriber` is a normal dependency of `jx2-screens`).
- `GameSession::feed_tcp_frame` emits any other `WARN` for the frame `[0x30,1,2,3,4,5,6]` (the seam test counts exactly one).

## Pre-flight
1. `git status` clean (except docs); on the branch above; `git grep -n "pub fn build_subscriber" -- crates/jx2-screens/src/diagnostics.rs` returns 1 hit.
## Steps
### Step 1 — `crates/jx2-screens/src/game_transport.rs`, `GameServerTransport::connect`
After `let addr = SocketAddr::from(...);` add: `tracing::info!(attempt_id, %addr, "GameServer connecting");`

### Step 2 — `crates/jx2-screens/src/host.rs`, symbols `handle_login_submit`, `ScreenHost::tick` (Bishop and `game_transport.poll()` loops)
Insert as the first statement of each arm (never log passwords or the enter-game `token`):
- `SubmitAttempt::Ready(realm, ..)`: `tracing::info!(realm = %realm.name, addr = %realm.addr, "login submitted");`
- `BishopEvent::AuthFailed`: `tracing::warn!(?result_code, %message, "Bishop auth failed");` · `AuthVerified`: `tracing::info!("Bishop auth verified");`
- `BishopEvent::RoleList`: `tracing::info!(role_count = roles.len(), "Bishop role list received");` · `EnterGameFailed`: `tracing::warn!(%message, "Bishop enter-game failed");`
- `BishopEvent::EnterGameInfo`: `tracing::info!(ip = %std::net::Ipv4Addr::from(info.game_ip), port = info.game_port, "Bishop enter-game info; connecting GameServer");` and in its `else if let Err(err) = self.game_transport.connect(..)` branch first line `tracing::warn!(%err, "GameServer connect rejected");`
- `GameTransportEvent::Failed`: `tracing::warn!(%message, "GameServer connection failed");` · `Connected`: `tracing::info!(initial_len = initial_frame.len(), "GameServer connected");` · in `if let Err(err) = init_result {` first line `tracing::warn!(%err, "world init failed");` (the existing `Disconnected` warn stays).

### Step 3 — `crates/jx2-screens/src/host.rs`, `ScreenHost::tick`, C2S drain (`for packet in world.session.drain_outbound_packets()`)
Replace the `if let Ok(bytes) = ... { let _ = ...send_frame(...); }` body with (keepalive at the bottom of the block stays silent):

```rust
                        match self.protocol_dispatcher.encode_c2s(&packet) {
                            Ok(bytes) => {
                                let (opcode, len) = (packet.opcode(), bytes.len());
                                if matches!(packet, ClientPacket::SyncTime { .. } | ClientPacket::NpcCommandSync(_)) {
                                    tracing::debug!(opcode, len, "C2S sent");
                                } else {
                                    tracing::info!(opcode, len, "C2S sent");
                                }
                                if !self.game_transport.send_frame(bytes.to_vec()) {
                                    tracing::warn!(opcode, "C2S dropped: GameServer channel closed");
                                }
                            }
                            Err(err) => tracing::warn!(opcode = packet.opcode(), ?err, "C2S encode failed"),
                        }
```
Packet bodies are deliberately not logged (`CommonInputString` may carry secrets).

### Step 4 — `crates/jx2-app/src/game_session.rs`, symbols `GameSession`, `feed_network_frame_inner`
1. `use std::collections::VecDeque;` → `use std::collections::{HashSet, VecDeque};`; add field `warned_unknown_s2c: HashSet<u8>,` to `GameSession` and `warned_unknown_s2c: HashSet::new(),` to `with_game_loop`.
2. Add before `fn feed_network_frame_inner` and call `self.trace_s2c_packet(&packet, frame.len());` right after the `let packet = match self.sim.dispatcher.decode_s2c(frame) { .. };` block:
```rust
    // Traffic stays at debug; transitions are info; an unparsed opcode warns once per session.
    fn trace_s2c_packet(&mut self, packet: &ServerPacket, frame_len: usize) {
        match packet {
            ServerPacket::RawUnknown { opcode, payload } => {
                if self.warned_unknown_s2c.insert(*opcode) {
                    tracing::warn!(opcode = format_args!("{opcode:#04x}"), len = payload.len() + 1, "S2C opcode has no parser");
                }
            }
            ServerPacket::SyncWorld(p) => tracing::info!(subworld_id = p.subworld_id, region_id = p.region_id, "S2C SyncWorld"),
            ServerPacket::SyncEnd => tracing::info!(learned_skills = self.sim.world.local_skills.learned_levels().count(), "S2C SyncEnd"),
            ServerPacket::OpenUiSync(p) => tracing::info!(ui_id = p.ui_id, param = p.param, "S2C OpenUiSync"),
            ServerPacket::ItemMoveRejected(_) => tracing::warn!("S2C ItemMoveRejected"),
            other => tracing::debug!(opcode = other.opcode(), len = frame_len, "S2C packet"),
        }
    }
```
3. NPC dialog: in the `PlayerShowChatDialogView::Talk` arm add `tracing::info!("NPC Talk dialog opened");` before `open_talk`; in the `Say` arm add `tracing::info!(dialog_param, "NPC Say dialog opened");` before `open_say_standard`; in `npc_dialog_confirm_option` after `let pkt = ...?;` add `tracing::info!(index, opcode = pkt.opcode(), "NPC dialog option confirmed");`.
4. Add a free fn next to `request_use_bag_item`'s module and replace `return false;` as listed:
```rust
fn reject_local(action: &'static str, item_id: u32, reason: &'static str) -> bool {
    tracing::info!(action, item_id, reason, "item request rejected locally");
    false
}
```
`request_use_bag_item` (10 returns, source order → `return reject_local("use", item_id, R);`, R = `"bag sort active"`, `"no item session"`, `"move pending"`, `"unknown item"`, `"not in bag"`, `"no bag room"`, `"cell outside bag"`, `"item disabled"`, `"genre not usable"`, `"C2sUseItem rejected"`). `request_item_move_inner` (11 returns, source order → `action "move"`): `"no item session"`, `"move pending"`, `"unknown item"`, `"same cell or swap scratch"`, `"stall-buy room"`, `"seller stall locked"`, `"storage coord invalid"`, `"no target room"`, `"target outside room"`, `"equip column not 0"`, `"equip not allowed"`.
5. `request_click_move`: first `return false;` → `tracing::debug!("click-move ignored: no local player"); return false;`; the gate `return false;` → `tracing::info!(?doing, immobilize_root, attr_c2, "click-move blocked by local state"); return false;`.
6. `sync_reconciler_events`, before `self.reconciler.apply_events(events);`:
```rust
        let local_dw_id = self.local_player_dw_id();
        for e in events.iter().filter(|e| e.kind == ReconcileKind::HardSnap) {
            if Some(e.dw_id) == local_dw_id {
                tracing::info!(old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped the local player");
            } else {
                tracing::debug!(dw_id = e.dw_id, old_mps = ?e.old_mps, new_mps = ?e.new_mps, "server hard-snapped entity");
            }
        }
```
Run: `cargo check -p jx2-app -p jx2-screens` — Expect: compiles, 0 warnings; `git grep -c "reject_local(" -- crates/jx2-app/src/game_session.rs` is `22`.

### Step 5 — `crates/jx2-screens/src/main.rs`, `WindowEvent::Resized` arm and `ScreenApp::init_login`
Replace the arm's first statement with `let size_changed = active.surface_size != (new_size.width, new_size.height);` + the original assignment + `if size_changed { tracing::info!(width = new_size.width, height = new_size.height, "window resized"); }`. Wrap the `LiveSettingsSink::new` closure body: `move |mode, (w, h)| { tracing::info!(?mode, width = w, height = h, "options: apply display settings"); win_ref.borrow_mut().apply_display_settings(mode, w, h) }`.

### Step 6 — `crates/jx2-screens/src/world_renderer.rs` and `src/role_preview.rs`
- `world_renderer.rs`: add to the `WorldGpuRenderer` impl `fn note_missing_texture(&mut self, hash: u32, why: &'static str) { if self.missing_textures.insert(hash) { tracing::warn!(texture_hash = format_args!("{hash:#010x}"), why, "texture fallback"); } }`. Replace `self.missing_textures.insert(..)` with `self.note_missing_texture(.., why)` at: `render_world` `if !uploaded` (`hash`, `"entity texture missing or undecodable"`); `resolve_missile_texture` — `.spr` branch (`tex_hash`, `".spr frame 0 upload failed"`), `.3e` no emitter path (`raw_hash`, `".3e has no emitter spr"`), `.3e` zero hash (`raw_hash`, `".3e spr hash is 0"`), `.3e` upload failure (`tex_hash`, `".3e spr upload failed"`; its `raw_hash` insert stays), tail (`jx2_vfs::hash_bytes(sfx_raw)`, `"unsupported missile sfx extension"`). In `render_world` replace `let _ = sync_region_textures_to_atlas(..);` with `let uploaded = sync_region_textures_to_atlas(..); tracing::info!(map_id = ?grid.map_id(), uploaded, "terrain textures uploaded");`.
- `role_preview.rs`: add `fn note_missing_asset(&mut self, path: &str, why: &'static str, err: &dyn std::fmt::Display) { if self.missing_textures.insert(hash_gbk_path(path)) { tracing::warn!(path, why, error = %err, "role preview asset fallback"); } }`. In `load_mesh_and_material` replace the two `tracing::warn!` blocks with `self.note_missing_asset(mtl_path, "material unreadable; flat material used", &err);` and replace the `mesh_bytes`/`mesh` lines with `let mesh = match read_vfs_gbk(vfs, mesh_path).map_err(|e| e.to_string()).and_then(|b| MeshFile::parse(&b).map_err(|e| e.to_string())) { Ok(m) => Arc::new(m), Err(err) => { self.note_missing_asset(mesh_path, "mesh unreadable; model skipped", &err); return None; } };`.

### Step 7 — NEW `crates/jx2-screens/tests/diagnostic_logging_tests.rs`
Uses the real client folder like `chat_screen_tests.rs`. Imports: `std::{io::Write, path::Path, sync::{Arc, Mutex}}`, `jx2_app::GameSession`, `jx2_screens::diagnostics::{build_log_filter, build_subscriber}`, `jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem}`, `jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE}`, `tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriter}`.
```rust
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);
impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.lock().unwrap().extend_from_slice(b); Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
impl<'a> MakeWriter<'a> for Capture { type Writer = Capture; fn make_writer(&'a self) -> Capture { self.clone() } }
fn session() -> GameSession {
    let root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    assert!(root.exists(), "real client folder missing: {}", root.display());
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    for pak in ["update_c.pak"].into_iter().chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied()) {
        vfs.add_package(PakArchive::open(&root.join("data").join(pak)).unwrap_or_else(|e| panic!("cannot open {pak}: {e}")));
    }
    GameSession::new(WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation must initialize"))
}
#[test]
fn unknown_s2c_opcode_warns_once_per_session_and_names_the_opcode() {
    let capture = Capture::default();
    let sub = build_subscriber(BoxMakeWriter::new(capture.clone()), build_log_filter(None, None, None).targets);
    let mut session = session();
    tracing::subscriber::with_default(sub, || {
        for _ in 0..2 {
            let summary = session.feed_tcp_frame(&[0x30u8, 1, 2, 3, 4, 5, 6]);
            assert_eq!((summary.packets_split, summary.packets_failed), (1, 0));
        }
    });
    let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let warns: Vec<_> = log.lines().filter(|l| l.contains("WARN")).collect();
    assert_eq!(warns.len(), 1, "log was: {log}");
    assert!(warns[0].contains("0x30"), "{}", warns[0]);
}
```
Run: `cargo test -p jx2-screens --test diagnostic_logging_tests` — Expect: 1 passed, 0 failed.
## Do NOT touch
- `jx2-protocol`, `jx2-net`, `jx2-world` (no calls added); any `Cargo.toml`; the existing `tracing::*!` calls (`Disconnected`, `feed_tcp_frame` split/decode warns); `diagnostics.rs` (TASK-22-31A).

## Done when
- [x] A live session log shows `login submitted`, `Bishop role list received`, `GameServer connecting/connected`, `S2C SyncWorld`/`SyncEnd`, `C2S sent`, `window resized`, and one `S2C opcode has no parser` per unknown opcode.
- [x] Test `unknown_s2c_opcode_warns_once_per_session_and_names_the_opcode` passes (production caller: `ScreenHost::tick -> GameSession::feed_tcp_frame -> trace_s2c_packet`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --test diagnostic_logging_tests --test client_bootstrap_tests --test world_gpu_composite_tests --test role_preview_tests` and `cargo test -p jx2-app --test session_burst_handshake_tests --lib`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib -- -D warnings`; `cargo clippy -p jx2-screens --lib --bin jx2-client --test diagnostic_logging_tests -- -D warnings`; `cargo fmt -p jx2-app -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "let _ = sync_region_textures_to_atlas" -- crates` returns 0 hits; every `missing_textures.insert` in `world_renderer.rs`/`role_preview.rs` is inside `note_missing_*` or paired with one.
- [x] No field/state is written but never read (`warned_unknown_s2c` is read by `insert` in `trace_s2c_packet`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Added rate-safe INFO/WARN/DEBUG trace points across `game_transport.rs`, `host.rs`, `game_session.rs`, `main.rs`, `world_renderer.rs`, `role_preview.rs` and `diagnostic_logging_tests.rs`; `review-2-1` approved.
