# TASK-22-70D: Eliminate ~20,000–35,000 per-frame UI heap allocations in `PropertyBag`, `moving_image_spec`, `UiTree::find`, and `draw_list::visit`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-70B](Task-22-70B.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #8 (`PropertyBag::get`, `moving_image_spec`, `UiTree::find`, `draw_list::visit` allocs)

## Goal
Eliminate ~20,000–35,000 per-frame `String` and `Vec` heap allocations across `jx2-ui` by making `PropertyBag::get` and `moving_image_spec` zero-alloc on hot paths, indexing `UiTree` widget names for O(1) `find`, and traversing `draw_list::visit` via arena links without child `Vec` allocations.

## STOP — report back, do not improvise, if:
- `UiTree` mutates widget names or reparents/removes widgets outside existing builder/insertion methods without updating `name_index` (verify all mutation methods on `UiTree` so `name_index` stays 100% consistent).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `PropertyBag::get` (`crates/jx2-ui/src/layout/model.rs`), `moving_image_spec` (`crates/jx2-ui/src/widgets/image.rs`), `UiTree::find` (`crates/jx2-ui/src/tree/mod.rs`), and `visit` (`crates/jx2-ui/src/render/draw_list.rs`).

## Steps
### Step 1 — `crates/jx2-ui/src/layout/model.rs`, symbol `PropertyBag::get`
1. Perform ASCII case-insensitive key lookup using a `[u8; 64]` stack buffer for `key.len() <= 64` (falling back to heap `String` only for longer keys), eliminating `key.to_ascii_lowercase()` heap allocations on every property read.

### Step 2 — `crates/jx2-ui/src/widgets/image.rs`, symbol `moving_image_spec` (and `Widget` if needed)
1. Replace `entry.key.to_ascii_lowercase()` with zero-alloc `entry.key.len() > 6 && entry.key.as_bytes()[..6].eq_ignore_ascii_case(b"_image")` (or `entry.key.as_bytes().get(..6)` check), and cache `has_moving_image: bool` at widget construction/mutation so static sprites return `None` in O(1).

### Step 3 — `crates/jx2-ui/src/tree/mod.rs` & `crates/jx2-ui/src/render/draw_list.rs`, symbols `UiTree::find`, `visit`
1. Maintain a `name_index: HashMap<String, WidgetId>` on `UiTree` (kept in sync on insert/rename/remove) so `UiTree::find` is O(1).
2. Traverse widget children in `draw_list::visit` using `UiTree` arena child/sibling links (`first_child` / `next_sibling`) without allocating a temporary `Vec<WidgetId>` per widget.

Run: `cargo test -p jx2-ui --test draw_list_tests --test tree_tests --test ini_tests --test layout_engine_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/tests/shell_tests.rs` (> 1,600 lines — run only, do not append).

## Done when
- [x] `PropertyBag::get`, `moving_image_spec`, `UiTree::find`, and `draw_list::visit` eliminate per-lookup `String` and `Vec` allocations.
- [x] Scoped tests pass: `cargo test -p jx2-ui --test draw_list_tests --test tree_tests --test ini_tests --test layout_engine_tests --test hit_test_alloc_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --test draw_list_tests --test tree_tests --test ini_tests --test layout_engine_tests -- -D warnings` and `cargo fmt -p jx2-ui -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added 64-byte stack-buffer lowercase lookup in PropertyBag::get and UiTree::find, cached PropertyBag::has_moving_image + zero-alloc _ImageNN parsing in moving_image_spec, O(1) UiTree::name_index (synced on build/remove_subtree), and arena sibling-link traversal in draw_list::visit; tests 96 passed (lib widgets::image 7 + 5 scoped integration suites 89); clippy/fmt clean
