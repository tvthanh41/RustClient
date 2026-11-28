# Evidence: KUi layout archive inventory

- **Artifact:** D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak — 7,174,838 bytes — SHA-256 be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e
- **Date:** 2026-11-28
- **Confidence:** observed for the archive identity and parser output. Derived for consequences of archive identification and lookup.
- **Reproduce:** cargo test -p jx2-ui --test real_ui_pak_tests -- --nocapture
- **Used by:** [TASK-15-01](../tasks/FEAT-15/Task-15-01.md), [TASK-15-20](../tasks/FEAT-15/Task-15-20.md)

| ID | Source location | Observation |
| --- | --- | --- |
| A1 | ui_pak_entry_count_is_491 and layout_inventory_matches_measured_counts in [real_ui_pak_tests.rs](../../crates/jx2-ui/tests/real_ui_pak_tests.rs) | The archive has 491 indexed entries. The existing parser identifies 221 entries with one or more typed widget sections. Across those layouts it reports 5,657 sections, 3,705 typed sections, and 24 prototype sections. The run produced 36 warnings, none classed as severe by the parser. All seven archive tests ran with the local archive present and passed. |
| A2 | LayoutLoader::from_pak, from_docs, and find in [loader.rs](../../crates/jx2-ui/src/shell/loader.rs) | The current loader indexes entries by 32-bit hash and resolves explicitly registered aliases. Current prototype handling is covered by the archive test. A shared base.ini contract remains unverified. |
| A3 | P1 and P5 in [item room and equipment evidence](item-rooms-and-equipment.md) | Existing evidence distinguishes base and update archives for F3/F4. A single base archive count leaves update precedence unmeasured. |

The archive census tests the Rust parser against local input. It cannot establish that all layouts are reachable or that every runtime window has its own layout. The RTTI census is kept in the [KUi binary inventory](kui-type-and-config-inventory.md).
