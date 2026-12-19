# Task Document Review Prompt Index

The [auto-task-doc-reviewer skill](../skills/auto-task-doc-reviewer/SKILL.md) selects the prompt for each MCP and Swarm call. Open the file for the current phase.

| Current work | Backend | Prompt |
| :--- | :--- | :--- |
| Review one task or resume after clarification | MCP (`Neon`) | [Template A — Single-task review](mcp-task-doc-review-single.md) |
| Review an explicitly requested batch or resume it after clarification | MCP (`Neon`) | [Template B — Batch review](mcp-task-doc-review-batch.md) |
| Repair open Medium, High, or Critical audit findings | MCP (`Neon`) | [Template C — Targeted repair](mcp-task-doc-review-repair.md) |
| Spot-check cited binary details during a single or batch review | MCP (`Neon`) | [Optional binary evidence fragment](mcp-task-doc-review-binary-evidence.md) |
| Initial diff & entry-level readiness audit (`i = 0`) | Swarm (`gemini-pro-orchestrator-neon`) | [Template D — Initial audit](swarm-doc-audit-initial.md) |
| Follow-up repair audit (`i > 0`) | Swarm (`gemini-pro-orchestrator-neon`) | [Template E — Follow-up audit](swarm-doc-audit-followup.md) |
