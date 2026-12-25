# Planned Task Topology — Already Reviewed Task Docs

> **Scope:** every `[ ] Planned` task document under `docs/tasks/FEAT-*/` whose doc has already passed a task-doc review (the `auto-task-doc-reviewer` pipeline). Companion file: [`PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md`](PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md) — the Planned tasks still awaiting doc review, in dependency order.
> **Generated:** 2026-12-25 from the live tree + git history on branch `docs/task-doc-review-remaining` (all `169` Planned task docs reviewed; refreshed after final `TASK-15-43` split). Method: see §1.

## 1. How "already reviewed" was determined (reproducible)

No task doc carries an in-file `Reviewed:` field (0/169 Planned docs contain the word "reviewed"), so review status was recovered from **git history**, which is where the doc-reviewer skill records its work:

| Class | Evidence in git history | Meaning | Count |
|---|---|---|---:|
| `REVIEWED_DIRECT` | a `clarify and harden TASK-XX for entry-level execution` commit names the task | Individually reviewed/hardened after creation (strongest evidence) | 9 |
| `REVIEWED_SPLIT` | the file was **created** by a `docs(FEAT-XX): split TASK-<parent> into atomic sub-tasks…` commit | Reviewed as a slice of that split (staged facts→draft→verify pipeline, swarm-audited in `full` mode) | 158 |
| `REVIEWED_SPLIT_MCPONLY` | split commit subject carries `(MCP-only, not swarm-audited)` | Reviewed by the MCP pipeline only; **no swarm diff audit** — re-audit recommended before execution | 2 |
| `NEEDS_REVIEW` | created by a research/planning/`feat` commit, no harden/split commit ever named it | Not yet doc-reviewed → see companion file | 0 |

Reproduce: for each Planned file, `git log --diff-filter=A --follow -- <file>` (creation commit) and `git log --grep=<TASK-ID>` (harden commits naming it).

> [!NOTE] **Limits of this classification.** `REVIEWED_SPLIT` proves the doc was reviewed **at split time**; it does not re-verify anchors against today's `crates/` code. If an upstream task landed code changes after the split, the downstream doc's `STOP`/pre-flight checks are the safety net — treat those as mandatory, not boilerplate.

## 2. Totals

- Planned task docs (header `[ ] Planned`, excluding non-task reports such as `Task-08-07-report.md`): **169** (all match `MASTER_TASK_INDEX.md`)
- Already reviewed: **169** (9 direct-harden + 158 by-split + 2 by-split/MCP-only)
- Still needs doc review: **0** — [docs/PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md](PLANNED_TASK_TOPOLOGY_NEEDS_REVIEW.md)

### Per-feature summary

| Feature | Planned | Reviewed | Needs review |
|---|---:|---:|---:|
| FEAT-02 | 1 | 1 | 0 |
| FEAT-05 | 17 | 17 | 0 |
| FEAT-06 | 4 | 4 | 0 |
| FEAT-07 | 8 | 8 | 0 |
| FEAT-08 | 3 | 3 | 0 |
| FEAT-09 | 1 | 1 | 0 |
| FEAT-10 | 12 | 12 | 0 |
| FEAT-11 | 8 | 8 | 0 |
| FEAT-12 | 4 | 4 | 0 |
| FEAT-13 | 10 | 10 | 0 |
| FEAT-14 | 13 | 13 | 0 |
| FEAT-15 | 65 | 65 | 0 |
| FEAT-16 | 6 | 6 | 0 |
| FEAT-17 | 10 | 10 | 0 |
| FEAT-18 | 5 | 5 | 0 |
| FEAT-19 | 1 | 1 | 0 |
| FEAT-21 | 1 | 1 | 0 |

## 3. Dependency topology (Planned subgraph)

Edges are the `Depends on:` IDs. Dependencies on Completed tasks are treated as satisfied and do not create levels; only Planned→Planned edges order the queue. Result: **231 Planned→Planned edges, 0 dangling task-file references** (every linked task file exists), longest chain **18 levels deep** (L0→L17).

```mermaid
flowchart LR
    FEAT05["FEAT-05 protocol<br/>17 reviewed"] --> FEAT17["FEAT-17 chat/guild/trading<br/>10 reviewed"]
    FEAT10["FEAT-10 DawnUI<br/>12 reviewed"] --> FEAT15["FEAT-15 UI screens<br/>65 reviewed"]
    FEAT14["FEAT-14 items<br/>13 reviewed"] --> FEAT15
    FEAT16["FEAT-16 dialogs/quests<br/>6 reviewed"] --> FEAT15
    FEAT07["FEAT-07 sprites/paperdoll<br/>8 reviewed"] --> FEAT15
    FEAT11["FEAT-11 world sim<br/>8 reviewed"] --> FEAT15
    FEAT18["FEAT-18 Lua<br/>5 reviewed"] --> FEAT02["FEAT-02 loop<br/>1 reviewed"]
    FEAT15 --> FEAT17
    FEAT06["FEAT-06 map/render<br/>4 reviewed"] --> FEAT15
    FEAT13["FEAT-13 combat<br/>10 reviewed"] --> FEAT15
```

### Execution levels (topological order within the Planned subgraph)

Within a level, tasks are mutually independent (no Planned→Planned dependency between them) and can be taken in any order. *Reviewed* = in this file.

| Level | Tasks |
|---:|---|
| L0 | [TASK-05-16-01](tasks/FEAT-05/Task-05-16-01.md); [TASK-05-16-02](tasks/FEAT-05/Task-05-16-02.md); [TASK-05-21-01](tasks/FEAT-05/Task-05-21-01.md); [TASK-07-10-02](tasks/FEAT-07/Task-07-10-02.md); [TASK-08-10-03](tasks/FEAT-08/Task-08-10-03.md); [TASK-09-05](tasks/FEAT-09/Task-09-05.md); [TASK-10-15-02](tasks/FEAT-10/Task-10-15-02.md); [TASK-11-08-02](tasks/FEAT-11/Task-11-08-02.md); [TASK-11-10-02](tasks/FEAT-11/Task-11-10-02.md); [TASK-12-06-02](tasks/FEAT-12/Task-12-06-02.md); [TASK-12-06-03](tasks/FEAT-12/Task-12-06-03.md); [TASK-12-07-02](tasks/FEAT-12/Task-12-07-02.md); [TASK-13-21-02](tasks/FEAT-13/Task-13-21-02.md); [TASK-13-23-02](tasks/FEAT-13/Task-13-23-02.md); [TASK-14-09-03](tasks/FEAT-14/Task-14-09-03.md); [TASK-14-13-01](tasks/FEAT-14/Task-14-13-01.md); [TASK-14-16-02](tasks/FEAT-14/Task-14-16-02.md); [TASK-15-38-04](tasks/FEAT-15/Task-15-38-04.md); [TASK-15-45-01](tasks/FEAT-15/Task-15-45-01.md); [TASK-15-47-02](tasks/FEAT-15/Task-15-47-02.md); [TASK-15-48-01](tasks/FEAT-15/Task-15-48-01.md); [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md); [TASK-16-09-01](tasks/FEAT-16/Task-16-09-01.md); [TASK-18-11-02](tasks/FEAT-18/Task-18-11-02.md); [TASK-19-08](tasks/FEAT-19/Task-19-08.md); [TASK-21-19-02](tasks/FEAT-21/Task-21-19-02.md) |
| L1 | [TASK-05-16-03](tasks/FEAT-05/Task-05-16-03.md); [TASK-05-17-01](tasks/FEAT-05/Task-05-17-01.md); [TASK-05-21-02](tasks/FEAT-05/Task-05-21-02.md); [TASK-07-10-03](tasks/FEAT-07/Task-07-10-03.md); [TASK-08-10-04](tasks/FEAT-08/Task-08-10-04.md); [TASK-10-15-04](tasks/FEAT-10/Task-10-15-04.md); [TASK-11-08-03](tasks/FEAT-11/Task-11-08-03.md); [TASK-11-10-03](tasks/FEAT-11/Task-11-10-03.md); [TASK-12-07-03](tasks/FEAT-12/Task-12-07-03.md); [TASK-13-22-02](tasks/FEAT-13/Task-13-22-02.md); [TASK-13-23-03](tasks/FEAT-13/Task-13-23-03.md); [TASK-14-10](tasks/FEAT-14/Task-14-10.md); [TASK-14-13-02](tasks/FEAT-14/Task-14-13-02.md); [TASK-14-16-03](tasks/FEAT-14/Task-14-16-03.md); [TASK-15-25](tasks/FEAT-15/Task-15-25.md); [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md); [TASK-15-45-02](tasks/FEAT-15/Task-15-45-02.md); [TASK-15-47-03](tasks/FEAT-15/Task-15-47-03.md); [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md); [TASK-18-12-01](tasks/FEAT-18/Task-18-12-01.md) |
| L2 | [TASK-05-17-02](tasks/FEAT-05/Task-05-17-02.md); [TASK-07-10-04](tasks/FEAT-07/Task-07-10-04.md); [TASK-08-10-05](tasks/FEAT-08/Task-08-10-05.md); [TASK-10-16](tasks/FEAT-10/Task-10-16.md); [TASK-11-08-04](tasks/FEAT-11/Task-11-08-04.md); [TASK-13-22-03](tasks/FEAT-13/Task-13-22-03.md); [TASK-14-14](tasks/FEAT-14/Task-14-14.md); [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md); [TASK-15-26-01](tasks/FEAT-15/Task-15-26-01.md); [TASK-15-27-03](tasks/FEAT-15/Task-15-27-03.md); [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md); [TASK-15-35-02](tasks/FEAT-15/Task-15-35-02.md); [TASK-15-45-03](tasks/FEAT-15/Task-15-45-03.md); [TASK-18-12-02](tasks/FEAT-18/Task-18-12-02.md) |
| L3 | [TASK-05-17-03](tasks/FEAT-05/Task-05-17-03.md); [TASK-07-10-05](tasks/FEAT-07/Task-07-10-05.md); [TASK-10-17-01](tasks/FEAT-10/Task-10-17-01.md); [TASK-11-09-01](tasks/FEAT-11/Task-11-09-01.md); [TASK-13-22-04](tasks/FEAT-13/Task-13-22-04.md); [TASK-15-26-02](tasks/FEAT-15/Task-15-26-02.md); [TASK-15-28-01](tasks/FEAT-15/Task-15-28-01.md); [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md); [TASK-18-12-03](tasks/FEAT-18/Task-18-12-03.md) |
| L4 | [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md); [TASK-07-11-01](tasks/FEAT-07/Task-07-11-01.md); [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md); [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md); [TASK-11-09-02](tasks/FEAT-11/Task-11-09-02.md); [TASK-13-22-05](tasks/FEAT-13/Task-13-22-05.md); [TASK-15-28-02](tasks/FEAT-15/Task-15-28-02.md); [TASK-15-32](tasks/FEAT-15/Task-15-32.md); [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md); [TASK-15-37-01](tasks/FEAT-15/Task-15-37-01.md); [TASK-15-37-02](tasks/FEAT-15/Task-15-37-02.md); [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md); [TASK-18-12-04](tasks/FEAT-18/Task-18-12-04.md) |
| L5 | [TASK-02-04-03](tasks/FEAT-02/Task-02-04-03.md); [TASK-05-18-01](tasks/FEAT-05/Task-05-18-01.md); [TASK-06-08-01](tasks/FEAT-06/Task-06-08-01.md); [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md); [TASK-10-18-01](tasks/FEAT-10/Task-10-18-01.md); [TASK-10-18-02](tasks/FEAT-10/Task-10-18-02.md); [TASK-11-09-03](tasks/FEAT-11/Task-11-09-03.md); [TASK-14-11-01](tasks/FEAT-14/Task-14-11-01.md); [TASK-15-29-01](tasks/FEAT-15/Task-15-29-01.md); [TASK-15-33-02](tasks/FEAT-15/Task-15-33-02.md); [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md); [TASK-15-35-01](tasks/FEAT-15/Task-15-35-01.md); [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md); [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md); [TASK-15-36-02](tasks/FEAT-15/Task-15-36-02.md) |
| L6 | [TASK-05-18-02](tasks/FEAT-05/Task-05-18-02.md); [TASK-06-08-02](tasks/FEAT-06/Task-06-08-02.md); [TASK-06-08-04](tasks/FEAT-06/Task-06-08-04.md); [TASK-07-11-04](tasks/FEAT-07/Task-07-11-04.md); [TASK-10-19-01](tasks/FEAT-10/Task-10-19-01.md); [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md); [TASK-15-29-02](tasks/FEAT-15/Task-15-29-02.md); [TASK-15-33-03](tasks/FEAT-15/Task-15-33-03.md); [TASK-15-34-02](tasks/FEAT-15/Task-15-34-02.md); [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md); [TASK-15-38-01](tasks/FEAT-15/Task-15-38-01.md); [TASK-15-40-01](tasks/FEAT-15/Task-15-40-01.md) |
| L7 | [TASK-05-18-03](tasks/FEAT-05/Task-05-18-03.md); [TASK-06-08-03](tasks/FEAT-06/Task-06-08-03.md); [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md); [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md); [TASK-14-12-02](tasks/FEAT-14/Task-14-12-02.md); [TASK-15-30-01](tasks/FEAT-15/Task-15-30-01.md); [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md); [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md); [TASK-15-38-02](tasks/FEAT-15/Task-15-38-02.md); [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md); [TASK-15-48-02](tasks/FEAT-15/Task-15-48-02.md); [TASK-17-14-01](tasks/FEAT-17/Task-17-14-01.md) |
| L8 | [TASK-05-19-01](tasks/FEAT-05/Task-05-19-01.md); [TASK-10-20-01](tasks/FEAT-10/Task-10-20-01.md); [TASK-13-20-02](tasks/FEAT-13/Task-13-20-02.md); [TASK-14-15-01](tasks/FEAT-14/Task-14-15-01.md); [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md); [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md); [TASK-15-38-03](tasks/FEAT-15/Task-15-38-03.md); [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md); [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) |
| L9 | [TASK-05-19-02](tasks/FEAT-05/Task-05-19-02.md); [TASK-10-20-02](tasks/FEAT-10/Task-10-20-02.md); [TASK-13-20-03](tasks/FEAT-13/Task-13-20-03.md); [TASK-14-15-02](tasks/FEAT-14/Task-14-15-02.md); [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md); [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md); [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md); [TASK-15-48-04](tasks/FEAT-15/Task-15-48-04.md); [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md) |
| L10 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md); [TASK-10-20-03](tasks/FEAT-10/Task-10-20-03.md); [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md); [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) |
| L11 | [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md); [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md); [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md); [TASK-15-41-03](tasks/FEAT-15/Task-15-41-03.md); [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md); [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) |
| L12 | [TASK-15-40-02](tasks/FEAT-15/Task-15-40-02.md); [TASK-15-46-03](tasks/FEAT-15/Task-15-46-03.md); [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md); [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md); [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md); [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md); [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) |
| L13 | [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md); [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md); [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md); [TASK-16-08-02](tasks/FEAT-16/Task-16-08-02.md); [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md); [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md); [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) |
| L14 | [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md); [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) |
| L15 | [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md); [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md) |
| L16 | [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md) |
| L17 | [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) |

### Cross-feature Planned→Planned edges (71)

| Dependent (Planned) | Depends on (Planned) |
|---|---|
| [TASK-02-04-03](tasks/FEAT-02/Task-02-04-03.md) | [TASK-18-12-03](tasks/FEAT-18/Task-18-12-03.md) |
| [TASK-02-04-03](tasks/FEAT-02/Task-02-04-03.md) | [TASK-18-12-04](tasks/FEAT-18/Task-18-12-04.md) |
| [TASK-06-08-01](tasks/FEAT-06/Task-06-08-01.md) | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) |
| [TASK-06-08-02](tasks/FEAT-06/Task-06-08-02.md) | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) |
| [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md) | [TASK-15-33-03](tasks/FEAT-15/Task-15-33-03.md) |
| [TASK-13-22-02](tasks/FEAT-13/Task-13-22-02.md) | [TASK-11-10-02](tasks/FEAT-11/Task-11-10-02.md) |
| [TASK-14-11-01](tasks/FEAT-14/Task-14-11-01.md) | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) |
| [TASK-15-25](tasks/FEAT-15/Task-15-25.md) | [TASK-14-09-03](tasks/FEAT-14/Task-14-09-03.md) |
| [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md) | [TASK-21-19-02](tasks/FEAT-21/Task-21-19-02.md) |
| [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md) | [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) |
| [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md) | [TASK-10-15-02](tasks/FEAT-10/Task-10-15-02.md) |
| [TASK-15-35-01](tasks/FEAT-15/Task-15-35-01.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-02](tasks/FEAT-15/Task-15-36-02.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-36-02](tasks/FEAT-15/Task-15-36-02.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md) | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) |
| [TASK-15-37-01](tasks/FEAT-15/Task-15-37-01.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-37-02](tasks/FEAT-15/Task-15-37-02.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md) | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) |
| [TASK-15-38-01](tasks/FEAT-15/Task-15-38-01.md) | [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) |
| [TASK-15-38-03](tasks/FEAT-15/Task-15-38-03.md) | [TASK-14-13-01](tasks/FEAT-14/Task-14-13-01.md) |
| [TASK-15-38-03](tasks/FEAT-15/Task-15-38-03.md) | [TASK-14-13-02](tasks/FEAT-14/Task-14-13-02.md) |
| [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md) | [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md) |
| [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md) | [TASK-14-14](tasks/FEAT-14/Task-14-14.md) |
| [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md) | [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) |
| [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md) | [TASK-14-14](tasks/FEAT-14/Task-14-14.md) |
| [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md) | [TASK-14-14](tasks/FEAT-14/Task-14-14.md) |
| [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md) | [TASK-11-10-03](tasks/FEAT-11/Task-11-10-03.md) |
| [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) | [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md) |
| [TASK-15-41-03](tasks/FEAT-15/Task-15-41-03.md) | [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md) |
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) | [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) |
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) | [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) |
| [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md) | [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md) |
| [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) | [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) | [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) | [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) |
| [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) | [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md) |
| [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md) | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) |
| [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md) | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) |
| [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md) | [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md) |
| [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md) | [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md) |
| [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md) | [TASK-07-11-04](tasks/FEAT-07/Task-07-11-04.md) |
| [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md) | [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md) |
| [TASK-15-47-03](tasks/FEAT-15/Task-15-47-03.md) | [TASK-09-05](tasks/FEAT-09/Task-09-05.md) |
| [TASK-15-48-02](tasks/FEAT-15/Task-15-48-02.md) | [TASK-06-08-04](tasks/FEAT-06/Task-06-08-04.md) |
| [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md) | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) |
| [TASK-16-08-02](tasks/FEAT-16/Task-16-08-02.md) | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) |
| [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) |
| [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md) |
| [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) | [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md) |
| [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md) | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md) |
| [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md) | [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md) |
| [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) |
| [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) | [TASK-05-18-03](tasks/FEAT-05/Task-05-18-03.md) |
| [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md) |
| [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md) |
| [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) |
| [TASK-17-14-01](tasks/FEAT-17/Task-17-14-01.md) | [TASK-05-18-01](tasks/FEAT-05/Task-05-18-01.md) |
| [TASK-17-14-01](tasks/FEAT-17/Task-17-14-01.md) | [TASK-05-18-02](tasks/FEAT-05/Task-05-18-02.md) |
| [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) |

## 4. Reviewed tasks by feature

### FEAT-02 (1 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-02-04-03](tasks/FEAT-02/Task-02-04-03.md) — Implement `PrintScreen`/`CapPath` Framebuffer Capture & PNG Screenshot Output | SPLIT | L5 | TASK-02-04-02, [TASK-18-12-03](tasks/FEAT-18/Task-18-12-03.md), [TASK-18-12-04](tasks/FEAT-18/Task-18-12-04.md) | `e13cd714` docs(FEAT-02): split TASK-02-04 into atomic sub-tasks for entry-level execution |

### FEAT-05 (17 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-05-16-01](tasks/FEAT-05/Task-05-16-01.md) — Rename S2cOpcode::Unverified0x70 to AttributeSetSync | DIRECT | L0 | TASK-05-14-01, TASK-05-15-01 | `2d303adb` docs(FEAT-05): clarify and harden TASK-05-16-01 for entry-level execution |
| [TASK-05-16-02](tasks/FEAT-05/Task-05-16-02.md) — Fix S2cItemSync (S2C 0x31) Field Labels and Update Callers | DIRECT | L0 | TASK-05-15-01, TASK-05-15-04 | `f7b5ffde` docs(FEAT-05): clarify and harden TASK-05-16-02 for entry-level execution |
| [TASK-05-16-03](tasks/FEAT-05/Task-05-16-03.md) — Type S2cPlayerCharmSync (0xa4) and S2cSubsystemRecord (0x9b) & Add Opaque-Tail Parity Tests | SPLIT | L1 | TASK-05-15-02, TASK-05-15-03, [TASK-05-16-01](tasks/FEAT-05/Task-05-16-01.md) | `773faf7e` docs(FEAT-05): split TASK-05-16 into atomic sub-tasks for entry-level execution |
| [TASK-05-17-01](tasks/FEAT-05/Task-05-17-01.md) — Promote S2C 0x62 RawParsed-5 & BinaryNoOp-5 to Typed Variants and Migrate GuildStore | SPLIT | L1 | [TASK-05-16-01](tasks/FEAT-05/Task-05-16-01.md) | `57a3b874` docs(FEAT-05): split TASK-05-17 into atomic sub-tasks for entry-level execution |
| [TASK-05-17-02](tasks/FEAT-05/Task-05-17-02.md) — Add Typed S2C 0x62 Codecs for 15 Fixed ActiveUnhandled Sub-Commands | SPLIT | L2 | [TASK-05-17-01](tasks/FEAT-05/Task-05-17-01.md) | `57a3b874` docs(FEAT-05): split TASK-05-17 into atomic sub-tasks for entry-level execution |
| [TASK-05-17-03](tasks/FEAT-05/Task-05-17-03.md) — Add Boxed S2C 0x62 Codecs for 8 Structured Sub-Commands & 54-Subcommand Test Suite | SPLIT | L3 | [TASK-05-17-02](tasks/FEAT-05/Task-05-17-02.md) | `57a3b874` docs(FEAT-05): split TASK-05-17 into atomic sub-tasks for entry-level execution |
| [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md) — Wire S2C 0x62 Sub 0x08 RelayListReady list_kind 10/11 Auto-Pull & Drain pending_relay_lists | SPLIT | L4 | [TASK-05-17-03](tasks/FEAT-05/Task-05-17-03.md) | `57a3b874` docs(FEAT-05): split TASK-05-17 into atomic sub-tasks for entry-level execution |
| [TASK-05-18-01](tasks/FEAT-05/Task-05-18-01.md) — Complete S2cOpcode Registry for Remaining 53 Absent Slots (0x30..=0xac) | SPLIT | L5 | TASK-05-14-03, TASK-05-15-01, [TASK-05-16-03](tasks/FEAT-05/Task-05-16-03.md), [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md) | `184cf2f3` docs(FEAT-05): split TASK-05-18 into atomic sub-tasks for entry-level execution |
| [TASK-05-18-02](tasks/FEAT-05/Task-05-18-02.md) — Add s2c_remaining.rs Codecs & Dispatcher Wiring for 57 Untasked S2C Opcodes | SPLIT | L6 | [TASK-05-18-01](tasks/FEAT-05/Task-05-18-01.md) | `184cf2f3` docs(FEAT-05): split TASK-05-18 into atomic sub-tasks for entry-level execution |
| [TASK-05-18-03](tasks/FEAT-05/Task-05-18-03.md) — Add S2C 0xa6 (S2cMailOperation) Wire Codec & jx2-social S2cMailEvent Conversion Seam | SPLIT | L7 | [TASK-05-18-02](tasks/FEAT-05/Task-05-18-02.md) | `184cf2f3` docs(FEAT-05): split TASK-05-18 into atomic sub-tasks for entry-level execution |
| [TASK-05-19-01](tasks/FEAT-05/Task-05-19-01.md) — Fix C2S `VarU32` Framing (`0x66, 0x67, 0x68, 0x6a, 0x72`), Rename `0x4f`/`0x72` & Document `7` `UnusedNullSlot` Slots | SPLIT | L8 | [TASK-05-18-03](tasks/FEAT-05/Task-05-18-03.md) | `1d09ce69` docs(FEAT-05): split TASK-05-19 into atomic sub-tasks for entry-level execution |
| [TASK-05-19-02](tasks/FEAT-05/Task-05-19-02.md) — Add Typed C2S Codecs (`0x47..=0x6a` & `0x72 FriendRelation`) in `c2s_remaining.rs` & Dispatcher Wiring | SPLIT | L9 | [TASK-05-19-01](tasks/FEAT-05/Task-05-19-01.md) | `1d09ce69` docs(FEAT-05): split TASK-05-19 into atomic sub-tasks for entry-level execution |
| [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) — Migrate `friends.rs`, `arena.rs` & `bounty.rs` Off `ClientPacket::RawUnknown` to Typed C2S Codecs | SPLIT | L10 | [TASK-05-19-02](tasks/FEAT-05/Task-05-19-02.md) | `1d09ce69` docs(FEAT-05): split TASK-05-19 into atomic sub-tasks for entry-level execution |
| [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md) — Rename 18 `C2sNewTongHandler::SubXX` Placeholder Variants to Semantic Names | SPLIT | L11 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) | `3fb5e98e` docs(FEAT-05): split TASK-05-20 into atomic sub-tasks for entry-level execution |
| [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) — Prune Duplicate `GameSession` / `GameSessionParityExt` Wrappers & Annotate Orphaned Senders | SPLIT | L11 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) | `3fb5e98e` docs(FEAT-05): split TASK-05-20 into atomic sub-tasks for entry-level execution |
| [TASK-05-21-01](tasks/FEAT-05/Task-05-21-01.md) — Add C2S `0x26` 111-Subcommand Registry (`C2sNotifySubOpcode`) & Named Builders | SPLIT | L0 | TASK-05-14-03, TASK-05-20-01 | `0979505b` docs(FEAT-05): split TASK-05-21 into atomic sub-tasks for entry-level execution |
| [TASK-05-21-02](tasks/FEAT-05/Task-05-21-02.md) — Migrate 11 Inline `C2S 0x26` Callers in `jx2-app` & `jx2-screens` to Named `C2sNotify` Builders | SPLIT | L1 | [TASK-05-21-01](tasks/FEAT-05/Task-05-21-01.md) | `0979505b` docs(FEAT-05): split TASK-05-21 into atomic sub-tasks for entry-level execution |

### FEAT-06 (4 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-06-08-01](tasks/FEAT-06/Task-06-08-01.md) — Fix `WorldMapScene::set_hour_from_tick` & Wire S2C 0x60 Server-Frame Day/Night Sync | SPLIT | L5 | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) | `ec39038c` docs(FEAT-06): split TASK-06-08 into atomic sub-tasks for entry-level execution |
| [TASK-06-08-02](tasks/FEAT-06/Task-06-08-02.md) — Gate 3D Mesh `PointLights` on `RenderConfig::dynamic_light && OptionsRuntimeToggles::light_switch` | SPLIT | L6 | [TASK-06-08-01](tasks/FEAT-06/Task-06-08-01.md), [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) | `ec39038c` docs(FEAT-06): split TASK-06-08 into atomic sub-tasks for entry-level execution |
| [TASK-06-08-03](tasks/FEAT-06/Task-06-08-03.md) — Extend `WeatherTable` & `WorldGpuRenderer` for `KWeatherRain` (`LifeTimeMin/Max`, `LenRate`, `FlareTime` Flash) and `KWeatherSnow` | SPLIT | L7 | [TASK-06-08-02](tasks/FEAT-06/Task-06-08-02.md) | `ec39038c` docs(FEAT-06): split TASK-06-08 into atomic sub-tasks for entry-level execution |
| [TASK-06-08-04](tasks/FEAT-06/Task-06-08-04.md) — Add `KUiLoading` Map-Transition Loading Overlay State in `ScreenHost` | SPLIT | L6 | [TASK-06-08-01](tasks/FEAT-06/Task-06-08-01.md) | `ec39038c` docs(FEAT-06): split TASK-06-08 into atomic sub-tasks for entry-level execution |

### FEAT-07 (8 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-07-10-02](tasks/FEAT-07/Task-07-10-02.md) — Upgrade `BladeTrail` to Persistent Buffers, Unlit Double-Sided `BladeMtl`/Screen-Blend Pipeline & `.blade` Frame Sampling | SPLIT | L0 | TASK-07-10-01 | `29fae999` docs(FEAT-07): split TASK-07-10 into atomic sub-tasks for entry-level execution |
| [TASK-07-10-03](tasks/FEAT-07/Task-07-10-03.md) — Parse `DecorateEffectInfo.ini` & Wire `DecorateModelInfo`/`DecorateEffectInfo` Socket Attachments | SPLIT | L1 | [TASK-07-10-02](tasks/FEAT-07/Task-07-10-02.md) | `29fae999` docs(FEAT-07): split TASK-07-10 into atomic sub-tasks for entry-level execution |
| [TASK-07-10-04](tasks/FEAT-07/Task-07-10-04.md) — Decode `Shadow.png` (`.png`/`.tga`/`.spr`) & Wire `NpcResRegistry::shadow_config_for` with `ShadowConfig` Rotation/Type | SPLIT | L2 | [TASK-07-10-03](tasks/FEAT-07/Task-07-10-03.md) | `29fae999` docs(FEAT-07): split TASK-07-10 into atomic sub-tasks for entry-level execution |
| [TASK-07-10-05](tasks/FEAT-07/Task-07-10-05.md) — Parse `color_adjustment.ini` Status RGB Tinting & Fix `AfterimageTrail` Material/Multi-Emitter Parity | SPLIT | L3 | [TASK-07-10-04](tasks/FEAT-07/Task-07-10-04.md) | `29fae999` docs(FEAT-07): split TASK-07-10 into atomic sub-tasks for entry-level execution |
| [TASK-07-11-01](tasks/FEAT-07/Task-07-11-01.md) — Wire Unified DDS `.spr` Decode Seam (`SprFile::decode_frame_with_vfs`) Across All 4 Rejection Sites | SPLIT | L4 | [TASK-07-10-05](tasks/FEAT-07/Task-07-10-05.md) | `a1e8a9e9` docs(FEAT-07): split TASK-07-11 into atomic sub-tasks for entry-level execution |
| [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md) — Parse `weapon_effect_active_info.txt` & Optional `portrait.ini` in `NpcResRegistry` | SPLIT | L4 | [TASK-07-10-05](tasks/FEAT-07/Task-07-10-05.md) | `a1e8a9e9` docs(FEAT-07): split TASK-07-11 into atomic sub-tasks for entry-level execution |
| [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md) — Wire `packed_23` (`WeaponEffectActive`), `extra_slots[0..6]` (`Cap`/`Cloth`/`Foot`) & `mount_aura` (`Horse`) Cosmetics in `WorldRenderBridge` | SPLIT | L5 | [TASK-07-10-03](tasks/FEAT-07/Task-07-10-03.md), [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md) | `a1e8a9e9` docs(FEAT-07): split TASK-07-11 into atomic sub-tasks for entry-level execution |
| [TASK-07-11-04](tasks/FEAT-07/Task-07-11-04.md) — Share One `Arc<NpcResRegistry>` Across `WorldRenderBridge`, `WorldSimulation`, `RolePreviewRenderer`, `ScreenHost` & `main.rs` | SPLIT | L6 | [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md) | `a1e8a9e9` docs(FEAT-07): split TASK-07-11 into atomic sub-tasks for entry-level execution |

### FEAT-08 (3 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-08-10-03](tasks/FEAT-08/Task-08-10-03.md) — Add `CharSetMode::{Tcvn3, Gbk}` Encoded-Text Decoding and Backwards-Compatible Color/Background Stacks | SPLIT | L0 | TASK-08-10-02 | `d3af884e` docs(FEAT-08): split TASK-08-10 into atomic sub-tasks for entry-level execution |
| [TASK-08-10-04](tasks/FEAT-08/Task-08-10-04.md) — Add `FallbackFont::glyph_at_height`, `SystemFallbackFont` (`ab_glyph`), and `FontSet::composite_with_fallback` | SPLIT | L1 | TASK-08-10-01, [TASK-08-10-03](tasks/FEAT-08/Task-08-10-03.md) | `d3af884e` docs(FEAT-08): split TASK-08-10 into atomic sub-tasks for entry-level execution |
| [TASK-08-10-05](tasks/FEAT-08/Task-08-10-05.md) — Add Dynamic Unicode Fallback Glyph Caching in `GlyphAtlas` and `TextRenderer` | SPLIT | L2 | [TASK-08-10-04](tasks/FEAT-08/Task-08-10-04.md) | `d3af884e` docs(FEAT-08): split TASK-08-10 into atomic sub-tasks for entry-level execution |

### FEAT-09 (1 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-09-05](tasks/FEAT-09/Task-09-05.md) — Positional SFX Legacy Calibration & Live Looping Voice Pan/Volume Updates | DIRECT | L0 | TASK-09-04 | `17394016` docs(FEAT-09): clarify and harden TASK-09-05 for entry-level execution |

### FEAT-10 (12 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-10-15-02](tasks/FEAT-10/Task-10-15-02.md) — Implement Timed KWndFadeOutText Clear, Timed KWndImageEffect Auto-Hide & OpenScreen::set_value_image_frame | SPLIT | L0 | TASK-10-15-01 | `f7475cf7` docs(FEAT-10): split TASK-10-15 into atomic sub-tasks for entry-level execution |
| [TASK-10-15-04](tasks/FEAT-10/Task-10-15-04.md) — Wire KWndImage::PtInWindow (Trans != 0) Pixel-Alpha Hit-Testing | SPLIT | L1 | [TASK-10-15-02](tasks/FEAT-10/Task-10-15-02.md) | `f7475cf7` docs(FEAT-10): split TASK-10-15 into atomic sub-tasks for entry-level execution |
| [TASK-10-16](tasks/FEAT-10/Task-10-16.md) — Defer Popup Rendering Above Siblings & Overlays with Viewport Clamp/Flip (DropDownList & PopupButtonMenu) | DIRECT | L2 | [TASK-10-15-04](tasks/FEAT-10/Task-10-15-04.md) | `5d4aefa0` docs(FEAT-10): clarify and harden TASK-10-16 for entry-level execution |
| [TASK-10-17-01](tasks/FEAT-10/Task-10-17-01.md) — Implement KMouseOver 400 ms Delay, Rich-Text Word-Wrap Sizing & Color Preservation in `append_tooltip` | SPLIT | L3 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md) | `f4a15086` docs(FEAT-10): split TASK-10-17 into atomic sub-tasks for entry-level execution |
| [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) — Pass Cell-Aware `TooltipContext` (`WndObjectMatrix` & `WndObjectBox`) to `DynamicTooltipFn` | SPLIT | L4 | [TASK-10-17-01](tasks/FEAT-10/Task-10-17-01.md) | `f4a15086` docs(FEAT-10): split TASK-10-17 into atomic sub-tasks for entry-level execution |
| [TASK-10-18-01](tasks/FEAT-10/Task-10-18-01.md) — Register Missing 13 Pure-2D WndClass Variants, "WndJigsaw" Alias & WndJigsawSingle Wiring | SPLIT | L5 | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) | `3bdb0bc7` docs(FEAT-10): split TASK-10-18 into atomic sub-tasks for entry-level execution |
| [TASK-10-18-02](tasks/FEAT-10/Task-10-18-02.md) — Wire Untyped [Main] Layout Detection (is_untyped_layout) into PAK Loaders | SPLIT | L5 | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) | `3bdb0bc7` docs(FEAT-10): split TASK-10-18 into atomic sub-tasks for entry-level execution |
| [TASK-10-19-01](tasks/FEAT-10/Task-10-19-01.md) — Register KWndModel, KWndModel_Dice & KWndEffect Widget Classes and ModelViewSpec/EffectViewSpec Parsers | SPLIT | L6 | [TASK-10-18-01](tasks/FEAT-10/Task-10-18-01.md) | `1098d006` docs(FEAT-10): split TASK-10-19 into atomic sub-tasks for entry-level execution |
| [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md) — Wire EffectViewState in UiTree/OpenScreen and Emit DrawItem::ExternalQuad for ModelView & EffectView | SPLIT | L7 | [TASK-10-19-01](tasks/FEAT-10/Task-10-19-01.md) | `1098d006` docs(FEAT-10): split TASK-10-19 into atomic sub-tasks for entry-level execution |
| [TASK-10-20-01](tasks/FEAT-10/Task-10-20-01.md) — Add `InlinePicAtlas` (`\ui\表情大全.ini`) and Wire `LaidOutInlinePic` `UiQuad` Emission & Renderer Layout | SPLIT | L8 | TASK-08-10-02, [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md) | `61638872` docs(FEAT-10): split TASK-10-20 into atomic sub-tasks for entry-level execution |
| [TASK-10-20-02](tasks/FEAT-10/Task-10-20-02.md) — Upgrade `RichSpec::link_at` to Wrapped Layout Hit-Testing, Hover Feedback & Legacy `link_target_script` | SPLIT | L9 | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md), [TASK-10-20-01](tasks/FEAT-10/Task-10-20-01.md) | `61638872` docs(FEAT-10): split TASK-10-20 into atomic sub-tasks for entry-level execution |
| [TASK-10-20-03](tasks/FEAT-10/Task-10-20-03.md) — Dispatch Rich-Text Link Clicks (`Open([[...]])`, `ActionPoint`, `InspectItem`) in `jx2-screens` | SPLIT | L10 | [TASK-10-20-02](tasks/FEAT-10/Task-10-20-02.md) | `61638872` docs(FEAT-10): split TASK-10-20 into atomic sub-tasks for entry-level execution |

### FEAT-11 (8 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-11-08-02](tasks/FEAT-11/Task-11-08-02.md) — Wire `S2C 0x25` Alive/Run Resync, `S2C 0x26` Params, `doing 22/23/24` FSM & Stale TODOs | SPLIT | L0 | TASK-11-08-01 | `9ea18317` docs(FEAT-11): split TASK-11-08 into atomic sub-tasks for entry-level execution |
| [TASK-11-08-03](tasks/FEAT-11/Task-11-08-03.md) — Wire `S2C 0x27` `cmd_state` Live Handlers (`2, 7, 8, 0x0a, 0x10..0x14`) | SPLIT | L1 | [TASK-11-08-02](tasks/FEAT-11/Task-11-08-02.md) | `9ea18317` docs(FEAT-11): split TASK-11-08 into atomic sub-tasks for entry-level execution |
| [TASK-11-08-04](tasks/FEAT-11/Task-11-08-04.md) — Wire Remote `KPlayer` `S2C 0x58` Codec, Counterparts & Resolve `TODO(FEAT-11-06-51)` | SPLIT | L2 | [TASK-11-08-03](tasks/FEAT-11/Task-11-08-03.md) | `9ea18317` docs(FEAT-11): split TASK-11-08 into atomic sub-tasks for entry-level execution |
| [TASK-11-09-01](tasks/FEAT-11/Task-11-09-01.md) — Align `NpcDoing 13..=28` Per-Skill `.ani` & Looping Playback with `KNpc::Paint` | SPLIT | L3 | TASK-11-08-01, [TASK-11-08-04](tasks/FEAT-11/Task-11-08-04.md) | `323b2fc6` docs(FEAT-11): split TASK-11-09 into atomic sub-tasks for entry-level execution |
| [TASK-11-09-02](tasks/FEAT-11/Task-11-09-02.md) — Parse `npcs.txt` Client Columns (`9, 12..=22, 39, 42..=46`) & Retire `ai_drop_configs` | SPLIT | L4 | [TASK-11-09-01](tasks/FEAT-11/Task-11-09-01.md) | `323b2fc6` docs(FEAT-11): split TASK-11-09 into atomic sub-tasks for entry-level execution |
| [TASK-11-09-03](tasks/FEAT-11/Task-11-09-03.md) — Load & Wire 6 Client-Active PAK NPC Tables (`NpcResRegistry`, `WorldRenderBridge` & `world_overlays`) | SPLIT | L5 | [TASK-11-09-02](tasks/FEAT-11/Task-11-09-02.md) | `323b2fc6` docs(FEAT-11): split TASK-11-09 into atomic sub-tasks for entry-level execution |
| [TASK-11-10-02](tasks/FEAT-11/Task-11-10-02.md) — Wire Progression Domain State & S2C Sync in `jx2-world` (`Momentum`, `Meridian`, `Fair`, `Collection`, `Charm`) | SPLIT | L0 | TASK-11-10-01 | `c81b4894` docs(FEAT-11): split TASK-11-10 into atomic sub-tasks for entry-level execution |
| [TASK-11-10-03](tasks/FEAT-11/Task-11-10-03.md) — Wire `GameSession` Progression Task Sync, Fair/Charm Catalogs, Projections & Emitters | SPLIT | L1 | [TASK-11-10-02](tasks/FEAT-11/Task-11-10-02.md) | `c81b4894` docs(FEAT-11): split TASK-11-10 into atomic sub-tasks for entry-level execution |

### FEAT-12 (4 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-12-06-02](tasks/FEAT-12/Task-12-06-02.md) — Wire `GroundObject` Render Descriptors & Formatted Overhead Labels | SPLIT | L0 | TASK-12-06-01 | `2a290055` docs(FEAT-12): split TASK-12-06 into atomic sub-tasks for entry-level execution |
| [TASK-12-06-03](tasks/FEAT-12/Task-12-06-03.md) — Add `C2sObjStateRequest` (`0x26/0x08`) & Wire Unknown `S2C 0x2d` Recovery | SPLIT | L0 | TASK-12-06-01 | `2a290055` docs(FEAT-12): split TASK-12-06 into atomic sub-tasks for entry-level execution |
| [TASK-12-07-02](tasks/FEAT-12/Task-12-07-02.md) — Store ExtractedMap Routing Data on ObstacleGrid and Wire Hierarchical Cell-Weight A* | SPLIT | L0 | TASK-12-07-01 | `93c14d38` docs(FEAT-12): split TASK-12-07 into atomic sub-tasks for entry-level execution |
| [TASK-12-07-03](tasks/FEAT-12/Task-12-07-03.md) — Add ObstacleGrid Dynamic Overlay Layer and Wire Live KObj Dynamic Obstacles | SPLIT | L1 | TASK-12-06-01, [TASK-12-07-02](tasks/FEAT-12/Task-12-07-02.md) | `93c14d38` docs(FEAT-12): split TASK-12-07 into atomic sub-tasks for entry-level execution |

### FEAT-13 (10 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md) — Wire F5 `BGBtn_10`/`BGBtn_11` Info Lookup & Tab 1 `LiveSkillRecipeOpen` Script Split | SPLIT | L7 | [TASK-15-33-03](tasks/FEAT-15/Task-15-33-03.md) | `cf31b86a` docs(FEAT-13): split TASK-13-20 into atomic sub-tasks for entry-level execution |
| [TASK-13-20-02](tasks/FEAT-13/Task-13-20-02.md) — Wire Legacy QuickBar Expand/Lock Controls, `SubBar` Hit-Test & Lock Enforcement | SPLIT | L8 | [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md) | `cf31b86a` docs(FEAT-13): split TASK-13-20 into atomic sub-tasks for entry-level execution |
| [TASK-13-20-03](tasks/FEAT-13/Task-13-20-03.md) — Wire Standalone `KUiBookAppendix` (`0xe462_7a9b`) Layout, Bind, Script Dispatch & Overlay Draw | SPLIT | L9 | [TASK-13-20-02](tasks/FEAT-13/Task-13-20-02.md) | `cf31b86a` docs(FEAT-13): split TASK-13-20 into atomic sub-tasks for entry-level execution |
| [TASK-13-21-02](tasks/FEAT-13/Task-13-21-02.md) — Wire `SecondarySpeedModifiers` & `ActiveStatusEntry::word_7` | SPLIT | L0 | TASK-13-21-01 | `24d63c0e` docs(FEAT-13): split TASK-13-21 into atomic sub-tasks for entry-level execution |
| [TASK-13-22-02](tasks/FEAT-13/Task-13-22-02.md) — Wire `validate_cast_extended` in `GameSession::check_cast_with_range` | SPLIT | L1 | [TASK-11-10-02](tasks/FEAT-11/Task-11-10-02.md), TASK-13-22-01 | `e15d65c1` docs(FEAT-13): split TASK-13-22 into atomic sub-tasks for entry-level execution |
| [TASK-13-22-03](tasks/FEAT-13/Task-13-22-03.md) — Implement `FollowingSkillBurstMode == 1` Early Command-Interrupt Snap | SPLIT | L2 | [TASK-13-22-02](tasks/FEAT-13/Task-13-22-02.md) | `e15d65c1` docs(FEAT-13): split TASK-13-22 into atomic sub-tasks for entry-level execution |
| [TASK-13-22-04](tasks/FEAT-13/Task-13-22-04.md) — Wire `NextSkillID` Combo Chain (`skill_type == 13`) in `WorldState` & `GameSession` | SPLIT | L3 | [TASK-13-22-03](tasks/FEAT-13/Task-13-22-03.md) | `e15d65c1` docs(FEAT-13): split TASK-13-22 into atomic sub-tasks for entry-level execution |
| [TASK-13-22-05](tasks/FEAT-13/Task-13-22-05.md) — Wire `SubSkill1ID`/`SubSkill2ID` Cast-Release Resolution in `WorldState` | SPLIT | L4 | [TASK-13-22-04](tasks/FEAT-13/Task-13-22-04.md) | `e15d65c1` docs(FEAT-13): split TASK-13-22 into atomic sub-tasks for entry-level execution |
| [TASK-13-23-02](tasks/FEAT-13/Task-13-23-02.md) — Parse `special_state_config.txt` & Resolve `&ss_` Tooltip Tokens | SPLIT | L0 | TASK-13-23-01 | `976a52b7` docs(FEAT-13): split TASK-13-23 into atomic sub-tasks for entry-level execution |
| [TASK-13-23-03](tasks/FEAT-13/Task-13-23-03.md) — Parse `skill_adjust.txt` & Expose `SkillAdjustTable` on `SkillTable` | SPLIT | L1 | [TASK-13-23-02](tasks/FEAT-13/Task-13-23-02.md) | `976a52b7` docs(FEAT-13): split TASK-13-23 into atomic sub-tasks for entry-level execution |

### FEAT-14 (13 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-14-09-03](tasks/FEAT-14/Task-14-09-03.md) — Sync Dynamic IBShop Catalog (`S2C 0x74`/`0x71`/`0x32/0x24`), Currencies, & Per-Unit Checkout in `jx2-app` | SPLIT | L0 | TASK-05-14-03, TASK-14-09-01, TASK-14-09-02 | `e62d3aef` docs(FEAT-14): split TASK-14-09 into atomic sub-tasks for entry-level execution |
| [TASK-14-10](tasks/FEAT-14/Task-14-10.md) — Wire `vip_card.txt` (`KVipCardConfig`) active-card evaluation (`KPlayerTask 0xca4/0xca5/0xd28`) and `ActCheckCondition` consumer | DIRECT | L1 | [TASK-14-09-03](tasks/FEAT-14/Task-14-09-03.md) | `cb1358ca` docs(FEAT-14): clarify and harden TASK-14-10 for entry-level execution |
| [TASK-14-11-01](tasks/FEAT-14/Task-14-11-01.md) — Enable F3/F4 `BtnHelp` and Wire F4 `TxtWeight` Max Carry Cap (`attr[0x17]`) | SPLIT | L5 | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md), TASK-21-19-01 | `c61bfce9` docs(FEAT-14): split TASK-14-11 into atomic sub-tasks for entry-level execution |
| [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md) — Wire F4 Ext-Bag (`0x0fd2045a`) Paging (`BtnPrevPage`, `BtnNextPage`, `TxtPageIndex`) | SPLIT | L6 | [TASK-14-11-01](tasks/FEAT-14/Task-14-11-01.md) | `c61bfce9` docs(FEAT-14): split TASK-14-11 into atomic sub-tasks for entry-level execution |
| [TASK-14-12-02](tasks/FEAT-14/Task-14-12-02.md) — Wire `EquipRecycleTable`/`EnhanceCatalog` into `GameSession` & Tooltip Metadata (`can_split`, `expire_time`, `bagua_suit_id`) | SPLIT | L7 | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md), TASK-14-12-01 | `998f3ee4` docs(FEAT-14): split TASK-14-12 into atomic sub-tasks for entry-level execution |
| [TASK-14-13-01](tasks/FEAT-14/Task-14-13-01.md) — Load `EquipFeedCatalog` (8 `equip_feed/*.txt` Tables) in `jx2-item` | SPLIT_MCPONLY | L0 | TASK-14-12-01 | `27ee9444` docs(FEAT-14): split TASK-14-13 into atomic sub-tasks for entry-level execution (MCP-only, not swarm-audited) — **MCP-only, not swarm-audited** |
| [TASK-14-13-02](tasks/FEAT-14/Task-14-13-02.md) — Load `ItemRuleTables` (12 `\settings\item\*` Display/Rule Tables) in `jx2-item` | SPLIT_MCPONLY | L1 | [TASK-14-13-01](tasks/FEAT-14/Task-14-13-01.md) | `27ee9444` docs(FEAT-14): split TASK-14-13 into atomic sub-tasks for entry-level execution (MCP-only, not swarm-audited) — **MCP-only, not swarm-audited** |
| [TASK-14-14](tasks/FEAT-14/Task-14-14.md) — Wire All 10 Unwired `CraftCatalog` Tables & Crafting/Gather/Bagua Domain Logic in `jx2-item` | DIRECT | L2 | [TASK-14-13-02](tasks/FEAT-14/Task-14-13-02.md) | `f6c064dc` docs(FEAT-14): clarify and harden TASK-14-14 for entry-level execution |
| [TASK-14-15-01](tasks/FEAT-14/Task-14-15-01.md) — Wire Storage & F4/Ext-Bag Stack Split (`KUiTradeConfirmSeparate`), Storage `BtnHelp` & `BtnSortOut` Gate | SPLIT | L8 | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md), [TASK-14-12-02](tasks/FEAT-14/Task-14-12-02.md) | `7f2ad7c4` docs(FEAT-14): split TASK-14-15 into atomic sub-tasks for entry-level execution |
| [TASK-14-15-02](tasks/FEAT-14/Task-14-15-02.md) — Wire F3/F4 Lock Controls & `KUiItemLockOp` Extended Modal (`C2S 0x54` Ops `0x02/0x03/0x04/0x0b`) | SPLIT | L9 | [TASK-14-15-01](tasks/FEAT-14/Task-14-15-01.md) | `7f2ad7c4` docs(FEAT-14): split TASK-14-15 into atomic sub-tasks for entry-level execution |
| [TASK-14-16-02](tasks/FEAT-14/Task-14-16-02.md) — Load LeftPearl 6-Table Rule Catalog (AES/TSV) in `jx2-item` | SPLIT | L0 | TASK-14-16-01 | `ff4323f8` docs(FEAT-14): split TASK-14-16 into atomic sub-tasks for entry-level execution |
| [TASK-14-16-03](tasks/FEAT-14/Task-14-16-03.md) — Load Progression/Rank (7 Tables) & Aggregate `ProgressionCatalog` in `jx2-item` | SPLIT | L1 | [TASK-14-16-02](tasks/FEAT-14/Task-14-16-02.md) | `ff4323f8` docs(FEAT-14): split TASK-14-16 into atomic sub-tasks for entry-level execution |
| [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md) — Wire `ProgressionCatalog` into `jx2-world` `WorldState` | SPLIT | L2 | [TASK-14-16-03](tasks/FEAT-14/Task-14-16-03.md) | `ff4323f8` docs(FEAT-14): split TASK-14-16 into atomic sub-tasks for entry-level execution |

### FEAT-15 (65 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-15-25](tasks/FEAT-15/Task-15-25.md) — Spawn `KUiIbMainButton` (`0xafbd6ec0`) on world entry with `CanOpenIbShop` gating and fix `Open("equipshop")` routing | DIRECT | L1 | [TASK-14-09-03](tasks/FEAT-14/Task-14-09-03.md) | `ccc79d85` docs(FEAT-15): clarify and harden TASK-15-25 for entry-level execution |
| [TASK-15-26-01](tasks/FEAT-15/Task-15-26-01.md) — Mount legacy `KUiIbFrame` (`0x7049267f`) with `[MainHead]` normalization and child-pad switching (`Nav`, `Silver`, `OtherType`, `Result`, `Preview` shell) | SPLIT | L2 | [TASK-15-25](tasks/FEAT-15/Task-15-25.md) | `9078d559` docs(FEAT-15): split TASK-15-26 into atomic sub-tasks for entry-level execution |
| [TASK-15-26-02](tasks/FEAT-15/Task-15-26-02.md) — Bind live IBShop PAK widgets, `on_parity_s2c` (`S2C 0x74`/`0x71`), VIP/balances, Cart & `[IbLastPay]` persistence, and remove synthetic overlay | SPLIT | L3 | [TASK-15-26-01](tasks/FEAT-15/Task-15-26-01.md) | `9078d559` docs(FEAT-15): split TASK-15-26 into atomic sub-tasks for entry-level execution |
| [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md) — Fix `KUiInteractiveBar` target-player dispatch (`BntJiaoHu3` AddFriend, `BntJiaoHu5` ViewEquip, `BntJiaoHu6` Follow) | SPLIT | L1 | TASK-15-27-01, [TASK-21-19-02](tasks/FEAT-21/Task-21-19-02.md) | `c32fdfd9` docs(FEAT-15): split TASK-15-27 into atomic sub-tasks for entry-level execution |
| [TASK-15-27-03](tasks/FEAT-15/Task-15-27-03.md) — Render live 18-frame Tinh Lực (`ImgEnergyProcess`) and recovery timer on `KUiInteractiveBar` | SPLIT | L2 | [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md), TASK-21-19-01 | `c32fdfd9` docs(FEAT-15): split TASK-15-27 into atomic sub-tasks for entry-level execution |
| [TASK-15-28-01](tasks/FEAT-15/Task-15-28-01.md) — Fix `KUiRoleStatus` `Ico-Exp` banked levels, `ExpTxt` percentage, `BtnRank`, and `Ico-*` bar markers | SPLIT | L3 | [TASK-15-27-03](tasks/FEAT-15/Task-15-27-03.md) | `a3ae9430` docs(FEAT-15): split TASK-15-28 into atomic sub-tasks for entry-level execution |
| [TASK-15-28-02](tasks/FEAT-15/Task-15-28-02.md) — Wire `KUiRoleStatus` `VirtualWnd` bar-text toggle and bar/buff hover tooltips | SPLIT | L4 | [TASK-15-28-01](tasks/FEAT-15/Task-15-28-01.md) | `a3ae9430` docs(FEAT-15): split TASK-15-28 into atomic sub-tasks for entry-level execution |
| [TASK-15-29-01](tasks/FEAT-15/Task-15-29-01.md) — Load and spawn PAK-backed `KUiAntiEnthrallment`, `KUiEquipmentRepairAlert`, and `KUiCarryAlert` HUDs on world entry | SPLIT | L5 | [TASK-15-25](tasks/FEAT-15/Task-15-25.md), [TASK-15-28-02](tasks/FEAT-15/Task-15-28-02.md), TASK-21-19-01 | `d2bbee7d` docs(FEAT-15): split TASK-15-29 into atomic sub-tasks for entry-level execution |
| [TASK-15-29-02](tasks/FEAT-15/Task-15-29-02.md) — Load and spawn PAK-backed `KUiComposeProgress` and `KUiNoticeFuncZone` HUDs on world entry | SPLIT | L6 | [TASK-15-29-01](tasks/FEAT-15/Task-15-29-01.md) | `d2bbee7d` docs(FEAT-15): split TASK-15-29 into atomic sub-tasks for entry-level execution |
| [TASK-15-30-01](tasks/FEAT-15/Task-15-30-01.md) — Spawn PAK-backed `KUiNewsMessage` (`0xffda_ff4f`) and replace synthetic `chat::draw_news_marquee` | SPLIT | L7 | [TASK-15-29-02](tasks/FEAT-15/Task-15-29-02.md) | `2d3bc481` docs(FEAT-15): split TASK-15-30 into atomic sub-tasks for entry-level execution |
| [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md) — Wire `KUiRoleButton` (`0x9080_eb56`) dynamic portrait swap on `KUiPlayerBar[BtnRoleInfo]` | SPLIT | L8 | [TASK-15-30-01](tasks/FEAT-15/Task-15-30-01.md) | `2d3bc481` docs(FEAT-15): split TASK-15-30 into atomic sub-tasks for entry-level execution |
| [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md) — Spawn `KUiSysMsgCentre` (`0x10a1_c4b0`) floating system-notification icon queue | SPLIT | L9 | [TASK-15-30-02](tasks/FEAT-15/Task-15-30-02.md) | `2d3bc481` docs(FEAT-15): split TASK-15-30 into atomic sub-tasks for entry-level execution |
| [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md) — Wire DoScriptAction::OpenWindow Routing and Remove Fabricated 0x001a / 1001..1003 OpenUiSync Handlers | SPLIT | L2 | TASK-16-07-02, [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `3971e4f8` docs(FEAT-15): split TASK-15-31 into atomic sub-tasks for entry-level execution |
| [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) — Enforce Authoritative OpenUiSync (0x00..=0x15) Dispatch and Migrate Battlefield (0x06) & Arena (0x0a) | SPLIT | L3 | TASK-05-15-01, [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md) | `3971e4f8` docs(FEAT-15): split TASK-15-31 into atomic sub-tasks for entry-level execution |
| [TASK-15-32](tasks/FEAT-15/Task-15-32.md) — Unify S2C 0x7c KUiCountDown on NpcDialogState (Seconds Unit, FirstBtn=1/BtnClose=0, Silent Timeout) | DIRECT | L4 | [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) | `1f840f24` docs(FEAT-15): clarify and harden TASK-15-32 for entry-level execution |
| [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) — Close `KUiOptions` Stage-2 Integration Debt (`OptionsRuntimeToggles`, `BtnHelp`, Resolution Dropdown) | SPLIT | L4 | [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) | `096ef907` docs(FEAT-15): split TASK-15-33 into atomic sub-tasks for entry-level execution |
| [TASK-15-33-02](tasks/FEAT-15/Task-15-33-02.md) — Wire `KUiSelServer` Realm Paging, `KUiLogin` Mini-Keyboard Clicks & `KUiSelPlayer`/`KUiNewPlayer` Stage-2 Debt | SPLIT | L5 | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md) | `096ef907` docs(FEAT-15): split TASK-15-33 into atomic sub-tasks for entry-level execution |
| [TASK-15-33-03](tasks/FEAT-15/Task-15-33-03.md) — Wire `KUiConnectInfo` `AccountAction` (`0x0a`/`0x0b`) and `SCRIPT_CONNECT_INFO_*` Handlers | SPLIT | L6 | [TASK-15-33-02](tasks/FEAT-15/Task-15-33-02.md) | `096ef907` docs(FEAT-15): split TASK-15-33 into atomic sub-tasks for entry-level execution |
| [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md) — Fix `COUNTDOWN_DIALOG_HASH` Collision & Wire `KUiCountDown` (`0x9d31_33c1`) in `npc_dialog_panel.rs` and `host.rs` | SPLIT | L5 | [TASK-10-15-02](tasks/FEAT-10/Task-10-15-02.md), TASK-10-15-03, [TASK-15-32](tasks/FEAT-15/Task-15-32.md) | `653560ce` docs(FEAT-15): split TASK-15-34 into atomic sub-tasks for entry-level execution |
| [TASK-15-34-02](tasks/FEAT-15/Task-15-34-02.md) — Replace Synthetic `alerts.rs` (`KUiFollowInfo*`) with Real Shipped PAK Layouts (`0x9910_4a54`, `0xd89b_d846`, `0xc772_07d1`) | SPLIT | L6 | [TASK-15-29-01](tasks/FEAT-15/Task-15-29-01.md), [TASK-15-32](tasks/FEAT-15/Task-15-32.md), [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md) | `653560ce` docs(FEAT-15): split TASK-15-34 into atomic sub-tasks for entry-level execution |
| [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md) — Replace Synthetic `help.rs` (`KUiHelper/2/Trusteeship/Cdkey`) with Real Shipped PAK Layouts (`0xba19_49a7`, `0xf8f5_17a8`, `0x97e4_70c1`, `0x7cb7_808d`) | SPLIT | L7 | [TASK-15-33-01](tasks/FEAT-15/Task-15-33-01.md), [TASK-15-34-02](tasks/FEAT-15/Task-15-34-02.md) | `653560ce` docs(FEAT-15): split TASK-15-34 into atomic sub-tasks for entry-level execution |
| [TASK-15-35-01](tasks/FEAT-15/Task-15-35-01.md) — Replace Synthetic Overlay on `parade_item.rs` with Real `0x6900_0935` `WndObjectBox` Equip Slots, Icons & Tooltips | SPLIT | L5 | [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md), [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md) | `eac1a7b3` docs(FEAT-15): split TASK-15-35 into atomic sub-tasks for entry-level execution |
| [TASK-15-35-02](tasks/FEAT-15/Task-15-35-02.md) — Replace Synthetic Overlay on `friends.rs` with Native `0x701d_2957` `MemberList` `WndList` & `FriendScroll` `WndScrollBar` | SPLIT | L2 | [TASK-15-27-02](tasks/FEAT-15/Task-15-27-02.md) | `eac1a7b3` docs(FEAT-15): split TASK-15-35 into atomic sub-tasks for entry-level execution |
| [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md) — Replace Synthetic Overlay on `mail.rs`, Compose `InBox`/`OutBox`/`MailList`/`Mail` Sub-Layouts & Bind `WndEdit` Compose Fields | SPLIT | L5 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) | `eac1a7b3` docs(FEAT-15): split TASK-15-35 into atomic sub-tasks for entry-level execution |
| [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md) — Replace Synthetic Overlays on `crafting.rs` with Real PAK Widgets & Fix `BaguaCompose` (`0x14f2_0c20`) | SPLIT | L5 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) | `4f60d2a2` docs(FEAT-15): split TASK-15-36 into atomic sub-tasks for entry-level execution |
| [TASK-15-36-02](tasks/FEAT-15/Task-15-36-02.md) — Replace Synthetic Overlays on `enhance.rs` with Real PAK Widgets | SPLIT | L5 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md) | `4f60d2a2` docs(FEAT-15): split TASK-15-36 into atomic sub-tasks for entry-level execution |
| [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md) — Replace Synthetic Overlays & Fake Action Boxes on `collection.rs` with Real PAK Widgets | SPLIT | L6 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md), [TASK-15-35-01](tasks/FEAT-15/Task-15-35-01.md) | `4f60d2a2` docs(FEAT-15): split TASK-15-36 into atomic sub-tasks for entry-level execution |
| [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md) — Replace Synthetic Overlays on `left_pearl.rs` & Wire `KUiLeftPearlBagFilter` (`0x17b7_46ac`) | SPLIT | L7 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md), [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md) | `4f60d2a2` docs(FEAT-15): split TASK-15-36 into atomic sub-tasks for entry-level execution |
| [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md) — Replace Synthetic Overlays on `meridian.rs` (`0xe044_acb4` & F3 Overlay Bar) with Real PAK Widgets | SPLIT | L8 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-10-17-02](tasks/FEAT-10/Task-10-17-02.md), [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md) | `4f60d2a2` docs(FEAT-15): split TASK-15-36 into atomic sub-tasks for entry-level execution |
| [TASK-15-37-01](tasks/FEAT-15/Task-15-37-01.md) — Replace Synthetic Overlays & Fallback Buttons on `arena.rs` (14 Present PAK Layouts & 4 Absent NVN Fallbacks) | SPLIT | L4 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) | `180a01c1` docs(FEAT-15): split TASK-15-37 into atomic sub-tasks for entry-level execution |
| [TASK-15-37-02](tasks/FEAT-15/Task-15-37-02.md) — Replace Synthetic Overlays & Fallback Buttons on `battlefield.rs` (5 Present PAK Layouts) | SPLIT | L4 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) | `180a01c1` docs(FEAT-15): split TASK-15-37 into atomic sub-tasks for entry-level execution |
| [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md) — Replace Synthetic Overlays & Fallback Buttons on `bounty.rs` (4 Present PAK Layouts & 4 Absent Killer/Dice Fallbacks) | SPLIT | L4 | [TASK-10-16](tasks/FEAT-10/Task-10-16.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md) | `180a01c1` docs(FEAT-15): split TASK-15-37 into atomic sub-tasks for entry-level execution |
| [TASK-15-38-01](tasks/FEAT-15/Task-15-38-01.md) — Wire `EnhanceUiState` `on_open_ui` (13 IDs), Shipped PAK Layouts (`0x09`/`0x0b`/`0x14`) & Lua `DoScript` Routing | SPLIT | L6 | TASK-05-15-01, [TASK-15-31-01](tasks/FEAT-15/Task-15-31-01.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-36-02](tasks/FEAT-15/Task-15-36-02.md), TASK-16-07-02, [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `035c12e7` docs(FEAT-15): split TASK-15-38 into atomic sub-tasks for entry-level execution |
| [TASK-15-38-02](tasks/FEAT-15/Task-15-38-02.md) — Typed `EnhanceItem2`, `StuffEpurate` & `CommonEnhance`/`EquipEvolution` (`C2S 0x55/0x07`) Packet Submission | SPLIT | L7 | TASK-05-20-01, [TASK-15-38-01](tasks/FEAT-15/Task-15-38-01.md) | `035c12e7` docs(FEAT-15): split TASK-15-38 into atomic sub-tasks for entry-level execution |
| [TASK-15-38-03](tasks/FEAT-15/Task-15-38-03.md) — Consume `EnhanceCatalog`, `EquipFeedCatalog`, `ItemRuleTables` & `EquipRecycleTable` Tooltips in `EnhanceUiState` | SPLIT | L8 | [TASK-14-13-01](tasks/FEAT-14/Task-14-13-01.md), [TASK-14-13-02](tasks/FEAT-14/Task-14-13-02.md), [TASK-15-38-02](tasks/FEAT-15/Task-15-38-02.md) | `035c12e7` docs(FEAT-15): split TASK-15-38 into atomic sub-tasks for entry-level execution |
| [TASK-15-38-04](tasks/FEAT-15/Task-15-38-04.md) — Wire `WeaponEffectActive` Legacy `OperationRequest(0x37/0x39/0x3a)` Toggle in `BattlefieldUiState` | SPLIT | L0 | — | `035c12e7` docs(FEAT-15): split TASK-15-38 into atomic sub-tasks for entry-level execution |
| [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md) — Wire Crafting/Gather Reachability (`OpenUiSync 0x0c/0x0f/0x10`, `OPEN_TARGET_TABLE`, F5 `LiveSkillRecipeOpen`) & Prune Dead `LifeSkillIcon` | SPLIT | L9 | TASK-05-15-01, [TASK-13-20-01](tasks/FEAT-13/Task-13-20-01.md), [TASK-14-14](tasks/FEAT-14/Task-14-14.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md), [TASK-15-38-03](tasks/FEAT-15/Task-15-38-03.md), TASK-16-07-02, [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `f7402bbe` docs(FEAT-15): split TASK-15-39 into atomic sub-tasks for entry-level execution |
| [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md) — Live `CraftCatalog` Consumers, PAK Widget Text/Occlusion Sync & `ScreenHost::set_compose_progress` | SPLIT | L10 | [TASK-14-14](tasks/FEAT-14/Task-14-14.md), [TASK-15-29-02](tasks/FEAT-15/Task-15-29-02.md), [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md), [TASK-15-39-01](tasks/FEAT-15/Task-15-39-01.md) | `f7402bbe` docs(FEAT-15): split TASK-15-39 into atomic sub-tasks for entry-level execution |
| [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md) — Typed `C2sBaGuaSuit::Sub2` (`BaGuaComposeArgs`) & Legacy `NewGather` Lifecycle (`OperationRequest` `0x2a`/`0x18`/`0x07`) | SPLIT | L11 | [TASK-14-14](tasks/FEAT-14/Task-14-14.md), TASK-15-27-01, [TASK-15-36-01](tasks/FEAT-15/Task-15-36-01.md), [TASK-15-39-02](tasks/FEAT-15/Task-15-39-02.md) | `f7402bbe` docs(FEAT-15): split TASK-15-39 into atomic sub-tasks for entry-level execution |
| [TASK-15-40-01](tasks/FEAT-15/Task-15-40-01.md) — Replace `EquipShop` Synthetic Overlay with Native `\ui\第三版\黑店.ini` (`0x6d50_8f6f`) Bindings | SPLIT | L6 | [TASK-15-34-01](tasks/FEAT-15/Task-15-34-01.md) | `1427a322` docs(FEAT-15): split TASK-15-40 into atomic sub-tasks for entry-level execution |
| [TASK-15-40-02](tasks/FEAT-15/Task-15-40-02.md) — Implement `KUiOfflineTrade` (`OpenUiSync 0x0f`, `提交物品框_小.ini` `0xdd76_7221`) & `C2S 0x26` (`0x39`/`0x3a`) Wiring | SPLIT | L12 | TASK-05-15-01, [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-39-03](tasks/FEAT-15/Task-15-39-03.md), [TASK-15-40-01](tasks/FEAT-15/Task-15-40-01.md) | `1427a322` docs(FEAT-15): split TASK-15-40 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md) — Wire Chat/Progression Routing & Implement `KUiMomentum` (`0x4023ae09`) + `KUiFair`/`KUiFairHelp` (`0x8be35454`/`0x76d0c09b`) | SPLIT | L9 | [TASK-11-10-03](tasks/FEAT-11/Task-11-10-03.md), [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md) | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) — Implement PAK-Backed `KUiCharmFrame`/`Main`/`Rank` (`0xddac3226`/`0x9a1382f9`/`0x6890f23a`) & `KUiPetBook`/`KUiPetCompose` (`0xd9093900`/`0x409f07a1`) | SPLIT | L10 | [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md), [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md) | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-41-03](tasks/FEAT-15/Task-15-41-03.md) — Bind `KUiMeridian`, `KUiLeftPearl*` & `KUiCollection*` to R-11 State/Actions and Remove Speculative `S2C 0x92`/`0x9b` Reads | SPLIT | L11 | [TASK-14-16-04](tasks/FEAT-14/Task-14-16-04.md), [TASK-15-36-03](tasks/FEAT-15/Task-15-36-03.md), [TASK-15-36-04](tasks/FEAT-15/Task-15-36-04.md), [TASK-15-36-05](tasks/FEAT-15/Task-15-36-05.md), [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md) | `7b8c2f09` docs(FEAT-15): split TASK-15-41 into atomic sub-tasks for entry-level execution |
| [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md) — Wire `FriendsUiState` (`S2C 0x3e`) & `MailUiState` (`S2C 0xa6`, `Open("MailBox")`, `KUiSysMsgCentre` Badge) onto `GameSession` (Origin: R-12A) | SPLIT | L13 | [TASK-15-30-03](tasks/FEAT-15/Task-15-30-03.md), [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-35-02](tasks/FEAT-15/Task-15-35-02.md), [TASK-15-35-03](tasks/FEAT-15/Task-15-35-03.md), [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md), [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) | `c8288338` docs(FEAT-15): split TASK-15-42 into atomic sub-tasks for entry-level execution |
| [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md) — Wire Remaining 6 Chat HUD Buttons, Hidden Dropdowns & PAK-Backed `KUiFaceSelector` (`0xd210_026c`), Gesture Popup (`0x5f81_df5e`) & Cancel-Interaction (`0xce71_3405`) (Origin: R-12A) | SPLIT | L14 | [TASK-15-41-01](tasks/FEAT-15/Task-15-41-01.md), [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md), [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md), TASK-18-09 | `c8288338` docs(FEAT-15): split TASK-15-42 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) — Wire PAK-Backed Tong Sub-Screens, `WndEdit` Inputs & `UiTongTotem` (`tongtotem.txt` / `S2C 0x78`) | SPLIT | L15 | [TASK-15-42-02](tasks/FEAT-15/Task-15-42-02.md), [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md) — Wire Party Wheel Scroll (`handle_party_scroll`) & Activate 11-Action `ExtendedPlayerSocialMenuState` | SPLIT | L16 | [TASK-15-42-01](tasks/FEAT-15/Task-15-42-01.md), [TASK-15-43-01](tasks/FEAT-15/Task-15-43-01.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-43-03](tasks/FEAT-15/Task-15-43-03.md) — Wire Master-Prentice Routing & `CDC 0x80` Refresh and Incoming `S2C 0x52` Interactive Prompt | SPLIT | L17 | [TASK-15-43-02](tasks/FEAT-15/Task-15-43-02.md), [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md), [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) | `016b7901` docs(FEAT-15): split TASK-15-43 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md) — Wire F11 KUiTaskCan (Non-Overlapping Layout) & All 6 SCRIPT_QUEST_* Controls | SPLIT | L13 | [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md) — Wire NPC Talk Portrait [NpcPic]/[ImgHead] on 提示.ini (0x6c932e86) & 提示2.ini (0x9e4a9744) | SPLIT | L14 | [TASK-15-44-01](tasks/FEAT-15/Task-15-44-01.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-03](tasks/FEAT-15/Task-15-44-03.md) — Route DiceWeave, Promote BountyUiState Setters & Wire C2S 0x6a/0x52/0x55/0x09 + MonthlyGoals/Activity Tables | SPLIT | L13 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md), TASK-05-20-01, [TASK-15-31-02](tasks/FEAT-15/Task-15-31-02.md), [TASK-15-37-03](tasks/FEAT-15/Task-15-37-03.md), [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-44-04](tasks/FEAT-15/Task-15-44-04.md) — Implement PAK-Backed KUiPopFrame (0x3c63d8e0) & KUiLargeMsg (0x75dd6f86) Table Consumers | SPLIT | L15 | [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md), [TASK-15-44-02](tasks/FEAT-15/Task-15-44-02.md), [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) | `257e8812` docs(FEAT-15): split TASK-15-44 into atomic sub-tasks for entry-level execution |
| [TASK-15-45-01](tasks/FEAT-15/Task-15-45-01.md) — Wire WorldSearchCatalog, All-118 map_links.ini Sections & WorldMapSearchState on KUiWorldmap | SPLIT | L0 | TASK-12-07-01 | `8eeca765` docs(FEAT-15): split TASK-15-45 into atomic sub-tasks for entry-level execution |
| [TASK-15-45-02](tasks/FEAT-15/Task-15-45-02.md) — Render & Hit-Test MapTrafficEntry, Regional map_links Hotspots & KUiWorldmapButton Tooltips | SPLIT | L1 | [TASK-15-45-01](tasks/FEAT-15/Task-15-45-01.md) | `8eeca765` docs(FEAT-15): split TASK-15-45 into atomic sub-tasks for entry-level execution |
| [TASK-15-45-03](tasks/FEAT-15/Task-15-45-03.md) — Wire MinimapControlState, 8 Orphaned Map Scripts & PAK-Backed KUiInputPos (0xbbf575a6) | SPLIT | L2 | [TASK-15-45-02](tasks/FEAT-15/Task-15-45-02.md) | `8eeca765` docs(FEAT-15): split TASK-15-45 into atomic sub-tasks for entry-level execution |
| [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md) — Upgrade `RolePreviewRenderer` (Weapons, Mount, Cosmetics, `[3DEffect]`, `ActionSelected`) & Live F3 Tab 0 Equipment Sync | SPLIT | L7 | [TASK-07-11-02](tasks/FEAT-07/Task-07-11-02.md), [TASK-07-11-03](tasks/FEAT-07/Task-07-11-03.md), [TASK-07-11-04](tasks/FEAT-07/Task-07-11-04.md) | `01aef3ec` docs(FEAT-15): split TASK-15-46 into atomic sub-tasks for entry-level execution |
| [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md) — Migrate F3 Tab 0 to `KWndNpcView` (`set_model_view`) & Wire F3 Tab 2 `TabPage_2_PetView` 3D Preview | SPLIT | L11 | [TASK-10-19-02](tasks/FEAT-10/Task-10-19-02.md), [TASK-15-41-02](tasks/FEAT-15/Task-15-41-02.md), [TASK-15-46-01](tasks/FEAT-15/Task-15-46-01.md) | `01aef3ec` docs(FEAT-15): split TASK-15-46 into atomic sub-tasks for entry-level execution |
| [TASK-15-46-03](tasks/FEAT-15/Task-15-46-03.md) — Wire `KUiIbPreview` (`0xe497f5d8`) 3D Try-On & Generic `KWndModel` / `KWndModel_Dice` / `KWndEffect` Preview Bindings | SPLIT | L12 | [TASK-15-26-02](tasks/FEAT-15/Task-15-26-02.md), [TASK-15-46-02](tasks/FEAT-15/Task-15-46-02.md) | `01aef3ec` docs(FEAT-15): split TASK-15-46 into atomic sub-tasks for entry-level execution |
| [TASK-15-47-02](tasks/FEAT-15/Task-15-47-02.md) — Wire Weather/Game Audio Events, Thunder Flares, UI Hover/Click Slots & Multi-Track Title BGM | SPLIT | L0 | TASK-15-47-01 | `a4fdae67` docs(FEAT-15): split TASK-15-47 into atomic sub-tasks for entry-level execution |
| [TASK-15-47-03](tasks/FEAT-15/Task-15-47-03.md) — Track Live Looping Voice IDs in `WorldAudioDirector` for Per-Voice Position Updates and Stops | SPLIT | L1 | [TASK-09-05](tasks/FEAT-09/Task-09-05.md), [TASK-15-47-02](tasks/FEAT-15/Task-15-47-02.md) | `a4fdae67` docs(FEAT-15): split TASK-15-47 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-01](tasks/FEAT-15/Task-15-48-01.md) — Wire DNS `ServerEndpoint` & `SessionSecurityMode` in Login Catalog, Bishop & GameServer Transport | SPLIT | L0 | TASK-04-07-01, TASK-04-07-02 | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-02](tasks/FEAT-15/Task-15-48-02.md) — Wire PAK-Backed `KUiLogo` Boot Splash & `KUiLoading` World-Entry Overlay | SPLIT | L7 | [TASK-06-08-04](tasks/FEAT-06/Task-06-08-04.md), [TASK-15-48-01](tasks/FEAT-15/Task-15-48-01.md) | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md) — Wire Bishop 2FA (`KUiInputDynamicPassword`) & AntiPlug (`KUiAntiPlug` -> `C2S 0x49`) | SPLIT | L8 | [TASK-15-48-02](tasks/FEAT-15/Task-15-48-02.md) | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |
| [TASK-15-48-04](tasks/FEAT-15/Task-15-48-04.md) — Add GameServer Receive-Idle Timeout & `KUiConnectInfo` World-Disconnect Modal | SPLIT | L9 | [TASK-15-48-03](tasks/FEAT-15/Task-15-48-03.md) | `b8a3716a` docs(FEAT-15): split TASK-15-48 into atomic sub-tasks for entry-level execution |

### FEAT-16 (6 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md) — Wire S2C 0x28 Talk Callback (C2S 0x55/0x01), str_ids/dw_param & Say str_id | SPLIT | L0 | TASK-05-15-02 | `b6aaeb79` docs(FEAT-16): split TASK-16-07 into atomic sub-tasks for entry-level execution |
| [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) — Wire S2C 0x28 msg_type 5..=8 Audio/DoScript Dispatch and Switch S2C 0x7a to BattleReportSync | SPLIT | L1 | TASK-05-15-01, TASK-05-15-02, [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), TASK-16-07-02 | `b6aaeb79` docs(FEAT-16): split TASK-16-07 into atomic sub-tasks for entry-level execution |
| [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md) — Wire Merchant Coin Purchases (`validate_buy_with_coin`) & Buy Modal Xu/Coin Toggle | SPLIT | L12 | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md) | `ef80de24` docs(FEAT-16): split TASK-16-08 into atomic sub-tasks for entry-level execution |
| [TASK-16-08-02](tasks/FEAT-16/Task-16-08-02.md) — Wire Live Repair Price Estimation, `JudgeBtn` Identify Mode (`C2S 0x2d`) & Shop `BtnHelp` | SPLIT | L13 | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-08-01](tasks/FEAT-16/Task-16-08-01.md) | `ef80de24` docs(FEAT-16): split TASK-16-08 into atomic sub-tasks for entry-level execution |
| [TASK-16-09-01](tasks/FEAT-16/Task-16-09-01.md) — Add 14-Type gtask_condition Evaluator, Dialog Projections & 4 Quest/Activity Config Tables in jx2-quest | SPLIT | L0 | — | `61e3bbc6` docs(FEAT-16): split TASK-16-09 into atomic sub-tasks for entry-level execution |
| [TASK-16-09-02](tasks/FEAT-16/Task-16-09-02.md) — Wire QuestTriggerTables, Acceptable Quests, Checked Task Values, Config Tables & Extended Say (C2S 0x65) in GameSession | SPLIT | L12 | [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-16-07-01](tasks/FEAT-16/Task-16-07-01.md), [TASK-16-07-03](tasks/FEAT-16/Task-16-07-03.md), [TASK-16-09-01](tasks/FEAT-16/Task-16-09-01.md) | `61e3bbc6` docs(FEAT-16): split TASK-16-09 into atomic sub-tasks for entry-level execution |

### FEAT-17 (10 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) — Wire Trade Yinpiao Extra-Currency Pipeline & `KUiTrade` (`0x69104ac6`) `BtnHelp` | SPLIT | L8 | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md), [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md) | `952e7833` docs(FEAT-17): split TASK-17-11 into atomic sub-tasks for entry-level execution |
| [TASK-17-11-02](tasks/FEAT-17/Task-17-11-02.md) — Enable `KUiStallManage` (`BtnViewMessage`/`BtnHelp`) & `KUiStall` (`BtnLeftMessage`/`BtnHelp`) Controls | SPLIT | L9 | [TASK-14-11-02](tasks/FEAT-14/Task-14-11-02.md), [TASK-15-34-03](tasks/FEAT-15/Task-15-34-03.md), [TASK-17-11-01](tasks/FEAT-17/Task-17-11-01.md) | `952e7833` docs(FEAT-17): split TASK-17-11 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) — Unify `GameSession` `FriendListStore`, Expand Blacklist Filtering & Persist Blacklist INI (Origin: R-12A) | SPLIT | L11 | [TASK-05-19-03](tasks/FEAT-05/Task-05-19-03.md) | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) — Wire `GameSession` `MailStore` (`S2C 0xa6`), Chat Filter/Cost/Interval/Ban Policies & Vitals Gate (Origin: R-12A) | SPLIT | L12 | [TASK-05-18-03](tasks/FEAT-05/Task-05-18-03.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-12-03](tasks/FEAT-17/Task-17-12-03.md) — Parse Emote & Gesture PAK Tables (`EmoteCatalog`) & Wire into `GameSession` (Origin: R-12A) | SPLIT | L13 | [TASK-17-12-02](tasks/FEAT-17/Task-17-12-02.md) | `5fbca750` docs(FEAT-17): split TASK-17-12 into atomic sub-tasks for entry-level execution |
| [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) — Wire Guild Totem Catalog, `S2C 0x78` `TongBaseRefresh` & `C2S 0x48` Guild Action Alignment | SPLIT | L12 | [TASK-05-17-04](tasks/FEAT-05/Task-05-17-04.md), [TASK-05-20-02](tasks/FEAT-05/Task-05-20-02.md), [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md) | `8c4239f1` docs(FEAT-17): split TASK-17-13 into atomic sub-tasks for entry-level execution |
| [TASK-17-13-02](tasks/FEAT-17/Task-17-13-02.md) — Wire `ROOM_GUILD_BOX = 19` into `GameSession` Storage & Item Move Flow | SPLIT | L13 | [TASK-17-13-01](tasks/FEAT-17/Task-17-13-01.md) | `8c4239f1` docs(FEAT-17): split TASK-17-13 into atomic sub-tasks for entry-level execution |
| [TASK-17-14-01](tasks/FEAT-17/Task-17-14-01.md) — Type S2C 0x52..0x54 & 0x7d Interactive Action Decoders in jx2-protocol (Origin: R-12B) | SPLIT | L7 | [TASK-05-18-01](tasks/FEAT-05/Task-05-18-01.md), [TASK-05-18-02](tasks/FEAT-05/Task-05-18-02.md) | `b081f4d3` docs(FEAT-17): split TASK-17-14 into atomic sub-tasks for entry-level execution |
| [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) — Wire Party MemberAttrSync/Overrides, Prompt TTL Expiry, and Master-Prentice S2C 0x7f Control & C2S 0x57 Emitters (Origin: R-12B) | SPLIT | L12 | TASK-05-20-01, [TASK-05-20-03](tasks/FEAT-05/Task-05-20-03.md), [TASK-17-12-01](tasks/FEAT-17/Task-17-12-01.md) | `b081f4d3` docs(FEAT-17): split TASK-17-14 into atomic sub-tasks for entry-level execution |
| [TASK-17-14-03](tasks/FEAT-17/Task-17-14-03.md) — Wire Interactive Player Action Handshake (S2C 0x52..0x54/0x7d, C2S 0x3d..0x3f) & ParityS2cEvents in GameSession (Origin: R-12B) | SPLIT | L13 | [TASK-17-14-01](tasks/FEAT-17/Task-17-14-01.md), [TASK-17-14-02](tasks/FEAT-17/Task-17-14-02.md) | `b081f4d3` docs(FEAT-17): split TASK-17-14 into atomic sub-tasks for entry-level execution |

### FEAT-18 (5 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-18-11-02](tasks/FEAT-18/Task-18-11-02.md) — Register 20 Client-Closure `KLuaScript` Bindings & Add `OpenWindow` Trailing Arguments | SPLIT | L0 | TASK-18-11-01 | `95b38490` docs(FEAT-18): split TASK-18-11 into atomic sub-tasks for entry-level execution |
| [TASK-18-12-01](tasks/FEAT-18/Task-18-12-01.md) — Wire `ShortcutRuntime` VFS Binding, World/UI State Sync & `SayEmote` Resolution in `ScreenHost` | SPLIT | L1 | [TASK-18-11-02](tasks/FEAT-18/Task-18-11-02.md) | `23adbc8c` docs(FEAT-18): split TASK-18-12 into atomic sub-tasks for entry-level execution |
| [TASK-18-12-02](tasks/FEAT-18/Task-18-12-02.md) — Handle Remaining Unowned `OpenTarget` (5) & `SwitchTarget` (4) Variants and `SwitchToggle` `mode` in `ScreenHost` | SPLIT | L2 | [TASK-18-12-01](tasks/FEAT-18/Task-18-12-01.md) | `23adbc8c` docs(FEAT-18): split TASK-18-12 into atomic sub-tasks for entry-level execution |
| [TASK-18-12-03](tasks/FEAT-18/Task-18-12-03.md) — Wire Unowned `ScriptHostCommand` Handlers (`SetFullWindow`, `SwitchScreen`, `HoldCursor`, `PrintScreen`, `Set3D`, `SwitchPrivateMsgMode`, `MouseAction`) | SPLIT | L3 | [TASK-18-12-02](tasks/FEAT-18/Task-18-12-02.md) | `23adbc8c` docs(FEAT-18): split TASK-18-12 into atomic sub-tasks for entry-level execution |
| [TASK-18-12-04](tasks/FEAT-18/Task-18-12-04.md) — Complete `key_event_to_shortcut`, Add `mouse_event_to_shortcut` & World-Viewport Mouse Shortcut Dispatch | SPLIT | L4 | TASK-18-11-03, [TASK-18-12-03](tasks/FEAT-18/Task-18-12-03.md) | `23adbc8c` docs(FEAT-18): split TASK-18-12 into atomic sub-tasks for entry-level execution |

### FEAT-19 (1 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-19-08](tasks/FEAT-19/Task-19-08.md) — Add macOS .app Bundle (Info.plist) & Linux .desktop/AppDir Packaging Targets to jx2-xtask | DIRECT | L0 | TASK-19-07-01 | `1be739da` docs(FEAT-19): clarify and harden TASK-19-08 for entry-level execution |

### FEAT-21 (1 reviewed)

| Task | Class | Level | Depends on (Planned only shown as links) | Creation / review commit |
|---|---|---:|---|---|
| [TASK-21-19-02](tasks/FEAT-21/Task-21-19-02.md) — Add client-side player follow (`start_follow_player`, `clear_follow_player`, `follow_target_dw_id`) on `GameSession` | SPLIT | L0 | TASK-21-19-01 | `31232854` docs(FEAT-21): split TASK-21-19 into atomic sub-tasks for entry-level execution |
