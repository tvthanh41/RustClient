# TASK INDEX: FEAT-13 — Combat, Martial Arts Skills & Missiles

[Master index](../MASTER_TASK_INDEX.md) · [Feature specification](../../features/FEAT-13-COMBAT-SKILL-MISSILE.md)

| Total tasks | Completed | In progress | Planned |
| :---: | :---: | :---: | :---: |
| 19 | 0 | 0 | 19 |

Start with TASK-13-01. Follow the listed prerequisites, including TASK-13-18 before TASK-13-09. Each task requires review before the next starts.

| Task | Title | Depends on | Status |
| :--- | :--- | :--- | :--- |
| [TASK-13-01](Task-13-01.md) | Load canonical skill definitions | — | [ ] Planned |
| [TASK-13-02](Task-13-02.md) | Resolve per-level combat parameters | [TASK-13-01](Task-13-01.md) | [ ] Planned |
| [TASK-13-03](Task-13-03.md) | Apply learned-skill records to the local player | [TASK-13-01](Task-13-01.md) | [ ] Planned |
| [TASK-13-04](Task-13-04.md) | Track combat cooldowns on the world clock | [TASK-13-02](Task-13-02.md), [TASK-13-03](Task-13-03.md) | [ ] Planned |
| [TASK-13-05](Task-13-05.md) | Validate local cast requests and targets | [TASK-13-04](Task-13-04.md) | [ ] Planned |
| [TASK-13-06](Task-13-06.md) | Route cast commands through existing packet codecs | [TASK-13-05](Task-13-05.md) | [ ] Planned |
| [TASK-13-07](Task-13-07.md) | Advance accepted casts through world action stages | [TASK-13-06](Task-13-06.md) | [ ] Planned |
| [TASK-13-08](Task-13-08.md) | Load missile definitions and resource references | [TASK-13-02](Task-13-02.md) | [ ] Planned |
| [TASK-13-09](Task-13-09.md) | Decode missile phase and removal messages | [TASK-13-18](Task-13-18.md) | [ ] Planned |
| [TASK-13-10](Task-13-10.md) | Spawn and step missiles on the world tick | [TASK-13-09](Task-13-09.md) | [ ] Planned |
| [TASK-13-11](Task-13-11.md) | Present missile phases and retire finished effects | [TASK-13-10](Task-13-10.md) | [ ] Planned |
| [TASK-13-12](Task-13-12.md) | Decode numeric combat feedback frames | [TASK-13-09](Task-13-09.md) | [ ] Planned |
| [TASK-13-13](Task-13-13.md) | Render authoritative numeric overhead feedback | [TASK-13-11](Task-13-11.md), [TASK-13-12](Task-13-12.md) | [ ] Planned |
| [TASK-13-14](Task-13-14.md) | Apply local status sync and death preservation | [TASK-13-13](Task-13-13.md) | [ ] Planned |
| [TASK-13-15](Task-13-15.md) | Present proven status visual effects | [TASK-13-14](Task-13-14.md) | [ ] Planned |
| [TASK-13-16](Task-13-16.md) | Persist and display verified QuickBar selections | [TASK-13-07](Task-13-07.md), [TASK-13-15](Task-13-15.md) | [ ] Planned |
| [TASK-13-17](Task-13-17.md) | Route mouse and hotkey actions into cast admission | [TASK-13-15](Task-13-15.md), [TASK-13-16](Task-13-16.md) | [ ] Planned |
| [TASK-13-18](Task-13-18.md) | Load selected combat assets in the original archive profile | [TASK-13-07](Task-13-07.md), [TASK-13-08](Task-13-08.md) | [ ] Planned |
| [TASK-13-19](Task-13-19.md) | Verify the combat loop through the session entry points | [TASK-13-11](Task-13-11.md), [TASK-13-13](Task-13-13.md), [TASK-13-15](Task-13-15.md), [TASK-13-17](Task-13-17.md), [TASK-13-18](Task-13-18.md) | [ ] Planned |
