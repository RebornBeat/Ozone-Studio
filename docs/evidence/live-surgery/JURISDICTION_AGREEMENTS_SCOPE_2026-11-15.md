# Jurisdiction agreements: provenance, scope and the hold bug — 2026-11-15

## Where the three agreements came from
`transfer-awareness`, `erasure-and-logs`, `peer-exposure` were written 2026-11-11 (commit 337f43d, "jurisdiction deepening") into `assets/jurisdiction/policy.default.json` as INSTANCE-wide requirements, with no `applies` scope, sourced from GDPR Art. 44, 17 and EDPB guidance. Nothing in them is Dominican.

## The bug
`check_outbound_inner` step 1 (policy.rs) held every call to a non-allowed region while any instance requirement was unaccepted, before looking at the requirement's `applies`. A requirement about logs or peers (`outbound: false`) therefore stopped all model calls and every background loop. Observed: 4,993 `held_agreements` decisions; keyword_validate 263, meta_loop_methodology_modify 48, meta_loop_refinement_vote 38, amt_reexpansion 12, i_loop_reflection 7 (since 20:00 UTC); a walk's non-agent calls waiting.

## What changed (compiled, lib tests 342/342, UI typecheck clean; HOST NOT RESTARTED, so not live)
- `requirements::instance_holds_for_call` applies each requirement's own scope (outbound, destination, region, personal-data shapes); `call_in_scope` is shared with the jurisdiction-declared step.
- The three agreements moved to `national/eu.json` (jurisdiction `eu`): `transfer-awareness` = outbound + personal data only; `erasure-and-logs` = walk entry only; `peer-exposure` = `p2p` action only, enforced when content is served to a peer (`check_p2p_body`). Removed from the instance defaults. Version 2, review date 2026-11-15.
- `nexus_jurisdictions` (policy field, default empty): jurisdictions that apply because of who the instance serves or exchanges with, e.g. `["eu"]` for an EU peer. Peers carry no region today, so the nexus is declared by the operator; automatic detection from a peer is NOT built.
- `reviewed` date on requirements, returned by `/jurisdiction/policy` and shown in the panel with the scope and the jurisdiction it belongs to.
- Tests: instance requirement scope; EU agreements absent for a DO instance without nexus and present with it.
- Data: `zsei_data/jurisdiction/national/eu.json` updated to match the shipped copy (before-copies in ~/ozone-backups/pre-surgery-2026-11-15/jurisdiction-scope-2026-11-15/).

## Source currency (search summaries 2026-11-15; official PDFs not fetched)
- EDPB Guidelines 05/2021: final version adopted 14 Feb 2023 (citation stays correct).
- EDPB Guidelines 02/2025 (blockchain): the earlier reference was the April 2025 consultation draft; final v2.0 adopted 7 July 2026. Text not read.

## Dominican Republic: NOT written
Ley 172-13: a search summary says Art. 80 conditions international transfers (consent, contract necessity, treaties) and that the law has gaps (biometric/genetic data, pseudonymised data); a reform status is unconfirmed. The official text could not be fetched (web fetch refused the domain; the Ozone browser tool is being used through a walk to read it). No DO requirement is authored until the verbatim article is captured.

## Open
- Host restart (or the operator accepting the agreements) is what lets the held walk and loops proceed; the operator decides.
- Observed while answering the browser walk: the paragraph-boundary prompt said "most recent paragraph ended at offset: 1" after the agent answered end 527 (looks like the order, not the end offset, is carried): to check in the text pipeline.
