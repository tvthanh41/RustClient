# TASK-22-73C: Equipped Book Skills in Selection, F5 and Casting

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-73A](Task-22-73A.md)
- **Evidence:** [Skill activation and client data](../../evidence/book-skill-activation-and-max-level.md) — 2026-12-12 addenda, [book sync](../../evidence/f5-book-appendices-and-subbook.md), [learned levels](../../evidence/combat-learned-skill-sync.md).

## Goal

Make eligible main and sub-book grants available to the existing skill consumers. Keep learned levels and modifiers authoritative and separate from equipment-derived state.

## STOP — report back, do not improvise, if

- A live conflict between learned and equipped IDs or two books requires an unverified event order or restoration rule. Record the sequence and resulting levels in the activation evidence before choosing precedence.
- A nonzero current-level adjustment or actor-specific skill limit is needed but its source cannot be mapped. Trace the B6 calculation before claiming adjusted-level parity.
- A captured book cast contradicts the existing attack format.

## Pre-flight

1. Check the branch and clean working tree. Trace the eligibility, selection and validation callers listed in the activation addendum.
2. Locate sibling tests with `rg -l 'equipped_book_view|evaluate_equip_requirements|right_skill_candidates|validate_cast|request_cast|miji_skill_id|SkillDef' crates`.

## Steps

1. In `jx2-item/src/catalog.rs`, parse both skill tokens for both book details, preserving the primary accessor. In `jx2-combat/src/data/skill_def.rs`, load the signed Route column alongside Style1. Keep skill Type for selection and casting.
2. In `jx2-app/src/game_session.rs`, reuse `EquipmentView` and the equip requirements evaluator for `EquipmentSlot::new(0x0b)` and `EquipmentSlot::new(0x09)`. Correct `WorldEquipSkillLookup` to use Style1. Evaluate sub-book prerequisites before applying that book's grant.
3. Derive one effective roster from learned state and eligible equipped items. Use `BookItemDetails::book_skill_level` for both IDs. Apply the corrected B4–B5 insertion, route, replacement, delta and removal rules independently. Reconcile equip, replacement, unequip, item refresh, eligibility changes, learned updates and session reset without accumulating duplicate grants. Revalidate stale selections and bindings, preserving the default attack.
4. Use the same effective levels for L/R candidates and selection, `resolve_learned_skill_level`, `trigger_quickbar_slot`, cooldowns, `check_cast` and the roster passed to `validate_cast`. Preserve normal skill, target, equipment, resource and cooldown gates. Verify packet emission through `request_cast`.
5. In `equipped_book_view` and `jx2-screens/src/host/skill_screen.rs`, retain the primary icon at zero level and use the current level for F5 display, hover and eligible interaction. Check selector, QuickBar and skill-bar hover paths for direct learned-only reads. Preserve book practice and the existing `next_level_practice(particular, current_level)` call.

## Do NOT touch

- Protocol layouts, item tooltip rendering, or book progression rules.

## Done when

- [x] `book_template_grants_two_skills` loads a two-ID template and a matching item sync without a learned packet. Both IDs reach the roster, only eligible skills reach the selectors, and a missing primary does not suppress a valid secondary.
- [x] `subbook_style_and_route_gates` distinguishes Style1 from Type, tests prerequisite levels 9 and 10, and covers mismatched route, zero mastery, missing details and invalid levels.
- [x] `book_grants_follow_equipment_and_sync` covers repeated sync, replacement, level changes, delta versus replacement, removal, preserved server state and session reset. Include a lower replacement level to catch highest-level merging.
- [x] `book_skill_cast_and_cooldown` uses an eligible actor and target, observes the queued `0x23` attack ID and level, then verifies cooldown rejection and no further attack after unequip.
- [x] `f5_book_skill_selection_and_quickbar` drives the actual screen through hover, selection, binding and use, then verifies the inactive state after loss of eligibility.
- [x] Run affected library and integration tests, scoped Clippy with warnings denied, formatting and downstream checks per [Quality Gate §8](../../ENGINEERING_QUALITY_GATE.md#8-definition-of-done--scoped-verification-policy-replacing-full-suite-per-task-runs). Include item eligibility, combat validation, app cast/QuickBar and screen F5/HUD siblings.

## Log (one line per work session, maximum 5)

- 2026-12-12 — Reviewed the specification and corrected skill sources, level handling, production callers and test coverage.
- 2026-12-12: 4 Neon — Implemented dual book skill parsing, signed Route loading, derived effective skill roster with B4-B5 gates/reconciliation, F5/QuickBar/cast wiring, and 5 required tests; tests 162 passed (4 ignored); clippy/fmt clean.
- 2026-12-12: 4 Neon — fix iteration 1: expanded prev_effective_roster guard (NpcTagValueSync, PlayerRebornSync, SyncTaskValue 0x602, local NpcNormalSync; removed PlayerAttr2Sync), switched hit_f5_info to effective_skill_level, added regression tests, and ran skill_bar_hud_tests, quickbar_item_icons_tests, combat_skill_catalog_tests; tests 180 passed (4 ignored); clippy/fmt clean.
