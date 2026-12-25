# Planned Task Topology — Task Docs Still Needing Review

> **Scope:** every `[ ] Planned` task document under `docs/tasks/FEAT-*/` that has **not** yet passed a task-doc review. Companion file: [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) — the already-reviewed Planned tasks and the full dependency topology.
> **Generated:** 2026-12-24 from the live tree + git history on branch `docs/planned-task-topology` (refreshed after `TASK-15-42` split). Method: see §1 of the companion file.

## Queue summary

**1 task doc needs review**, in **1 feature** (FEAT-15: 1). Review it with `auto-task-doc-reviewer`.

```mermaid
flowchart TD
    TASK_15_43["TASK-15-43 (L15) — last remaining unreviewed Planned doc"]
```

## Review queue (dependency order)

Levels are from the full Planned subgraph (see companion file §3): L0 = no Planned dependencies. Run `/auto-task-doc-reviewer` (skill) per task — never batch a parent and its child in one pipeline run.

| # | Level | Task | Depends on | Created by (never review-hardened) |
|---:|---:|---|---|---|
| 1 | L15 | [TASK-15-43](tasks/FEAT-15/Task-15-43.md) — Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentic | [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md), [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md), [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md), [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md), [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md), [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) | `479b7786 docs(RESEARCH): complete R-12B (guild/tong, party, marriage, master-prentice & interactive actions parity, TASK-17-13, TASK-17-14, TASK-15-43)` |

## Per-task notes

- **[TASK-15-43](tasks/FEAT-15/Task-15-43.md)** (L15, FEAT-15): Wire PAK-Backed Guild/Tong Sub-Screens & UiTongTotem, Party Scroll, 11-Action Player Menu, Master-Prentice Refresh & Incoming Interactive Prompt (Origin: R-12B)

## After reviewing each task

- The doc-reviewer pipeline already syncs `FEAT-XX/INDEX.md` + `MASTER_TASK_INDEX.md` counts and downstream `Depends on` lines on split (skill Step 1 local xref sync).
- Move the reviewed task (or its replacement slice IDs) from this file to [`PLANNED_TASK_TOPOLOGY_REVIEWED.md`](PLANNED_TASK_TOPOLOGY_REVIEWED.md) in the same commit, and update the counts in both files.