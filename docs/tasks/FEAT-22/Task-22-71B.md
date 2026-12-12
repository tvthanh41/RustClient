# TASK-22-71B: Prefer `PresentMode::Mailbox`, add `SoundBank` missing-SFX cache, and buffer diagnostic log I/O

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** None
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Items #10–#11 (`AutoVsync` 60→30 cliff, `SoundBank` PAK re-scans, unbuffered log `File` I/O)

## Goal
Eliminate the strict FIFO `60→30` FPS VSync cliff by preferring `PresentMode::Mailbox` when supported, cache missing/corrupt SFX hashes in `SoundBank`, and wrap the diagnostic log `File` in a `BufWriter` so main-thread logging does not stall frames on OS writes.

## STOP — report back, do not improvise, if:
- `wgpu` surface configuration tests assert `PresentMode::AutoVsync` explicitly even when `Mailbox` is available (check `crates/jx2-render/src/context.rs` callers/tests first).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `PresentMode::AutoVsync` in `crates/jx2-render/src/context.rs`, `SoundBank::clip_by_hash` in `crates/jx2-audio/src/bank.rs`, and `init_diagnostics` in `crates/jx2-screens/src/diagnostics.rs`.

## Steps
### Step 1 — `crates/jx2-render/src/context.rs`
1. Select `wgpu::PresentMode::Mailbox` when present in `surface_caps.present_modes`, falling back to `wgpu::PresentMode::AutoVsync`.

### Step 2 — `crates/jx2-audio/src/bank.rs`, symbol `SoundBank::clip_by_hash`
1. Add `missing: HashSet<u32>` on `SoundBank` and record failed/missing/corrupt clip hashes so subsequent lookups return immediately without re-scanning all PAKs or re-allocating error strings.

### Step 3 — `crates/jx2-screens/src/diagnostics.rs`, symbol `init_diagnostics`
1. Wrap the log `std::fs::File` in `std::io::BufWriter` (flushing explicitly on `WARN`/`ERROR` lines and `Drop`) so `INFO`/`DEBUG` logging does not execute synchronous OS `WriteFile` syscalls on every frame.
2. Verify/extend `crates/jx2-screens/tests/diagnostic_logging_tests.rs` so buffered log output is flushed cleanly on drop and error/warn events.

Run: `cargo test -p jx2-render --lib; cargo test -p jx2-audio --lib; cargo test -p jx2-screens --test diagnostic_logging_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/main.rs` (owned by `TASK-22-68C` / `TASK-22-70B`).

## Done when
- [x] `PresentMode::Mailbox` is preferred when supported (`crates/jx2-render/src/context.rs`).
- [x] `SoundBank::clip_by_hash` caches missing/corrupt hashes (`crates/jx2-audio/src/bank.rs`), and diagnostic log writes are buffered (`crates/jx2-screens/src/diagnostics.rs`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib`, `cargo test -p jx2-audio --lib`, and `cargo test -p jx2-screens --test diagnostic_logging_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib -p jx2-audio --lib -p jx2-screens --test diagnostic_logging_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-audio -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Preferred PresentMode::Mailbox with AutoVsync fallback in GraphicsContext, added SoundBank missing-SFX negative cache, and buffered diagnostic log File I/O with WARN/ERROR/Drop flush; tests 72+57+8+2 passed; clippy/fmt clean
