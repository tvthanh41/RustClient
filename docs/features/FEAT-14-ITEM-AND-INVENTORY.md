# FEAT-14 — Item System, F4 Inventory, and F3 Equipment

| Field | Value |
| --- | --- |
| Feature | FEAT-14 |
| Priority | P1, core gameplay |
| Complexity | 8/10 |
| Legacy estimate | About 30 hours across six sessions. See the current task index for the revised work breakdown. |
| Legacy components | Kingsoft item catalog and item list, F4 bag, F3 equipment panel, and item tables |
| Target crate | jx2-item |

## Scope

- **Item catalog.** Load definitions for equipment, consumables, enhancement materials, gems, skill manuals, quest items, and currency-related items. Look up a definition using its category and detail fields. Preserve localized names, requirements, prices, and resource references. [Catalog evidence](../evidence/item-template-catalog.md)
- **Item instances.** Track each server item separately from its definition. Represent stack quantity, durability, enhancement, modifiers, eligibility, and maker or custom text when the selected profile supplies them. Use the matched tables and item category when interpreting modifier and enhancement fields. [Attribute evidence](../evidence/item-attributes-and-durability.md) · [Packet evidence](../evidence/item-sync-and-move-protocol.md)
- **F4 inventory and storage.** Present the inventory grid, additional bag pages, and supported storage rooms. Support selecting a free cell, moving and swapping items, and merging or splitting stacks through verified actions. Derive free capacity from the room state. Compute weight from the catalog when the corresponding rule is verified. [Room evidence](../evidence/item-rooms-and-equipment.md)
- **F3 equipment.** Show equipped items and eligibility. Cover weapons, armor, jewelry, accessories, cloaks, and mounts as their mappings are verified. Equip and unequip through the corresponding room operations and expose supported equipment effects to the character attribute view. [Equipment evidence](../evidence/item-rooms-and-equipment.md) · [Attribute evidence](../evidence/item-attributes-and-durability.md)
- **Item details.** Display a sized rich-text tooltip for the hovered item. Use verified fields for quality, durability, requirements, active or inactive modifiers, and vendor value. Support equipment comparison as a Rust presentation option when both items have comparable data. [Tooltip evidence](../evidence/item-tooltip-formatting.md)
- **Server synchronization.** Integrate the item codecs with the app session. Handle initial inventory population, subsequent item updates and removals, and the observed outcomes of move requests. Rebuild the view from confirmed server state at the verified session boundary. [Packet evidence](../evidence/item-sync-and-move-protocol.md)

## Rust integration

Keep template data and item instances separate. Use one owner for item identity and placement, with the bag and equipment views derived from it. Validate a complete proposed change before updating local state. Use the existing VFS, table loader, protocol dispatcher, app session, world attribute interfaces, and rich-text renderer at their respective boundaries.

The research covers the JX2-VIP-2022 repack and the identified offline server and archive profiles. The evidence files record which values apply to each profile and which gameplay behavior still needs observation.

## Implementation plan

The [FEAT-14 task index](../tasks/FEAT-14/INDEX.md) contains the task sequence, dependencies, and links to acceptance checks.
