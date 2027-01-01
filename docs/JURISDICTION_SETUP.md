# Jurisdiction-Aware Guardrails — Setup

## How it works (finalized 2026-12-31) — READ THIS FIRST; where any other document differs, this section is right

**One space.** `/Jurisdiction` is a graph space of its own, like a workspace. It holds the LAWS (one `JurisdictionRuleSet` container per scope: `global` = U.N. level, a country, a region, `eu`), the DECISIONS made under them (one `JurisdictionDecision` container each), and edges to the official TEXTS the laws were checked against. Projects, workspaces and targets are not copied into it: they carry `jurisdiction:<code>` tags that widen which laws apply to their work, and what was judged points into the space with `JurisdictionScope` edges.

**Four roles. They are not the same thing.**

| Role | Does | Never does |
|---|---|---|
| **The judge** (call site #35, `jurisdiction_review`; pipeline 39) | Decides Allow / Warn / Block for one action, with its whole context and the applicable laws. A restriction needs every one of the N votes AND a cited law; the first Allow ends that part. What it cannot judge WAITS: never blocked, never let through | Runs because a word matched. Words only choose which laws are listed first |
| **The meta** (`meta_loop.rs`) | Keeps the space current: finds which laws are due, turns ONE at a time into a normal task, has the captured text judged (call site #96, `law_source_check`), records the result, links the text to its law, opens a proposal when a law no longer matches. Woken by RIPPLES (a finished task, a finding, a law change), not by a timer | Changes a law. A changed law is a proposal; the operator applies it |
| **The consciousness review** (`consciousness/review.rs`) | REVIEWS the decisions as they reach the graph, and writes an insight citing each one that restricted or that the operator took | Decides, blocks, or edits a law |
| **The I-Loop** (`i_loop.rs`, with the reflection pipeline's question bank) | Asks ITSELF: a bank of self-questions over the consciousness, tied to its identity | Judges anything, or reviews the law. It is given no legal decisions or holds |

**A decision, from start to record.**
1. A walk gets its task at intake; the prompt is reviewed (Stage 0). After the plan is drafted and simulated the full plan is judged by the law (Stage 8b) and by the consciousness gate (Stage 8), at the same time, from one shared context, neither seeing the other's answer. Steps added while the walk runs go through the same loop before they can run. A no goes back to the planner with its reasons and the cited laws; the walk ends only on a no that re-planning did not resolve.
2. A call outside a walk is judged on what it sends. A call inside a walk is ensured by the plan's review when it sends exactly what that review saw, otherwise judged.
3. Every judged decision is written once to `jurisdiction_judgments.jsonl` and becomes a `JurisdictionDecision` node: verdict, full reasoning, the laws cited (edges to their rule sets), review id, task, who decided (the judge or the operator). **It is kept indefinitely.** Never the judged content itself: only its hash.
4. The "one day" rule is only about RE-ASKING: identical content already judged is not judged again the same day, and is judged again as soon as the rules change. It has nothing to do with how long the record is kept.

**How the laws stay up to date.**
0. This upkeep is the meta's, on its own gate (`law_gate`: the same ripples, at most one step per 10 minutes, at least one per 6 hours), so a long methodology pass never holds a law back.
1. Each step rebuilds the queue (each methodology pass also writes it to `legal_review_queue.json`): each source with its reasons (never checked, older than `OZONE_LEGAL_REVIEW_DAYS` = 90, one of the law's own dates passed).
2. From the queue, the sources that apply to THIS instance (global, its region and what that extends, the policy's nexus) are checked first come, one open task at a time, fewest attempts first. The task is a normal prompt walk, gated like any other, visible in the task window.
3. When the walk ends (a Task ripple wakes the meta) the capture is read. It counts only if that walk made a successful tool call: an answer from the model's memory is recorded as an attempt, not a check.
4. The judge answers two yes/no questions: is this the text of the cited source; does it still support the rule as we hold it. Yes to both = `unchanged`, recorded with the text's graph, which is then linked to the rule set. No to the first = an attempt; it is tried again another day. No to the second = `proposal_opened`: a proposal file, a held item and a to-do for the operator, a `LegalChange` ripple.
5. When a rule file changes, the gate reloads it at once and `LegalChange` ripples; saved verdicts stop matching because they are tied to the exact set of rules.

Switches: `OZONE_LEGAL_REVIEW=off` stops 1 to 4. The checks run through the task executor, so `OZONE_AUTO_EXECUTE_TASKS=off` leaves them queued.

**What the judge reads of a law.** Its citation, the excerpt on file and, once the meta has checked it, the OFFICIAL TEXT captured from the source, whole. When the laws are larger than the reading model's window they are judged in parts, every part of the context against every part of the laws; nothing is cut. A newly checked text makes identical content be judged again.

**Where a law may be read.** `sources/<scope>.json` lists a scope's official sites with their backups; every other host the scope's own rules cite as official is added by the reader, so every scope with rules has sources. The check first tries the cited page, then the others in order; after a failure it starts from the others. The browser tool may READ these sites (never click or type) without being opened to anything else.

**Whose law applies.** The instance's region (set in the configuration, else detected), what it `extends`, the policy's nexus, the `jurisdiction:` tags of the project, workspace and target, and the jurisdictions the PERSON asking has stated for themselves (Jurisdiction panel, "Law that applies to you"; `GET/POST /jurisdiction/me`; kept on a `User` node found by their device key). All of these only ADD laws. The global (U.N.) layer always applies.

**A user in the Dominican Republic.** Timezone `America/Santo_Domingo` is one signal; a second must agree: a Dominican locale, or the internet lookup. Once settled, the region is remembered and stands while the timezone still says it, so a later boot offline or behind a VPN stays Dominican. The FIRST boot offline with a U.S. locale cannot be settled: only global law applies and the panel says so (set `[jurisdiction] instance_region = "DO"`). Then 57 laws apply: 41 global and 16 Dominican (Leyes 172-13, 136-03, 358-05, 53-07, 153-98, 155-17, 65-00 and 74-25), found in Spanish as well as in English. Primary source: the Consultoría Jurídica del Poder Ejecutivo (legislation search and Gaceta Oficial). The Penal Code, Ley 74-25, is reported in force since 2026-08-03; one published analysis disputes the date, so it is among the first to be checked.

**Not built (stated so nobody assumes it):** the full-text index of the laws and span-out over it; requirements over methodologies and marketplace listings. The outbound pattern checks (thousands of rows a day) stay in `jurisdiction_decisions.jsonl` and are not made into nodes. Nothing here is legal advice.

---

> **UPDATE 2026-10-28:** national content NOW ships (131 national/local files, 648 rules, UN layer expanded) — the sentences below saying "zero content for any national or local jurisdiction" are history. See "Coverage snapshot" and "How to expand or refresh jurisdiction content" at the end of this file.
>
> **STATUS CORRECTION 2026-10-23 (read before acting on this document):**
> parts of this guide are stale relative to the tree. Verified current facts:
> the I-Loop EXISTS and runs (`src/orchestrator/i_loop.rs`, boot-spawned,
> live on the local + EU hosts); the ripple actors EXIST
> (`src/orchestrator/actors.rs` — SecurityFinding / CoordinationFinding /
> TaskFailed / CodeStaleness, boot-registered) and a sensor tick now feeds
> them; the findings dedupe key is FIXED (finding-routes dedupe on
> container+route+detail-digest — global findings no longer drop each other);
> the P2P trust gate is BUILT and BIDIRECTIONAL in the tree (paired_peers.json,
> default-deny both directions) with a peer-sync review pass surfacing
> received signals as finding containers; the queue processor exists behind
> OZONE_AUTO_EXECUTE_TASKS=1 (approval-gated). Authoritative status:
> `CHECKLIST.md` (2026-10-23 entries) + `docs/STATE_CAPTURE.md`. This
> document's prose below is retained as design history, not current state.

The jurisdiction gate (`src/orchestrator/jurisdiction.rs`) is a real, always-on
enforcement mechanism that runs on every orchestration request, independent
of `consciousness_enabled`. It ships with the Global (U.N.-scope) starting
content described below and 131 national/local files (see "Coverage snapshot").
All of it must be reviewed by qualified legal counsel before being relied on
for real compliance.

**This mechanism does not, by itself, make any instance "compliant" with
anything.** It is a place to load real, cited rules and have them
consistently checked — no more, no less.

## What ships by default

`assets/jurisdiction/global.json` — a small, conservative starting set of
rules drafted from two stable, extremely well-known international
instruments (the Universal Declaration of Human Rights and the UN Convention
on the Rights of the Child), each with a specific article citation in its
`source` field. Every rule's `action` is a generic engineering policy (warn /
require human confirmation / block), never a specific legal conclusion. Read
the file's own `disclaimer` field before relying on any of it.

This file is copied into every fresh instance's data directory at boot
(`BootstrapManager::copy_jurisdiction_content`, same mechanism as
methodologies/blueprints), and the host registers the **container** for every
rule file at boot by itself (`src/lib.rs`). The manual call below is only for a
file added while the host runs:

```bash
curl -sS -X POST http://127.0.0.1:50051/zsei/query \
  -H 'Content-Type: application/json' \
  -d '{
    "query": {
      "CreateContainer": {
        "parent_id": 7,
        "container": {
          "global_state": {"container_id": 0, "child_count": 0, "version": 1, "parent_id": 0, "child_ids": []},
          "local_state": {
            "metadata": {
              "container_type": "JurisdictionRuleSet",
              "modality": "Unknown",
              "created_at": 0, "updated_at": 0,
              "provenance": "bootstrap", "permissions": 0, "owner_id": 0,
              "name": "Global Jurisdiction Rules (UDHR + CRC starting set)",
              "materialized_path": null
            },
            "context": {
              "categories": [], "methodologies": [],
              "keywords": ["global"],
              "topics": ["jurisdiction", "human-rights", "child-rights"],
              "relationships": [], "learned_associations": [], "embedding": null
            },
            "storage": {
              "db_shard_id": null, "vector_index_ref": null,
              "object_store_path": "jurisdiction/global.json",
              "compression_type": "None"
            },
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0], "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
          }
        }
      }
    },
    "session_token": ""
  }'
```

`content_hash` must be exactly 32 bytes; `metadata.modality` is required
(use `"Unknown"` — jurisdiction rulesets aren't a content modality). The
timestamps above are placeholders; use real Unix timestamps in practice.

## Loading real national/local content later

1. Write a content file matching `JurisdictionContentFile`'s shape
   (`{"disclaimer": "...", "rules": [...]}`, matching
   `src/orchestrator/jurisdiction.rs`'s `JurisdictionRule` fields exactly) —
   sourced from an actual, current, authoritative legal reference for that
   jurisdiction, reviewed by qualified legal counsel. The `disclaimer` field
   is required; a file without one fails to load (by design).
2. Place it under `<data_dir>/jurisdiction/<name>.json`.
3. Create a `JurisdictionRuleSet` container the same way as above, with
   `keywords` including the region label you'll set as
   `instance_region` in `config.toml`'s `[jurisdiction]` section (e.g.
   `["us-ca"]` for California — lowercase, matching how
   `load_jurisdiction_rules` normalizes lookups), and
   `object_store_path` pointing at your new file.
4. Set `[jurisdiction] instance_region = "US-CA"` (or whatever) in
   `config.toml` and restart. Global-scope rules apply regardless of this
   setting; national/local rules only ever apply when a region is set here
   — either explicitly, or auto-detected from real hardware/OS signals
   (system timezone + locale; see `src/hardware_region.rs`) when left
   unset, since this is deliberately not a skippable manual setting. An
   explicit config value always wins over hardware detection. Hardware
   detection only fills this in when its two signals agree; when they
   disagree it stays unset (logged, both raw values shown) rather than
   guessing, since a wrong value here can BLOCK real requests — this is
   not IP geolocation and makes no network calls.

## Elevating a rule from Log-only (the concrete how-to, 2026-10-23)

Rules ship with national content at action `"Log"` deliberately — elevation
is an operator policy act, never automatic. To elevate:

1. Edit the rule's `action` in its JSON file (`assets/jurisdiction/<file>`)
   to one of `Block` / `Warn` / `RequireConfirmation` (the three real
   enforcement actions; `Log` — as of 2026-11-10 — also surfaces as a CITED WARNING (never blocking); every matched rule acts, identical warnings collapse to one).
2. Re-seed the graph copy the same way the file was originally loaded
   (registration-time derivation re-runs at boot; an already-seeded
   JurisdictionRuleSet container needs its UpdateContainer to carry the new
   action — rules load from the GRAPH at stage 0, rules_source tells you
   which layer served).
3. Verify: the stage-0 log line reports `rules_loaded` + `rules_source`;
   the compiled global fallback fires (loudly) only when zero Global rules
   exist. Only 7 rules act today (2 global Block, 3 global
   RequireConfirmation, 2 Warn) — every elevation moves the real
   enforcement boundary, so review the matcher behavior for the rule's
   trigger words first (`contains_word` is word-boundary safe including
   `_`, but English-only).

## Coverage snapshot (2026-10-28 expansion)

Shipped content under `assets/jurisdiction/`: `global.json` (the UN-scope layer: 7 baseline rules + 34 UN-system instruments, all new ones `Log`) and **131 national/local files** (was 40) holding **648 rules in total** (was 161): all 27 EU member states (+ `eu.json` for EU-wide law), the UN-member countries of every region that had retrievable law, and 8 sub-national files (`us-ca us-co us-il us-ny us-tx us-va us-wa`, `ca-qc`; scope `{"Local":"US-CA"}`). 308 rules carry local-language `aliases`. Every shipped rule is `Log`, EXCEPT the operator's own elevations (DO `personal data`, EU `personal data` + `data breach` = RequireConfirmation) and the 7 baseline global rules. `SOURCE_REGISTRY.md/.json` lists every rule with its source, official flag, snippet flag and alias count (regenerate with `python3 tools/generate_jurisdiction_registry.py`).

Honest limits (read before relying on any of it):
- Content was gathered by live web search, not from training memory. Where the search tool returned only summaries, the rule's `retrieved_snippet` says "search summary (not fetched)". Many official gazette sites refused fetches (403 / JS-only), so a large share of rules cite a real URL whose page was NOT read in full. ~220 rules have `official_source` not true (law-firm trackers, news, unofficial translations). Re-verify before treating any rule as a primary citation.
- Coverage is uneven: ~60 scopes have only 1-2 rules (mostly `personal data` + `cybercrime`). Absence of a topic means "not verifiable this pass", not "no such law". Bills/drafts were deliberately not recorded as rules.
- Some laws were reported amended/replaced after the retrieved page (e.g. MX personal-data law replaced in 2025 — the pre-2025 `personal data`/`minor`/`child` citations in `mx.json` are stale; BD cyber law reportedly repealed by ordinance in 2025; Colorado AI Act effective date conflicts between sources). Each such rule says so in its snippet.
- Matching is still whole-word on a lowercased request. English `condition` + per-rule `aliases`; aliases in unsegmented scripts (Chinese/Japanese/Thai/Lao/Khmer/Myanmar/Tibetan) match as substrings. Aliases were only added where the term appeared in the retrieved law title/text.
- Nothing here is legal compliance. It is a place to hold cited rules and check them consistently.

## How to expand or refresh jurisdiction content (the research how-to)

1. Pick the scope. File = `assets/jurisdiction/national/<iso2 lowercase>.json` (stem = scope keyword; scope value uppercase `{"National":"XX"}`); sub-national = `us-ca.json` with `{"Local":"US-CA"}`; UN-level = append to `global.json` with scope `"Global"`. EU member states automatically get a relationship edge to `eu` (list: `JURISDICTION_EU_MEMBER_CODES` in `src/lib.rs`) — put EU-wide law in `eu.json`, member-state implementing law in the member file.
2. Research (never from memory). For each topic in the checklist (personal data, data breach, child/minor online protection, consumer, cybercrime, hate speech/defamation, terrorism, copyright, AML/sanctions/crypto, health data, elections, AI law, gambling, interception, platform liability) run a web search against official domains (gazette, parliament, ministry, regulator, EUR-Lex, UN treaty bodies), then FETCH the page and confirm the statute title, number and year and a sentence you can quote. If the page cannot be fetched say so in the snippet. A smaller true file beats a larger guessed one.
3. Write the rule: `{"scope":..., "condition":"<1-3 lowercase English words a prompt would contain>", "aliases":["<local-language terms taken from the retrieved law>"], "action":"Log", "source":"<law name, number, year> — <URL>", "retrieved_snippet":"<what the page actually said>", "official_source": true|false}`. `official_source` true only for an official government / parliament / gazette / treaty-body domain. Keep a non-empty `disclaimer` with the retrieval date. Unique `condition` per file. Do not record bills or unconfirmed amendments as rules.
4. Validate: every file parses; conditions lowercase and unique; `action` is `Log` for anything you add — it surfaces as a cited warning, never a block (elevation to RequireConfirmation / Block is the operator's act, below); regenerate the registry.
5. Deploy: (a) host with the 2026-10-27 build: new files are copied and registered at boot; changed files are upgraded automatically when the data-dir copy is unmodified since the last sync, otherwise set `OZONE_JURISDICTION_FORCE_SYNC=1` once (old copy kept as `<name>.bak`); (b) any build: `python3 tools/sync_jurisdiction_content.py` shows NEW / DIFFERS vs a data dir and `--apply [--overwrite]` copies (old copies saved as `.bak`). New scopes become rule sets only after a host restart; changed content in an existing rule set is picked up on the next request (rules re-read at stage 0). Check the stage-0 log line for `rules_loaded` / `rules_source`.
6. Elevate deliberately, per rule, in the section above ("Elevating a rule from Log-only"). `assets/jurisdiction/ELEVATION_CANDIDATES.md` lists suggestions (UN layer, and DO/EU mapped onto real rule conditions) — suggestions only, nothing is applied by shipping content. A `RequireConfirmation` match costs a model review and an unjudged review halts the walk as ReviewPending; prefer specific conditions over everyday words.


## Update 2026-11-12 — policy, outbound gate and call sites
This file describes the RULE content and how a region is set. The per-instance POLICY (providers, agreements, personal-data detection, approvals, erasure, P2P kinds, `tool_egress`) and the outbound gate are documented in `docs/evidence/jurisdiction-deepening/REPORT.md`, `REPORT_PHASE2.md` and the call-site inventory `CALL_SITE_INVENTORY.md`. The older "we never ask" wording is superseded: the first boot of this build holds every call to a third-country / unverified destination until the operator accepts the policy's requirements in the UI. Sidecar tools that reach external services are declared in the policy key `tool_egress`; add a `providers` row for any destination label you verify (for example `browser-farm`, `unaudited-pipeline:<id>`).

---

## Vendor APIs and CLI agents (bridges incorporation, 2026-11-12)

Model access that used to live in the standalone provider console is now an ordinary host provider and is judged like any other destination:
- Shipped `providers` rows (all `third_country_unverified` until you verify otherwise): `api.anthropic.com`, `api.openai.com`, `generativelanguage.googleapis.com`, `api.z.ai`, `api.minimax.io`, `api.minimaxi.com`, and the CLI destinations `cli:codex`, `cli:claude` (also matches `cli:claude-code`), `cli:zcode`.
- A **CLI agent** sends the prompt to whatever vendor sits behind the operator's own CLI login; the instance cannot see that destination, so the region you declare for `cli:<name>` is the operator's statement, not a verification.
- These are paid classes: the host accepts them only while "Allow paid models" is on, and nothing adds them to a fallback chain automatically.
- An instance that already saved a policy keeps its saved `providers` list: add the new rows in Marketplace → Jurisdiction (or adopt the defaults once). Until a row exists, the destination takes `default_region_unlisted_endpoint` (never silently allowed).

## Agents on their own terms (2026-11-12)
Participating coding agents (`agent:claude-code`, `agent:zcode`, `agent:*`) have their own terms with their own vendors, so for AGENT providers
only the Global (U.N.-level) rules apply: those rows ship with region `agent_own_terms`. The personal-data shape check still runs and is
recorded in `jurisdiction_decisions.jsonl`; instance-region agreements and third-country holds do not apply. Policy key
`agent_own_terms_on_personal_data` (`allow_logged` default | `await_operator` | `block`) tightens all such agents; a `providers` row with
another region tightens one. Host-managed CLI agents (`cli:*`) and any unlisted `agent:<name>` are NOT own-terms.



## Per-jurisdiction requirements (2026-11-13)
Each jurisdiction may REQUIRE something. A content file (`global.json`, `national/<code>.json`, `local/<code>.json`) can declare `requirements[]` and `extends` (e.g. a member state extends `eu`):
```json
{ "requirements": [ { "key": "eu-dpia-before-personal-data-outbound", "title": "...", "text": "...", "source": "...", "version": 1,
    "enforcement": "action",            // agreement | action | block | warn
    "applies": { "outbound": true, "personal_data": true, "regions": [], "actions": ["outbound"] } } ],
  "extends": ["eu"] }
```
Effective set for a call or a walk = the instance policy's requirements ∪ those of every applicable jurisdiction (global always, including for agents on their own terms; the instance region and its national prefix; whatever they `extends`; and, at walk entry, the scopes of the rules the gate itself loaded), de-duplicated by `key`, strictest enforcement winning (block > agreement > action > warn).
- `applies.destinations` (2026-11-13): narrows a requirement to specific tools/MCPs/agents/providers, matched like `providers` rows (host or subdomain; exact `agent:<n>`, `cli:<n>`, `mcp:<tool>`); empty = any destination. Where the earlier design (docs/METHODOLOGY_BLUEPRINT_TOOLS_REVIEW_2026-11-04.md §manifest) put `jurisdiction_tags[]`/`requires{}` on tool and offer manifests, this is the enforced form: the jurisdiction declares which tools/MCPs it covers.
- `agreement`: unaccepted = the outbound call (or, with `applies.actions` containing `walk`, the walk) is HELD; accepted per (key, version, text) in the Jurisdiction panel.
- `action`: same hold, but you "Mark done" (a DPIA considered, records kept).
- `block`: denied; acceptance cannot lift it (with `walk` in `actions` the walk itself stops).
- `warn`: logged once per (jurisdiction, key, version) and shown as a warning; never holds.
A content file whose requirements cannot be read FAILS CLOSED (synthetic `<label>:requirements_unreadable` agreement). Decision-log rows name `<jurisdiction>:<key>`. Shipped examples (EU DPIA = action, EU records = warn, GLOBAL privacy notice = warn) are engineering acknowledgements drafted from docs/evidence/jurisdiction-deepening/SOURCES.md — NOT legal advice; counsel must review before reliance. The UI groups requirements by jurisdiction; the setup wizard shows those applicable to the chosen region.
