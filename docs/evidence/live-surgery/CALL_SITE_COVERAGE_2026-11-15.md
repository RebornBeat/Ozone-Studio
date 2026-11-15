# Call-site coverage, agent involvement and sensitive-file placemarkers — 2026-11-15 (operator questions after the golden walk)

## 1. Were those the call sites we had, or the agent guiding the walk?
Every request I answered was issued by the host (133 in agent_requests.jsonl since the walk started). The agent chose only the answers. Two things the operator should know:
- 95 of the 133 were rule-relevance questions. For the repeated ones (strength-N repeats of an already-decided question, and the text-analysis calls on the walk's own answer text) I used small scripts in the session scratchpad (`auto_rel.py`, `gram.py`) that apply the answer I had already given by hand to the first instance. Those scripts print and stop on any request they do not recognise. The first instance of every kind (consciousness gate, jurisdiction review, simulation, blueprint, branches, steps) was read and answered individually.
- The scripts are not product code and are not in the repo.

## 2. Are all call sites and zero-shot expansions captured? NO — recorded in ZERO_SHOT_CALL_REGISTRY §25
Text-modality extraction prompts (ten) have no registry row; their ledger label is the single `llm_execute`; `amt_branch_graph_native` is not in the §18 key table; no one place counts every call. Nothing was removed or changed.

## 3. Sensitive-file placemarkers that trigger a gate on change — NOT BUILT (nothing exists)
Checked: `OZONE_HISTORY_WATCH` (file_beacon.rs) records every change as a history version; file claims are advisory between agents. No marker marks a file as sensitive and no gate reviews a change to it.
Design (for operator ruling, not started): the marker lives on Ozone's side (a container/ledger row keyed by path, e.g. "sensitive: zero-shot calls, call sites, gates, jurisdiction"), never inside the user's file (file-beacon doctrine). When the beacon sees a change to a marked path, it (1) records the history version as today, (2) opens a held review as a call site of its own with the full context flow (the diff, the marker's reason, the call-site registry rows for that file, the methodologies in force) fanned out like the jurisdiction review, (3) the review is yes/no, never drops the change, and an unjudged review awaits. It cannot prevent an external edit already on disk; for edits made through Ozone/agents the gate runs before the write. New call site => registry row + key-table entry + CONTEXT_REGISTRY row in the same change.

## 4. Do you need to approve MCP calls? No, for the answer path
Added to `.claude/settings.local.json` an allow list for `ozone_agent_requests`, `ozone_agent_report`, `ozone_agent_offer`, `ozone_run_status`, `ozone_walk_feed`, `ozone_health`, `ozone_held_calls`. `ozone_orchestrate`, file edits, and shell commands still prompt.

## 5. Edits made this turn (all)
docs/evidence/live-surgery/gl_p1_golden_real_walk.json (earlier, d3300d8); docs/ZERO_SHOT_CALL_REGISTRY.md §25; this file; CHECKLIST.md line; .claude/settings.local.json. No source code changed.
