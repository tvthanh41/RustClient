# TASK INDEX: FEAT-12 — Movement, A* Pathfinding & Position Sync

Task navigation and current counts only. Read the linked task document for requirements, dependencies, execution steps, and verification gates.

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-12-MOVEMENT-AND-PATHFINDING.md)

| Total tasks | Completed | In progress | Planned |
| :---: | :---: | :---: | :---: |
| 7 | 3 | 0 | 4 |

Counts include primary tasks and sub-tasks owned by this feature.

## Primary tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-01](Task-12-01.md) | Fix obstacle bitmask decoding and create jx2-nav ObstacleGrid (parent plan) | None | [x] Completed |
| [TASK-12-02](Task-12-02.md) | Implement KFindPath local obstacle avoidance and world tick integration | TASK-12-01 | [ ] Planned |
| [TASK-12-03](Task-12-03.md) | Implement 8-dir A* pathfinder, DDA smoothing, and AutoMoveController | TASK-12-01 | [ ] Planned |
| [TASK-12-04](Task-12-04.md) | Wire click-to-move input, C2S 0x24/0x23 emission, and local prediction | TASK-12-02, TASK-12-03 | [ ] Planned |
| [TASK-12-05](Task-12-05.md) | Implement smooth visual position reconciliation and E2E seam tests | TASK-12-04 | [ ] Planned |

## Task-12-01 sub-tasks

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-12-01-01](Task-12-01-01.md) | Fix ObstacleKind/ObstacleShape bitmask decoding and sub-cell queries in jx2-render | None | [x] Completed |
| [TASK-12-01-02](Task-12-01-02.md) | Create crates/jx2-nav crate and implement ObstacleGrid with two-layer barrier queries | TASK-12-01-01 | [x] Completed |
