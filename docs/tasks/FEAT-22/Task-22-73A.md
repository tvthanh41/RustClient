# TASK-22-73A: Item descriptions, book attributes and durability display

- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-25-02](Task-22-25-02.md), [TASK-22-59A](Task-22-59A.md)
- **Evidence:** [Catalog, durability and permissions](../../evidence/item-tooltip-formatting.md#addendum-2026-12-12--catalog-durability-and-permissions), [book sync](../../evidence/f5-book-appendices-and-subbook.md)

## Goal

Show available descriptions and suppress misleading durability and affix lines in F3/F4 while preserving equipment behavior.

## STOP conditions

- If another selected archive profile repurposes column [20] or changes the book layout, record the profile and conflicting key in evidence before widening the rule.

## Pre-flight

1. Check the branch and working tree. Trace `parse_table_into` through `ItemCatalog` and `resolve_item_attributes` into `build_item_tooltip_lines`.
2. Search for `description()|ItemTemplate::description|ItemDurability::Known|resolved_book|Độ bền` across callers and tests.

## Steps

1. In `jx2-item/src/catalog.rs`, decode and trim [20] for every accepted key. Keep missing and blank descriptions absent. Preserve the separate defense guard and pearl fields. Update the obsolete guard comment.
2. In `jx2-item/src/attributes.rs`, distinguish both genre-zero book details before interpreting the overlapping bytes. Return `ItemDurability::Unknown` and empty raw and formatted affix lists for books. Preserve their original details for `BookItemDetails::from_raw`.
3. In `jx2-ui/src/item_screen.rs`, apply the documented durability visibility checks before drawing a known value. Keep these display exclusions independent of broken-item damage and affix calculations. Preserve the red broken state on identified ordinary equipment.
4. Update the conflicting pearl, ring, usable, book and unidentified fixtures. Use nonempty descriptions and book bytes that would otherwise resolve to real affixes. Check the same bytes on ordinary equipment as a positive control.

## Do NOT touch

- Attribute table header detection, packet decoding, skill registration or book progression.
- Shared formatting, permission evaluation, duration and socket name presentation belong to [TASK-22-73B](Task-22-73B.md).

## Done when

- [ ] `item_catalog_tests` checks all 29 selected headers, decoded examples across genres, missing and blank cells, and unchanged defense and pearl values.
- [ ] `item_attribute_tests` verifies both book details preserve sockets and mastery without durability or affixes. Ordinary affixes and broken damage behavior remain covered.
- [ ] F3/F4 tooltip tests assert visible descriptions, absence of spurious lines for books and all documented durability exclusions, and visible durability on eligible controls including detail 0x6c.
- [ ] Run affected library and integration tests for `jx2-item` and `jx2-ui`, including the above targets and `item_tooltip_tests`. Run the ignored catalog and attribute checks using the documented client root. Check affected downstream consumers, scoped Clippy with warnings denied and formatting per [Quality Gate §8](../../ENGINEERING_QUALITY_GATE.md).

## Log

- 2026-12-12 — Reviewed the specification against decoded tables, display branches and existing fixtures.
