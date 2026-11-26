---
name: auto-task-runner
description: Autonomously executes a module's tasks and sub-tasks using isolated sub-agent sessions (Neon - High for complexity triage, requirement clarification, and code review; Hydrogen - High or Hydrogen - Medium for implementation/fixes based on complexity) to minimize token consumption. Trigger when the user asks to complete or run tasks for a specific item or module (e.g., "run item 11-07").
---

# Autonomous Task Runner (Isolated Context Protocol)

When the user requests to complete the tasks and sub-tasks of a target item or module (e.g., `11-07`), act strictly as an **Orchestrator**. Do not write implementation code, assess task complexity, or perform deep code reviews directly in the main conversation thread. Instead, delegate every step to isolated sub-agents to keep the main context window minimal.

## Execution Rules

1. **Token & Context Hygiene:**
   - Every delegation to **Neon - High**, **Hydrogen - High**, or **Hydrogen - Medium** MUST spawn a fresh, isolated sub-agent session.
   - Pass only the minimum required payload (the specific sub-task description, target file paths, acceptance criteria, or `git diff`). Never pass full conversation histories.
   - Rely on the filesystem (task markdown files and codebase changes) as the single source of truth for state.

2. **Task Discovery:**
   - Locate and read the task file corresponding to the requested item (e.g., `docs\tasks\FEAT-11\INDEX.md` or the master index).
   - Parse all pending tasks and sub-tasks marked as incomplete (`[ ]`).
   - Process them sequentially, one sub-task at a time.

## Sub-Task Execution Loop

For each pending sub-task, execute the following state machine:

### Step 0: Complexity Assessment (`Neon - High`)
- **Skip Condition:** If the sub-task in the task file already explicitly specifies `[Complexity: High]` or `[Complexity: Medium]`, use that designation and skip directly to **Step 1**.
- **Action:** Delegate complexity triage to **Neon - High** (fresh context).
- **Input Payload:** Provide only the current sub-task description, acceptance criteria, and relevant target file paths.
- **Instruction to Neon - High:** Evaluate the technical complexity of this sub-task (architecture impact, multi-file dependencies, edge cases, algorithmic difficulty). Return strictly one tag:
  - `COMPLEXITY: HIGH` (for complex logic, core architecture changes, cross-module integrations, or tricky state management).
  - `COMPLEXITY: MEDIUM` (for standard CRUD, routine UI/API updates, isolated logic, or straightforward refactoring).

### Step 1: Implementation (`Hydrogen - High` or `Hydrogen - Medium`)
- **Model Routing:**
  - If `COMPLEXITY: HIGH` -> Delegate to **Hydrogen - High** (fresh context).
  - If `COMPLEXITY: MEDIUM` -> Delegate to **Hydrogen - Medium** (fresh context).
- **Input Payload:** Provide only the current sub-task details, acceptance criteria, and relevant source file paths.
- **Instruction to Executor:** Implement the sub-task cleanly. If any requirement is ambiguous or missing, stop immediately and return a structured list of clarification questions tagged with `STATUS: NEEDS_CLARIFICATION`. Otherwise, complete the code changes and return `STATUS: COMPLETED` along with modified file paths.

### Step 2: Requirement Clarification (`Neon - High`) — *Conditional*
- **Trigger:** The executor returns `STATUS: NEEDS_CLARIFICATION`.
- **Action:** Delegate the questions to **Neon - High** (fresh context).
- **Input Payload:** The executor's specific questions + file paths to the PRD, technical spec, or architecture docs.
- **Instruction to Neon - High:** Answer the questions concisely based strictly on the project specifications.
- **Next:** Pass Neon - High's answers back to the same assigned executor (**Hydrogen - High** or **Hydrogen - Medium**, in a fresh context) alongside the original sub-task to resume and finish Step 1.

### Step 3: Code Review (`Neon - High`)
- **Trigger:** The executor returns `STATUS: COMPLETED`.
- **Action:** Delegate the review to **Neon - High** (fresh context).
- **Input Payload:** The sub-task acceptance criteria and the current `git diff` (or list of modified files).
- **Instruction to Neon - High:** Review the changes for bugs, edge cases, and adherence to requirements. Return either `STATUS: APPROVED` or `STATUS: CHANGES_REQUESTED` with an itemized list of issues/bugs.

### Step 4: Bug Fix Loop (`Hydrogen - High` / `Hydrogen - Medium` <-> `Neon - High`)
- **Trigger:** Neon - High returns `STATUS: CHANGES_REQUESTED`.
- **Action:** Delegate the bug list back to the assigned executor (**Hydrogen - High** or **Hydrogen - Medium**, fresh context) to apply fixes, then re-run **Step 3 (`Neon - High`)**.
- **Escalation Rule:** If **Hydrogen - Medium** fails review twice on the same sub-task, automatically escalate the 3rd attempt to **Hydrogen - High**.
- **Guardrail:** Enforce a strict limit of **3 fix iterations** per sub-task. If the sub-task still fails review after 3 attempts, halt execution immediately and report the unresolved issues to the user for manual intervention.

### Step 5: Finalize & Advance
- **Trigger:** Neon - High returns `STATUS: APPROVED`.
- **Action:**
  1. Update the task file by marking the completed sub-task from `[ ]` to `[x]`.
  2. Output a concise 1–2 line progress update in the main thread (e.g., `✓ Completed sub-task 11-07.1 [Hydrogen - Medium | Reviewed by Neon - High]`).
  3. Proceed immediately to the next pending sub-task until the entire item is finished.