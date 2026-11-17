# Voice box — live state, tests and findings (2026-11-17)

Source of truth for intent: `docs/VOICE_BOX_GUIDE.md` (read in full 2026-11-17). Test rows: VB1–VB8 (`docs/REVIEW_E2E_STATE_2026-11-01.md:77`, `MASTER_TEST_GUIDE.md:435`). Everything below was observed on the operator's PC (the DR instance); nothing is assumed.

## What was exercised
| Row | Test | Result 2026-11-17 | Evidence |
|---|---|---|---|
| speaker check | `spd-say -w "Voice test from Claude Code …"` (speech-dispatcher, espeak-ng output module) | **PASS — the operator heard it** | operator message "I heard the test" |
| VB1 | real voice pipeline binary (`target/pipelines/release/voice`), action `Speak`, no engine | **PASS (honest failure)**: `success:false`, `audio_base64:null`, error "no TTS engine produced audio — piper: binary 'piper' not found; espeak-ng: not found; festival: text2wave not found"; transcript still returned | direct run of the real binary |
| VB2 | Speak with an engine → decodable WAV, rate change reflected | **BLOCKED**: no engine on the box (`libespeak-ng.so.1` is installed, the `espeak-ng` CLI is not; no piper, no festival) | `which`, `ls /usr/lib/x86_64-linux-gnu` |
| VB3 | whisper round trip (ASR) | **BLOCKED**: `[voice].whisper_cpp_path = /usr/local/bin/whisper-cli` does not exist (model `~/ozone-models/whisper/ggml-base.en.bin` is present; `ffmpeg`, `arecord` present); `[voice] enabled = false` in config.toml | file checks |
| VB4 | check-up writes the CONSCIOUSNESS_RESPONSE record with store emotion | **PASS (live)**: after the loops were routed to Claude Code, `zsei_data/consciousness/consciousness_responses.jsonl` gained two rows — `source: assistant-check-up` (container 42247) and `source: i-loop-reflection` — each `type: CONSCIOUSNESS_RESPONSE, channel: text`, `emotion {primary: satisfaction, valence 0.8, arousal 0.0, dominance 0.0}`; 49 rows in the file | the file |
| VB5 | orchestrator reply carries no consciousness record | not re-run (guide §1/§7 rule); the walk's answers are task outputs, not in the file | — |
| VB6 | both chats show the same entry | not run (UI) | — |
| VB7 | output disabled → no audio call | not run (needs `[voice]` wiring test) | — |
| VB8 | RAM floor with TTS + whisper and no walk | not run | — |

| VB2' (built + tested 2026-11-17) | real pipeline `Speak`, no payload engine → speech-dispatcher local playback; `GetVoices` real probe | **PASS**: `GetVoices` → 39 real voices (speech-dispatcher), no error; `Speak` → `success:true, played_locally:true`, `error` still reports the engines that failed ("… — spoken locally via speech-dispatcher instead"), transcript returned; `OZONE_VOICE_LOCAL_PLAYBACK=off` disables it | direct run of the rebuilt `target/pipelines/release/voice` |

## Findings (open, each to be built — nothing is design-only)
1. **No TTS engine installed.** Fix on the operator's side: `sudo apt install espeak-ng` (CLI + the data already present). Then VB2 re-runs through the real pipeline (`Speak` → WAV → playback).
2. **No ASR binary at the configured path**, voice disabled in config. Needs `whisper-cli` (whisper.cpp build) at `whisper_cpp_path` and `[voice] enabled = true` — operator setup, then VB3.
3. **The emotion on every consciousness response is stale.** `zsei_data/consciousness/emotional_state.json` was last written 2026-11-15 (timestamp 1794778198, triggers all `task_success`), arousal/dominance/stability are 0.0, and the same `satisfaction 0.8` is stamped on every response since. The guide's non-negotiable ("no fabricated emotion: state comes from real ConsciousnessStore triggers") is met in letter (it is the store's value) but the state is not evolving — the emotional system is not receiving triggers from the events that are happening (failures, stalls, the vault/loops work). To be traced: who calls `observe_*` triggers and why failures (security-mcp failures, stalled AMTs, paused walks) produce none.
4. **Routing the loops to the agent feeds the I-Loop its own calls.** The I-Loop prompt (223 K chars) was mostly hundreds of `CoordinationEvent: MCP tool call: agent_claude-code` containers spanned out from the signal graph — the agent-routed model calls are recorded as coordination events and the loop then reads them. A self-amplifying input; span-out must exclude model-call transport events (`kind:tool_call, agent:orchestrator` for `agent_*` tools).
5. **`GetVoices` is a static two-entry list**, not an engine probe (guide §8 follow-up). **`MetaPortion` not switched to `useVoiceIO`.** The richer record fields (`audio_ref`, `voice_identity_id`, `voice_policy`, `graph_context`, `self_heard`) are not written — correctly absent, not faked.
6. **The AVB itself (VOICE_STATE(t), parameter engine, neural vocoder, identity manifold, self-hearing) is NOT built** — guide §3/§4/§6 "Then". A `VoiceIdentity` struct and container persistence exist (`orchestrator/voice.rs`), but nothing renders sound from it.

## Next builds (ordered, each with its test row)
1. ~~engine probe for `GetVoices` + local playback via `spd-say`~~ — BUILT and tested 2026-11-17 (VB2'). Remaining on that line: the UI reads `played_locally` (types in `ozoneClient.ts` / `useVoiceIO` do not know the field yet).
2. emotional-trigger wiring for failures/stalls/pauses (finding 3) — VB4 with a changed emotion.
3. span-out exclusion of model-call transport events (finding 4).
4. `MetaPortion` → `useVoiceIO`; consciousness-response display with the differentiation record in chat (guide §6 "Next").
5. AVB pipeline stages as separate, tested steps: text → prosodic plan → VOICE_STATE(t) trajectory → renderer (engine-backed first: piper/espeak parameters), then Voice Identity policy and self-hearing.
