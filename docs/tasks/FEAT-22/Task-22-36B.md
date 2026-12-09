# TASK-22-36B: Fit F5 tab labels inside their buttons and fill the route header and no-route text

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #4, F5 layout)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-36A (must be Completed; `skill_screen.rs` route flow shared)
- **Evidence:** [docs/evidence/f5-route-sync-and-chat-sysmsg.md](../../evidence/f5-route-sync-and-chat-sysmsg.md) — §2 (F5 tab labels overflow)

## Goal
Make `WndLabeledBtn` labels clip to their button and end in `..` when wider than it (`Phó Mật tịch` in `Width=57`, `Font=12`), and make the composed F5 show the active pad's `$WndSubTitle` / `$WndLabel` instead of the `Võ Đang Bút` placeholder. Also type the no-route pad's untyped `[TxtSubTitle]` / `[Info]` as `WndText` so their text draws.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- After Step 3 the composed `[Info]` widget is still not `WndText` in the built tree (the builder ignores `WidgetDef.class`); report the builder path.
- A previously green test in the `Done when` targets fails because another button label is now ellipsized; do not edit its expectation — report the widget and widths.

## Pre-flight
1. `git status` clean; on the branch above.
2. `git grep -n "fn emit_widget" -- crates/jx2-ui/src/render/draw_list.rs` and `git grep -n "pub(crate) fn compose_legacy_f5_layout" -- crates/jx2-screens/src` return 1 hit each.

## Steps
### Step 1 — `crates/jx2-ui/src/render/draw_list.rs`, symbol `emit_widget` + new `fit_label_text`
Import `use jx2_text::ELLIPSIS_TEXT;` and `use crate::layout::WndClass;` at top of file. Above `emit_widget` add:
```rust
// Kingsoft half-width cells with `..` suffix of `TGetLimitLenEncodedString`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §2.
fn fit_label_text(text: Arc<str>, limit: usize) -> Arc<str> {
    let units = |c: char| if u32::from(c) < 0x2E80 { 1 } else { 2 };
    if text.contains('<') || text.chars().map(units).sum::<usize>() <= limit { return text; }
    let budget = limit.saturating_sub(ELLIPSIS_TEXT.len());
    let (mut used, mut fitted) = (0, String::new());
    for c in text.chars() {
        used += units(c);
        if used > budget { break; }
        fitted.push(c);
    }
    fitted.push_str(ELLIPSIS_TEXT);
    fitted.into()
}
```
In `emit_widget`, inside `if !rect.is_empty() {` of the button branch, compute before `items.push(..)` and pass `text,` and `scissor: label_scissor,` in `UiTextCmd`:
```rust
                    let (text, label_scissor) = if matches!(widget.class, WndClass::WndLabeledBtn | WndClass::WndLabeledButton) {
                        let cell = usize::from(label.font / 2).max(1);
                        let limit = usize::try_from(widget.absolute.width).unwrap_or(0) / cell;
                        let bounds = RectI::new(widget.absolute.x, scissor.y, widget.absolute.width, scissor.height);
                        (fit_label_text(label.text, limit), bounds.intersect(&scissor))
                    } else { (label.text, scissor) };
```
Run: `cargo check -p jx2-ui` — Expect: compiles, 0 warnings.

### Step 2 — `crates/jx2-ui/tests/draw_list_tests.rs` (374 lines — extend)
Append (`labeled_button_label_is_ellipsized_and_scissored_to_the_button`):
```rust
#[test]
fn labeled_button_label_is_ellipsized_and_scissored_to_the_button() {
    let btn = "._WndType=WndLabeledBtn\n._Parent=Main\nTop=30\nWidth=57\nHeight=20\nFont=12\n";
    let tree = tree_from(&format!("[Main]\nWidth=300\nHeight=100\n[Tab]\n{btn}Left=170\n$Label=Phó Mật tịch\n[Fit]\n{btn}Left=5\n$Label=Mật tịch\n"));
    let list = build_draw_list(&tree);
    let text_of = |n: &str| { let id = tree.find(n).unwrap(); list.texts().find(|t| t.widget == id).cloned().unwrap() };
    let (tab, abs) = (text_of("Tab"), tree.widget(tree.find("Tab").unwrap()).unwrap().absolute);
    assert_eq!(tab.text.as_ref(), "Phó Mật..");
    assert_eq!((tab.scissor.x, tab.scissor.width), (abs.x, abs.width));
    assert_eq!(text_of("Fit").text.as_ref(), "Mật tịch");
}
```
Run: `cargo test -p jx2-ui --test draw_list_tests labeled_button` — Expect: 1 passed.

### Step 3 — `crates/jx2-screens/src/host/skill_screen.rs`, symbol `compose_legacy_f5_layout`
Change visibility to `pub fn`. In `for (i, sec) in pad.sections.iter().enumerate()`, after `let mut cloned = sec.clone();`, type untyped text nodes:
```rust
        if ["TxtSubTitle", "Info"].iter().any(|n| cloned.name.eq_ignore_ascii_case(n)) && !cloned.type_declared {
            cloned.class = WndClass::WndText; cloned.type_declared = true;
        }
```
Before `doc.root = Some(frame_head);` call `apply_pad_header_text(&mut doc, pad, pad_main_local);`, and define:
```rust
// Header text comes from active pad `[Main]` `$WndSubTitle`/`$WndLabel`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §2.
fn apply_pad_header_text(doc: &mut LayoutDoc, pad: &LayoutDoc, pad_main: Option<usize>) {
    for name in ["WndSubTitle", "WndLabel"] {
        let Some(idx) = find_section_ci(doc, name) else { continue };
        let value = pad_main.and_then(|m| pad.sections[m].explicit.get(&format!("${name}"))).cloned().unwrap_or_else(|| RawValue::text(""));
        let section = &mut doc.sections[idx];
        if let Some(resolved) = section.resolved.as_mut() { resolved.insert("$Text", value.clone()); }
        section.explicit.insert("$Text", value);
    }
}
```

### Step 4 — `crates/jx2-screens/src/host.rs`, `pub use skill_screen::{ .. }` (`~line 146`)
Export `compose_legacy_f5_layout`. Run: `cargo check -p jx2-screens` — Expect: compiles.

### Step 5 — NEW `crates/jx2-screens/tests/f5_route_layout_tests.rs`
```rust
use jx2_screens::host::compose_legacy_f5_layout;
use jx2_ui::{parse_layout, LayoutDoc, WndClass};
const FRAME: &[u8] = b"[MainHead]\n._WndType=WndImage\nWidth=460\nHeight=391\n[WndSubTitle]\n._WndType=WndText\n._Parent=MainHead\nWidth=96\n$Text=Placeholder\n[WndLabel]\n._WndType=WndText\n._Parent=MainHead\nWidth=12\n";
fn compose(pad: &[u8]) -> LayoutDoc { compose_legacy_f5_layout(&parse_layout(FRAME, 0xc6f2_4499), &parse_layout(pad, 0xdb79_3830), None) }
fn field(doc: &LayoutDoc, name: &str) -> (WndClass, String) {
    let s = doc.sections.iter().find(|s| &*s.name == name).expect("section");
    (s.class.clone(), s.explicit.get_text("$Text").map(|t| t.into_owned()).unwrap_or_default())
}
#[test]
fn pad_header_text_replaces_placeholder_and_no_route_text_is_typed() {
    let route = compose(b"[Main]\nWidth=220\n$WndSubTitle=Cai Bang Tinh Y\n$WndLabel=So\n");
    assert_eq!((field(&route, "WndSubTitle").1, field(&route, "WndLabel").1), ("Cai Bang Tinh Y".into(), "So".into()));
    let none = compose(b"[Main]\nWidth=220\n$WndSubTitle=Vo phai\n[TxtSubTitle]\nWidth=140\n$Text=Guide\n[Info]\nWidth=200\n$Text=Body\n");
    assert_eq!((field(&none, "WndLabel").1, field(&none, "TxtSubTitle"), field(&none, "Info").0), (String::new(), (WndClass::WndText, "Guide".into()), WndClass::WndText));
}
```
Run: `cargo test -p jx2-screens --test f5_route_layout_tests` — Expect: 1 passed.

## Do NOT touch
- `WorldEntity.route` / route sync (TASK-22-36A); `sync_legacy_f5_route_layout` body; `renderer.rs` / `jx2-text`; non-`WndLabeledBtn`/`Button` classes; F3 header (TASK-22-26-01).

## Done when
- [x] `Phó Mật tịch` on a `Width=57`, `Font=12` `WndLabeledBtn` draws `Phó Mật..` clipped to button rect; `Mật tịch` unchanged.
- [x] Composed F5 `[WndSubTitle]`/`[WndLabel]` `$Text` match active pad `[Main]` (empty if absent); no-route `[TxtSubTitle]`/`[Info]` are `WndText`.
- [x] Tests `labeled_button_label_is_ellipsized_and_scissored_to_the_button` and `pad_header_text_replaces_placeholder_and_no_route_text_is_typed` pass (callers: `ScreenHost::draw_list -> build_draw_list -> emit_widget`; `sync_legacy_f5_route_layout -> compose_legacy_f5_layout`).
- [x] Scoped tests pass: `cargo test -p jx2-ui --lib --test draw_list_tests --test item_screen_geometry_tests`; `cargo test -p jx2-screens --test f5_route_layout_tests --test skill_screen_tests --test f3_character_sheet_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui --lib --test draw_list_tests -- -D warnings`; `cargo clippy -p jx2-screens --lib --test f5_route_layout_tests -- -D warnings`; `cargo fmt -p jx2-ui -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n "Võ Đang Bút" -- crates/jx2-screens/src crates/jx2-ui/src` returns 0 hits; no write-only fields (`$Text` read by `text_spec`).

## Log (one line per work session, maximum 5)
- 2026-12-09: Added `fit_label_text` & button scissoring in `draw_list.rs`, exported `compose_legacy_f5_layout` with `TxtSubTitle`/`Info` `WndText` typing and `apply_pad_header_text`, and added `draw_list_tests` & `f5_route_layout_tests.rs`; `review-12-1` approved.
