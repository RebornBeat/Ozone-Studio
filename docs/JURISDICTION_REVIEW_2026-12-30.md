# Jurisdiction gate — full review and the first fixes (2026-12-30)

Status line: the fixes in section 2 are EDITED BY HAND, compiled only where section 2 says so, NOT RUN. Everything in section 1 was read in the code at commit
`10d4d72e` or computed from the content files; a claim of the pasted reviews that I could not check is listed as such.

## 0. Operator rulings of this session (verbatim sense, 2026-12-30)

* "Greenlight to Fix": findings 1, 2, 3, 4, 5, 6, 9, 11. Others are reviewed first, fixed after the review, reviewed again with the new insights.
* Finding 5: the model hop "should not be skipped"; later: "why would we skip at all? all need to be reviewed or review ensure ... mcp calls after call sites ... as AMT re-expand".
* The meta always keeps a list of official sources per scope and ALWAYS keeps backups in case a source fails (restated 2026-12-31).
* Finding 3 and 6: "ensure we have it all natively ... native on the graph, each in their own meta, each user has their own jurisdiction ... users anywhere
  should have this natively working no matter where on the graph". (Scope: per-user / per-project jurisdiction, not one instance region.)
* Jurisdiction tags are OPTIONAL hooks, never requirements. The reverse-engineering tool must not refuse without one.
* The meta loop handles law review on OFFICIAL sites without human approval. The meta (not a person) decides which official sites to track per law,
  monitors them (emergency announcements too, and when a site drops another is used), and keeps a full review for failures.
* Personal data: the operator questioned why the gate looks for it at all; where it is looked for, the applicable law and its tags decide.

## 1. Verified findings (code at 10d4d72e)

| # | Finding | Evidence | Decision |
|---|---------|----------|----------|
| 1 | An operator's Decline became Allow | resolution reply had `decision` and no `verdict`; the gate defaulted to Allow and cached it | FIXED (2.1) |
| 2 | Any reply without a verdict passed | `jurisdiction.rs` defaulted the verdict to "Allow" | FIXED (2.1) |
| 3 | Saved chunk verdicts ignored the law set | chunk key = review id (kind + request text) + chunk text | FIXED (2.2) for the key; the store is still a flat file read whole (open) |
| 4 | Block cache keyed on content, process-wide, unbounded | `verdict_cache` | FIXED (2.3) |
| 5 | `context.source = "mcp-model"` skipped the review for any session holder | `grpc/mod.rs` | FIXED (2.4) |
| 6 | Laws come from region + national prefix + graph edges; `extends` and nexus add requirements, never laws | `load_rules_from_store`, `applicable_jurisdictions`; EU edges from a hard-coded member list; NO and IS declare no `extends` | OPEN, design in section 4 |
| 7 | Instance requirements scoped to walks never hold or warn a walk | `walk_effects` filters `!r.jurisdiction.is_empty()`; called only at Stage 0 | OPEN, review in section 3 |
| 8 | Requirements de-duplicated by key alone | `effective_requirements`; `is_accepted` also matches on key alone | OPEN, review in section 3 |
| 9 | Call-level decision row stored the reviewer's warning text; awaiting logged as "allowed" | `grpc/mod.rs` | FIXED (2.5) |
| 11 | Region detection: zone1970.tab merges zones, so Europe/Oslo has no row; the IP lookup was plain HTTP | `hardware_region.rs` | FIXED (2.6); whether the detected region reaches config.toml is NOT confirmed |
| 12 | Search population queries "<region> law ...", writes `jurisdiction/<code>.json` outside national/ | `jurisdiction_search.rs` | OPEN (section 3) |
| 16 | Personal-data shapes: email, +phone, IBAN, card only | `detect_personal_data_shapes`; runs unconditionally ahead of the destination policy | OPEN, insight in section 3 |
| 17 | Agent own terms: `allow_logged` default | consistent with the operator's ruling "agents own terms, global only" | NOT a defect as stated; see section 3 |
| 18 | Checkpointing recognises `AWAITING:` but holds say `AWAITING_OPERATOR:` | `run_checkpoint.rs` DECISIONS list | OPEN (one string) |
| 19 | The review sends every loaded law, sets no token cap | evidence = candidates + span-out + ALL the rest of the corpus (operator 11-15 "always runs"); no `max_tokens` on the review call | OPEN, section 3 |
| 20 | A source with any date field skips the re-check interval | `legal_review.rs` | OPEN, section 3 |
| M17 | A local sidecar with no `tool_egress` row counts as local | `mcp.rs`; `chemistry-mcp` (PubChem) and `proteomics-mcp` (UniProt) call remote hosts and have no row | OPEN |
| M3 | The manifest door drops every field but type, name, hash, keywords | `network/mod.rs::sanitize_manifest` | OPEN |
| M14 | The meta loop only rebuilds a to-do queue | `meta_loop.rs` calls `legal_review::run_once` (deterministic, no model, no fetch) | OPEN, section 4 |

Content counts (computed): 132 content files, 658 rules (617 national, 41 global), 93 of 131 national files hold 5 rules or fewer, 0 rules carry a status or a
date, only `global.json` and `eu.json` declare requirements, 605 rules carry a retrieved snippet (53 do not), 433 are marked official. Law currency checked
for three rows against secondary sources (not primary): Chile (Ley 21.855 moved Ley 21.719 to 15 Oct 2027), Mexico (the 2010 law was abrogated on 20 Mar 2025),
India (DPDP Rules phased: 13 Nov 2026 and 13 May 2027). The other 30 rows of the pasted currency table are NOT verified.
Not reproduced: the "168 rules flag uncertainty" figure (a keyword count gives 48).

Not true as pasted: "zone1970.tab has no rows for NO, SE, ..." (they are inside merged rows; what is missing is the zone NAME, e.g. Europe/Oslo).

## 2. What was edited (all by hand, one place at a time)

2.1 `decision_review.rs`: the resolved-review reply carries `verdict` (Proceed = Allow, Decline = Block). `jurisdiction.rs`: a reply is judged only if it states
Allow, Warn or Block; anything else is unjudged and the review awaits. Tests: `a_reply_without_a_verdict_awaits_and_is_never_read_as_allow`; the resolution test asserts both verdicts.
2.2 `decision_review.rs`: the chunk key adds a 16-hex fingerprint of the exact law evidence text and the as-of day. Old rows are never found again.
2.3 `jurisdiction.rs`: a remembered Block is valid for the day it was judged, and the cache is bounded (4096, stale rows dropped first). `mcp.rs`: the call-gate label says what it is (a replay of today's Blocks). The key stays the content: the step gate is handed the compiled fallback rules, so a rules-fingerprint key would never match.
2.4 (v2, operator: "why would we skip at all? all need to be reviewed or review ensure"; every MCP call, AMT re-expansion included) NOTHING is skipped. `grpc/mod.rs`: every `/mcp/call` is reviewed in full, except the reviewer's OWN model call, which is ENSURED: it needs the internal token, a review call site AND an `origin_review_id` that `decision_review::review_in_flight` says is being judged right now; an ensured call writes the decision row `ensured_by_origin_review` and the capture line says so. A claim that fails any of the three is reviewed in full. `decision_review.rs`: an in-flight registry (`InFlightReview`, dropped on every path out of a review); both review model calls carry `call_site` and `origin_review_id`. `assets/pipelines/general/prompt/main.rs`: `PromptInput.origin_review_id` and the mcp-model context carry them (the prompt pipeline must be rebuilt to send them; until then every hop is reviewed in full, the safe direction). Why ensured and not reviewed: a review's own prompt quotes the laws and the content under review, and reviewing it would start another review, without end.
2.5 `grpc/mod.rs`: the call-level decision row stores the matched rule CONDITIONS (as the stage gates do), never the reasoning, and logs `held_review` for an awaiting review.
2.6 `hardware_region.rs`: zone.tab first, zone1970.tab as fallback; the IP lookup goes to `https://ipwho.is` (keyless, HTTPS) instead of `http://ip-api.com`. This is a NEW third party: the operator to confirm or choose another; the switch `OZONE_REGION_IP_LOOKUP` still turns it off. The two-signal agreement rule still applies.

## 3. Reviews of the findings that were not greenlit (insights)

**7 Walk requirements.** The doc comment of `requirements.rs` promises that `block` denies the walk "when `applies.actions` lists `walk`", but `walk_effects` drops every
requirement with an empty `jurisdiction` label, i.e. every INSTANCE requirement, and it runs once, at Stage 0 (`jurisdiction.rs:512`), not at the full gate (Stage 8b). Fix when
approved: take instance requirements into `walk_effects` only when `walk_scoped`, and run the same call at 8b.

**8 De-duplication.** The key is the identity for dedupe AND for acceptance (`is_accepted` matches `a.key == r.key`). Shipped keys are prefixed by convention (`eu-...`,
`global-...`) but `transfer-awareness`, `erasure-and-logs`, `peer-exposure` are not, so a second jurisdiction using one of them would be silently hidden behind the EU's.
Fix when approved: identity = (jurisdiction, key) for dedupe and for acceptance, with a fallback that accepts an old bare-key agreement when the text hash still matches (no re-acceptance storm).

**16 Personal data.** The operator's point stands: the outbound gate runs the regex shapes unconditionally and treats them as THE definition of personal data. What is personal data is
defined by the applicable law of each country (the review already carries those laws), and a requirement already has `applies.personal_data`. Direction: the deterministic shapes become
NOMINATORS (as keyword hits are, per the 11-08 doctrine); a requirement or tag that says "personal data matters here" turns the question on; the yes/no strength-N vote reads the applicable
laws' own definitions; with no applicable law/tag asking, no detection is needed. Tags are the hook: a `jurisdiction:<code>` tag or a requirement `applies` entry supplies the "ask".
The vote must have a model by default or the question must HOLD, not pass; and an "unsure" answer is not a NO.

**17 Agent own terms.** Not a leak: the ruling is "agents own terms, global only". What must hold is that the walk-level review (Stage 0 and 8b, against the laws on the graph) still judges the
content BEFORE it goes to an own-terms agent; the destination policy only records the shape. Capture the whole review (laws cited, verdict, walk) in the graph so the "story of the walk" is searchable.

**18 Checkpointing.** Two hold spellings exist: `AWAITING:<id>` (`stages.rs`) and `AWAITING_OPERATOR:` (policy). `is_pausable_failure` knows only the first, so an operator hold is turned into a resumable pause.
Fix when approved: add `policy::AWAITING_PREFIX` to the decisions list.

**19 Cost.** There is no token cap on the review call, and the evidence is "all the rest of the corpus" by the 11-15 ruling. The intended relief is retrieval, not a cap: semantic search over the graphed legal text
(`wire_legal_text_links_once` already links captured text to its scope) plus span-out, with the remainder listed as topic names only. The decision log and the review rows are flat jsonl files today, not graph entities.

**20 Re-check.** Replace "dated sources are scheduled by their dates" by a per-source `last_checked` and `last_changed` (text hash) and a check for EVERY source, official sites only. For peers and the marketplace an update costs attention:
the operator's 11-11 ruling forbids fixed size limits, so the safeguard is relevance and standing, not numbers: an update is considered only if it concerns a scope this instance runs (a yes/no vote), duplicates collapse by hash, an unknown peer's offers wait in a digest, and a peer whose offers keep being declined gets lower standing (observed use only).

**12 Search population.** Queries by country name and official domains from the accepted-source registry (below), writes to `national/` with provenance and the real text hash, and its rules join the legal review queue.

**Official-source list (verified).** `SOURCE_REGISTRY.json` is generated from the sources the rules cite (`tools/generate_jurisdiction_registry.py`); no Rust code reads it, only the expansion blueprint and method 34 name it. The browser tool
(`tools/browser-mcp/server.mjs:49`) is locked by default to the env list `OZONE_BROWSER_ALLOW_HOSTS`, one list for every walk, so a capture walk cannot reach an official site that is not on it. The accepted-source list per scope (with backups per law) is therefore the
prerequisite for meta capture: it must feed a PER-WALK allowlist, and a failed source must fall to its backup and be recorded.

**M17 Sidecars.** `chemistry-mcp` and `proteomics-mcp` go to PubChem and UniProt with no `tool_egress` row, so they pass as local. The row list is hand-kept; the sidecar should DECLARE its egress at registration and an undeclared one should be treated as unverified.
The `farm_` row note is stale after the farm split (the prefix is still right).

**M3 Manifest door.** Listings cannot carry a jurisdiction classification: add a validated `jurisdiction` block (applies in, excluded in, cites, requires) to the manifest shape; optional, like the tags.

**M14 Meta loop.** See section 4.

**Reverse-engineering tool.** `tools/re-mcp/server.mjs` requires `jurisdiction_basis` and refuses without it. Under the tag doctrine it is optional: accept the target with no tag, record the tag when given. Nothing in `src/` reads
the written `jurisdiction:<basis>` topic, so today the tag feeds nothing.

## 4. Design to build (meta-owned, native on the graph)

* VERIFIED root cause of "each user has their own jurisdiction": `stage_jurisdiction_gate` reads ONE value, `jurisdiction_config.instance_region`, for every request, so a project, a user, a paired device or a peer's walk all get the
  instance's region; only `nexus_jurisdictions` (requirements only) widens it. Resolution must run per entity on the graph: task/walk region, else project region, else user region, else instance region, PLUS the jurisdictions of every
  tagged entity the walk touches and of the peer or device the result goes to; each in its own meta, so a walk in Spain run by a user in the DO is judged against both, wherever the instance happens to sit.
* Corpus per user/project scope from the graph: global, the scope's region chain, `extends` closure, nexus scopes, plus every `jurisdiction:` tag the walk's entities carry; the file loader is the fallback, not the source.
* Rule schema v2: `status`, `effective_from`, `effective_until`, `last_verified`, `text_sha256`, `binding_on`, `instrument_type`, `amended_by`, `supersedes`; the review filters evidence by date and passes the status.
* Accepted-source registry per scope (`sources/<scope>.json`): host, tier (primary / official / court / secondary), covers, languages, verified. The meta chooses and maintains it for every country, tracks backups for each law so one site dropping is not a blind spot, records every failure for review, and treats only OFFICIAL sources as able to change a rule. Judgments are yes/no strength-N with a recorded reason, never a confidence.
* Meta discovery, capture and re-check on a schedule per scope; the captured text is graphed (text modality) with its hash; a proposed rule change carries that text.
* Kill switch, record of what changed, rollback by version; the rules the meta writes keep "unanimity to restrict".

## 4b. Further review (operator 2026-12-31: "review all in further detail"); NOTHING here is edited yet

**6, how it is built today and what the change touches.** `load_rules_from_store(store, Option<&str>)` seeds from a keyword search of `[global, region, national prefix]` over `JurisdictionRuleSet` containers, then a structural traversal (depth 4) along the
RelatedTo edges that boot created from a hard-coded member list. Its callers: Stage 0 (`jurisdiction.rs:390`), Stage 8b (`:662`), the 10-minute snapshot (`lib.rs:1474`); both stage callers hold the `OrchestrationState` (project id, request), so they CAN
resolve a scope per request. The primitives already exist: `requirements::applicable_jurisdictions(region, extra)` closes over `extends` (use it for LAWS too), and a project container already exposes `topics` (read at `jurisdiction.rs:459` for the standing context),
which is where `jurisdiction:<code>` tags live. Plan: (a) `region_scopes_for(state)` = instance region, the project's `jurisdiction:` topics, the task's, the user's, `nexus_jurisdictions`; (b) `load_rules_from_store(store, &[scope])` seeds every scope plus its `extends` closure, keeps the traversal;
(c) the boot snapshot and the search population loop over the same list; (d) the review cites which scope each law came from. Content: NO and IS need an EEA layer (a content decision for the meta, not a code one).
SEQUENCING INSIGHT: widening the corpus multiplies what the review sends (57 laws, about 28 KB for one scope), so the evidence tiering of 19 must land BEFORE or WITH 6, not after.

**19, a concrete shape that keeps the 11-15 ruling (always runs, no keyword gate, no cap).** Tier 1 = candidates + span-out, sent with their text; Tier 2 = the rest of the corpus, sent as one line each (id, scope, topic, source) with NO snippet. The reviewer may cite any id (the evidence-or-nothing rule is unchanged); if it
restricts on a Tier-2 id, a second pass sends that law's text and the restriction stands only if it is confirmed on the text. Today only keyword/topic retrieval exists over the rules (605 of 658 carry a snippet); no captured legal text exists yet to search semantically, so semantic retrieval waits on the capture walks (M14).

**7 and 8, exact edits.** 7: `requirements.rs:379` keep a requirement when `!r.jurisdiction.is_empty() || walk_scoped`, and call `walk_effects` again at Stage 8b (it is called only at 512). 8: today no two files share a key (only `global.json` and `eu.json` declare any), so nothing is hidden YET; the identity change (jurisdiction, key) also changes
`is_accepted` (agreements bind on key alone) and would re-ask every accepted agreement unless an old bare-key acceptance with the same text hash is honoured. Cheaper and sufficient first step: a content validator that rejects the same key with different text in two files, then qualified identity when the first country declares requirements.

**16 and the tags question ("what comes from the gate, is it assigning it?").** The gate assigns nothing today and reads no tag. There are two directions and both are needed. IN: a tag (`jurisdiction:<code>`, optional) on a project, task, target or listing is a HOOK; the gate collects every tag its walk touches and adds those scopes (6). OUT: the laws the review CITED
are recorded back on the walk as links to the rule-set containers (a `cited_law` relation with the verdict and the review id), so the story of the walk is a graph path searchable semantically; that is the "semantic capture" for legal, and it is what the decision log (flat jsonl) lacks. Personal-data detection then follows the law: the question is asked only when an applicable
requirement or cited law concerns personal data, the shapes are nominators, and the vote has a model or the call HOLDS (today the shipped `vote_model` is empty, so a message with no regex shape leaves as "no personal data").

**17.** Leave `allow_logged` (the ruling). What must be true instead: the Stage 0 / 8b review ran on the content before it reached the own-terms agent, and that review is a graph path (above).

**18.** `run_checkpoint.rs:183`: add `crate::orchestrator::jurisdiction::policy::AWAITING_PREFIX` to the decisions list (one entry). The stage `AWAITING:<id>` and the policy `AWAITING_OPERATOR:` are two spellings of one thing; the id parse at `grpc/mod.rs:430` knows only the first, so a policy hold has no resumable id either.

**20 and peer attention.** `legal_review.rs` schedules a dated source by its dates and never by age; replace by per-source `last_checked` and `last_changed` (text hash) and an age check for every source. For peers: an announced update enters a digest keyed by (peer, scope, hash); it is considered when a yes/no vote says it concerns a scope this instance runs; duplicates collapse; a peer whose offers keep being declined falls in
standing (observed use only, no fixed numbers, per the 11-11 ruling).

**M3.** `sanitize_manifest` keeps type, name, hash, keywords. Add `jurisdiction` = a list of scope codes validated by charset only (lower-case letters, digits, `-`, `:`; no length cap), optional, carried to the staging shelf and shown on the listing; it only ever NOMINATES (the receiver's own gate decides).

**M14.** Each pass: for every scope the instance runs, (1) the source list and its backups (below), (2) a capture walk per due law on an official host, (3) the captured text graphed (text modality) with its hash, (4) a changed hash opens a proposal with the old and new text, (5) the judge (yes/no strength-N) decides if the rule changes, (6) a source that fails is recorded and its backup tried, and the failure is reviewed. The operator's ruling: official sites only, no human gate, with a kill switch and a record of every change.
Prerequisites that do not exist today: a per-scope source list the code reads, a per-walk browser allowlist from it, and the two capabilities the expansion blueprint lacks (script execution, file write).

**M17.** `McpTool` has an endpoint but no declared egress. Add an optional `egress` list set at registration; an HTTP/SSE tool on localhost with NO declared egress and a name matching no `tool_egress` row is treated as `third_country_unverified` (held for the operator's agreement), not local. Today's two offenders: `chemistry-mcp` (pubchem.ncbi.nlm.nih.gov) and `proteomics-mcp` (rest.uniprot.org); `geospatial-mcp` and `gcal-mcp` are listed.

**Reverse-engineering tool.** `tools/re-mcp/server.mjs:107`: require `name` and `scope` only; when `jurisdiction_basis` is given keep writing `jurisdiction:<basis>`; when it is not, write no tag (the gate's own review of the probe remains: the guide says jurisdiction "runs on RE probes like every call").

**Official-source list with backups (the meta owns it).** Per scope a file of entries: host, tier, covers, languages, `backup_of` (the entry it stands in for), `last_ok`, `last_failed`, `failure_reason`. A law is tracked on its primary AND at least one backup; a failure falls to the backup and is written to a failure review queue; a host is accepted only if it is a gazette, legislature, regulator or court of that scope or an international body (UN, Council of Europe, EUR-Lex); everything else is secondary and can only nominate.

## 4c. Applied on 2026-12-31 (by hand; host check 0 errors, host tests 64 run, all passing; NOT run live)

* 18: `run_checkpoint.rs` knows `AWAITING_OPERATOR:` (a policy hold is no longer turned into a resumable pause). **UNDONE the same day: the finding's fix was wrong.** The pause is what lets a held walk run once the operator has decided; without it the request was returned as a failure and lost. See docs/META_HEARS_AND_JURISDICTION_REVIEW_2026-12-31.md section 7, which also closes the open halves of findings 4, 6 (tags), 14 and 15.
* 7: `walk_effects` keeps an instance requirement scoped to walks (test `an_instance_requirement_scoped_to_walks_holds_the_walk`). Still called at Stage 0 only; Stage 8b is not changed.
* Reverse-engineering tool: `jurisdiction_basis` is optional (`tools/re-mcp/server.mjs`); a tag is written only when given. The tool process must be restarted to pick it up.
* 6 (first half): `load_rules_from_store_scoped` loads global, the region and prefix, every extra scope, the `extends` closure of each (the requirements module's closure, now used for LAWS too), plus the policy nexus when a region layer is in force; Stage 0 and 8b load per request, adding the optional `jurisdiction:<code>` tags
  of the request's PROJECT (`jurisdiction_tags_from_topics`; off when jurisdiction is disabled). Not yet: task and user tags, the peer or device a result goes to, the search population per scope, the content layers for NO and IS, recording the cited laws back on the walk.
* M17: `chem_` and `protein_` egress rows in `policy.default.json` (the operator's saved policy gets them through the explicit "merge shipped defaults" action; it is not automatic).
* M3: a listing's optional `jurisdiction` codes pass the marketplace door (charset-validated, no cap); not yet carried into the staged offer or shown in the UI.
* 20: every source is re-checked by age, dated or not (the legal_review test changed with it).
* NOT done on purpose: 19 (evidence tiering). The standing doctrine "accuracy first, speed last" says not to cut what the review reads before measuring; correct the earlier "19 before 6" ordering: 6 does not need it first, 19 waits for a measured calibration run. 8 (identity) waits for the first country that declares requirements; 16 and 17 (personal data) and M14 (meta loop) are the next builds.

## 4d. Applied on 2026-12-31, second batch (host check 0 errors; 54 + 49 host tests run, all passing; NOT run live)

* The call-level review reads the call's own project and task (`jurisdiction_review_for_call` takes the call context): its rules include the project's `jurisdiction:` tags, its held review is linked to the task. Commit `097d807c`.
* The meta hears the jurisdiction path (commit `5d6de764`): `meta_loop::surface_held_items_once`, called from the 15 s awaiting loop, emits a real `JurisdictionHold` finding ripple once per open awaiting item (review, confirm, outbound transfer, agreement) and, for the kinds a person must clear, one `kind=todo` order item with `remind_at` (text: kind, id and date only); an item that is no longer awaiting closes its todo. Ledger `legal_attention_ledger.json`.
* The graph edges of a call (same commit): the `tool_call` event carries `PartOf` to its project (only a real container), `JurisdictionScope` edges to the rule-set containers of the scopes its review matched or confirmed, a review summary (outcome, scopes, conditions, never reasoning) and the keyword `call:unscoped` for a call with no task, project or workspace. NOT yet: a `CalledBy` edge to the task or step container (the task's container id is not on the call), the verdict of a CLEAN allow's cited laws (the review only records what it cites on a restriction), edges for pipeline-execute calls.
* Finding 16, honest label (`policy.rs`): an outbound row says `allowed_shapes_only` when only the four regex shapes ran and the backstop vote did not; `allowed_no_personal_data` only when the vote ran and found none. The decision and the hold are unchanged. The law-driven asking (a requirement or tag says personal data matters here) is NOT built.
* M14, first slice: `jurisdiction/sources.rs`, the per-scope official-source registry (`sources/<scope>.json`: host, tier primary / official / court / international / secondary, covers, languages, `backup_of`, verified). It validates and REPORTS rejected entries, picks a primary first and a backup only when the host it backs failed, never picks a secondary source to change a rule, lists the authoritative hosts of scopes (the per-walk allowlist), says which primaries still lack a backup, and records a failure (`legal_source_failures.jsonl` plus a `LegalSourceFailure` finding). No scope has a file yet: the content (every country's list, with backups) is the meta's to build, and the capture walk that uses it (browser allowlist per walk, `AppRuntime::orchestrate` as the way a loop starts a walk, the text graphed with its hash) is NOT built.

## 5. Open for the operator

* The IP-lookup vendor in 2.6.
* Whether finding 17's default stays `allow_logged` (it matches the ruling).
* C4 step 4 (table or judge) is a separate item; the recommendation stands: the judge.
