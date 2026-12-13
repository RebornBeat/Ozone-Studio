# Scripts behind the counts — full review of 2026-12-05 → 12-06

The numbers in `../STATIC_VS_CALL_SITES_2026-12-05.md` and `../TEST_ROWS_PER_EDIT.md`
were counted, not estimated. These are the scripts that counted them, kept here so
every count can be run again (until 2026-12-06 they lived only in a session's `/tmp`).

Run from the repository root, isolated from the working directory:

    python3 -I docs/evidence/full-review/scripts/<name>.py [arguments]

`python3 -I` matters: the scripts read repository files, and `-I` stops Python from
importing a module planted next to the script or in the current directory.

Several of them take the repository root as their first argument and a pipeline or
a file list after it; the argument line is at the top of each script (its docstring,
or its first `sys.argv` line). No script holds an absolute path.

A script in this directory was written for one session's question. It reads the tree
as it is the day it runs, so a count it prints later will differ from the one in the
document when the code has moved on — that is the point of keeping it.

## Read-only scans (print; change nothing)

| script | what it measures |
|---|---|
| `scan_actions_vs_callers.py` | every modality pipeline ACTION against its callers: host seams, tools, the file_link crate, blueprints, UI |
| `scan_fns_vs_callers.py` | functions defined in non-test code against the places that reference the name |
| `scan_routes.py` | host routes registered in `src/` against the clients that name the path |
| `scan_live_fake_success.py` | every arm of every modality pipeline's production dispatcher, measured on its own text: a real success path or an unconditional one |
| `scan_invented.py` | invented-input and canned-label candidates in the non-test code of every modality pipeline |
| `hook_arms.py` | the recurring hook arms across pipelines (`OnGraphCreated`, `OnCrossModalityLink`, `AGIActivity`) |
| `salvage_today.py` | each row of `docs/SALVAGE_LEDGER_2026-11-26.md`: does the same action have a real success path today |
| `scan_reply_budget.py` | model calls and the reply budget each sends |
| `relation_reply_sites.py` (find mode) | the relation-window calls and the budget each sends |
| `scan_unsized_sites.py` | model calls that send a list of items with no window sizing |
| `scan_text_budgets.py` | the text pipeline's literal reply budgets and chunk reserves |
| `count_register.py` | the register's rows by label and by build step, from the document's tables |
| `register_close.py <batch> <label> <line>:<who>[:<note>]… [apply]` | relabels the register rows one batch closes (refusing a row that is already closed) and recounts; dry run unless `apply` is the last argument |
| `register_close_2a.py` (no argument) | the first, single-batch form of the same relabel (BUILD 2a); kept as the record of that recount |
| `register_close_2a.py` (no argument) | dry run: the register rows BUILD 2a closes, and the recount |

## Readers (print a piece of code to judge it by reading)

| script | what it prints |
|---|---|
| `arm_body.py` | the body of a named action arm: `arm_body.py ROOT crate:Variant[:max_lines]` |
| `arms_head.py` | the first code lines of each named arm |
| `arms_markers.py` | each ledger action arm's outcome markers in body order (first real success vs unconditional refusal) |
| `batch_sites_view.py` | the `window_batch` sites of a pipeline |

## Edits that were applied by script (they write; each was dry-run first)

| script | what it changed |
|---|---|
| `relation_reply_sites.py apply` | BUILD W1: the 21 relation-window calls + the text hook send `semantic_relations::reply_budget_tokens()` |
| `migrate_batch_sites.py` (dry run / `apply`) | BUILD W2: the 17 uniform `window_batch` sites pack with `first_batch_len_with_reply` |
| `fix_indent.py` | BUILD W2: re-indented the statements the migration wrapped (the first version over-reached; corrected, files restored, re-applied) |
| `migrate_text_budgets.py` | BUILD W4: the text pipeline's literal reply budgets and chunk reserves |
| `register_close_2a.py apply` | BUILD 2a: relabelled the 12 closed register rows and recounted |
| `register_close.py … apply` | BUILD 2b and each later batch: relabelled the rows that batch closed and recounted |

The migration scripts are kept as the record of exactly what was changed and how.
They are not general tools: run one again only to read what it would do.

## Tools

| script | what it does |
|---|---|
| `splice_fn.py` | replaces one whole function by line range, guarded on the first and last line (refuses when the range has moved) |
| `bw_port.py` | a line-for-line Python port of the electromagnetic pipeline's `beamwidth_of` (3 dB beamwidth of a plane of samples), with nine cases — an oracle for the Rust function's test |

## Rule these scripts exist under

No fabricated metrics: a count in a document is a real captured value or it is
explicitly absent, and it is counted by a script kept here.

## Added at the end of the 2026-12-06 session

| script | what it does |
|---|---|
| `note_add.py <kind> <title> <body-file> [file …]` | sends one note to the shared-context server over stdio (initialize, initialized, `note_add`) — for a session where the MCP tools are not exposed; run from the repository root |
| `thermal_fuse_apply.py` | the guarded, bottom-up edit that applied the thermal fusion (BUILD 2c part 1); kept as the record of that edit, not to be run again |

## Added 2026-12-12

| script | what it does |
|---|---|
| `record_batch.py --recount <text> --real-list <text> --hash <hash> --row-file <file> --tests-file <file> --checklist-file <file> [--new-hash <text>] [apply]` | records one reviewed batch by script: rebuilds the register's totals paragraph from its table (a compound label counts by its first word, as every count there has), fills the ledger's one open placeholder with the hash, inserts the batch's ledger row after it, and appends the TEST_ROWS section and the CHECKLIST entry — additively, nothing rewritten; dry run unless `apply`. First used for the eeg and network review (`6918732`) |

## "Nothing dropped" (print; changes nothing)

| script | what it measures |
|---|---|
| `closed_rows_still_defined.py` | for every CLOSED register row, whether the row's action name still occurs in its pipeline's non-test code — a missing name is a dropped action. It answers "was anything removed when its row closed", not "is the arm real" |

The four replica scripts behind the hyperspectral tests' expected numbers, kept with their
outputs, are in `hyperspectral_replica/` (its README says what a replica is not).
