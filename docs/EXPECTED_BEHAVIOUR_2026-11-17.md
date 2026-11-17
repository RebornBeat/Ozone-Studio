# Expected behaviour — everything the operator stated 2026-11-16/17, with status (capture; nothing lives only in chat)

Status legend: **BUILT+LIVE** observed on the real host · **BUILT** compiled/tested, not yet observed live · **OPEN** not built (listed in CHECKLIST.md with its next step).

## A. Retrieval: graph first, keyword on top
1. Retrieval is graph-first: methodology/context gathering reaches through relationships (references, similar-to, categories, provider edges, voice-utterance edges) and keyword search runs ON TOP of the reach, never instead of it; every candidate carries its provenance (index match / graph reach / floor). **BUILT+LIVE** for Stage 3 hybrid gather (`retrieval_ab.jsonl`), provider requirements, voice candidates. Accuracy vs keyword-only is **not yet shown** (findings: `GRAPH_VS_KEYWORD_FINDINGS_2026-11-16.md`).
2. Identity over names: requirements resolve to ids (provider containers, profile containers, methodology ids), never by comparing spellings; semantic matches are chosen from an enumerated registry by a zero-shot call and CONFIRMED by strength-N votes, then recorded once. **BUILT+LIVE** (`capability_provider_match`).
3. Hits / ML ranking on top of the hybrid: **OPEN** (needs data; hits are recorded by every judgment kind including `voice_profile_select`, `capability_provider_match`).

## B. Steps: resumable, failure-aware, continue where it left off
1. A failed step PAUSES the task with a checkpoint (completed steps' outputs are kept); resuming continues from exactly that step. **BUILT+LIVE** (existing).
2. NEW: on resume, a failure-aware RE-SIMULATION (call site #24 `resume_resimulation`) decides with what failed in hand: continue (default) / redo from an earlier step whose output was unusable / adjust remaining steps; the failure is always carried into the retried step. Continue where it left off when nothing prior is needed; redo only what is needed. **BUILT**, not yet observed live.
3. Handles a step returned (browser `session`) are carried to later steps of the same provider, cleared when closed, rebuilt on resume; a redo clears them. **BUILT+LIVE** (browser_open → snapshot → close).
4. A step that cannot do its job says so loudly and never invents (Ley 172-13 run: the snapshot returned no text; the quote step failed loudly). **BUILT+LIVE**.
5. OPEN: a LOW-feasibility or repeatedly failing plan returning all the way to the simulation stage with the failure folded into the request context is the existing E15 re-plan loop (pre-execution); the same path is not yet taken mid-execution except through #24.

## C. Chat feeds the consciousness and the meta feed
1. Every prompt in the meta chat or a project chat (and the walk's turn) is a signal to the consciousness (`chat_signal.rs`) and a meta ripple; the I-Loop reflects on it together with tasks/findings, the reflection is a CONSCIOUSNESS_RESPONSE tagged with the chat scopes, spoken by the voice loop, and readable per chat (`GET /consciousness/responses?scope=`). **BUILT**, not yet observed live.
2. The consciousness "replies or fires automatically": its response arrives through the loops (event-driven wake on the ripple, minimum gap between paid passes), not by being asked. A direct conversational reply thread in the meta chat (the operator answering a consciousness response, the answer becoming an experience) is **OPEN**.
3. UI: the Meta portion / project chat showing consciousness responses with a play affordance (`useVoiceIO`): **OPEN**.

## D. The consciousness's voice
> CORRECTION 2026-11-17: Piper is only the guide's interim chain entry; the Voice Box proper (VOICE_STATE(t) control layer → vocoder; linguistic Voice Identity as policy input; self-hearing via the audio modality) is NOT built — see `evidence/live-surgery/VOICE_BOX_REQUIREMENTS_SWEEP_2026-11-17.md` for the gap analysis and ordered plan; the renderer direction needs the operator's decision.
Native, not static: VoiceProfile graph + zero-shot choice + confirmation; owned renderer; no root; Whisper optional. **BUILT+LIVE** (spoken on the operator's PC). See `VOICE_BOX_GUIDE.md` §10 and `evidence/live-surgery/VOICE_BOX_STATE_2026-11-17.md`.
Quality: the operator finds the audio only just understandable — MAJOR renderer improvement is planned AFTER everything else is captured (G2P for real phonemes, better source model, optional neural/piper renderers, self-hearing loop). **OPEN (scheduled later)**.
Emotion: stale since 2026-11-15 (no triggers from failures/stalls/pauses/chat): **OPEN**.

## E. Operations the operator authorised / ruled
- Nothing stays "designed-not-built": **Vault phase 1 BUILT** (`src/vault.rs`); remaining items in DESIGNED_NOT_BUILT_REGISTRY (vault-mcp broker, config key migration, farm lens, in-world indicators, modality→tool auto-run registry) are **OPEN and owed**.
- All internal loops routed to Claude Code (testing); `[optimization] profile = "high_end"`; consciousness speech local. **LIVE**. Loops wait for the agent (no timeout).
- Browser no-sandbox for the single allowlisted government host: recorded, operator "yes".
- Never script with the internal token; narrow scope; say what is started. (Standing.)

## F. Defects found and fixed this session (each in CHECKLIST.md with evidence)
provider names vs ids; yes/no vote format; walk-start I-Loop wait; stale token file shadowing; provider handle flow; profile body wrapper; utterance edges; chat classified loop-internal; resume without re-simulation; browser cannot read PDFs (→ `browser_download` + `document_extract`, registration owed).
