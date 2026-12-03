# Uncommitted work found in old agent worktrees (saved 2026-12-02; nothing merged, nothing deleted)

Nine worktrees under `.claude/worktrees/` (base `5dd9024`, 2026-10-04) held uncommitted edits; none had commits missing from `main`. Each patch here is that worktree's `git diff HEAD` plus its untracked files.

Check done: of the significant added lines, most are present somewhere in `main`; a minority are not found verbatim (probably earlier drafts of code that was revised before it landed — NOT proven file by file). Per file counts were: semantic_relations.rs 3–6 lines; 3D 7; BCI 2; CAD 3; biology 4; depth 4; text 0–6; orchestrator amt.rs / mod.rs 7–13; lane_split.rs 2; other modality crates 1–4; LATENCY_AUDIT.md 0.
To inspect: `git apply --stat <file>.patch`. Do not apply blindly: the base is two months older than `main`.
