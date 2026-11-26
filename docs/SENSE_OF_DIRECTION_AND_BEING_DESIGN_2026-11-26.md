# Sense of direction and sense of being: a study (2026-11-26, DEFERRED)

> **Operator, 2026-11-26:** "humans … we use magnetism or whatever for a natural sense of direction, or pigeons do … pigeons have the best one, but we all have [one]. We can add a meta component like our assistant and ripple and others, for a sense of direction or sense of being … it is just interesting studies, but this is after you complete everything else of higher importance."

**Status:** captured design only, nothing built. It comes AFTER the higher-priority items: the open edits, the build pass and the runs. It is captured now so that nothing is lost.

## 1. What living bodies do: the study list (to be read from sources, not asserted here)

Each line is a research topic to verify against literature before anything is built. Claims are kept at the level of widely taught biology.

| sense | in animals / humans | what it gives |
|---|---|---|
| gravity / down | vestibular otoliths (utricle, saccule) | which way is down; linear acceleration |
| turning | semicircular canals | angular velocity |
| body position | proprioception (muscle spindles, joint receptors) | where the parts are without looking |
| path integration | dead reckoning from self-motion (insects, mammals) | "how far and which way I came" |
| heading | head-direction cells (mammals) | a stable internal compass |
| place / map | place cells, grid cells (mammals); the cognitive map | "where I am" in a learned space |
| magnetic compass and map | birds (homing pigeons are the classic case), sea turtles, salmon; mechanisms studied include magnetite-based receptors and light-dependent radical-pair (cryptochrome) compasses | heading from field direction / inclination; position from field intensity and inclination gradients |
| landmarks / sun / stars | birds, insects (sun compass with time compensation) | absolute references that correct drift |
| social / asking | humans asking someone or searching | external correction (Ozone: web search, an agent, the graph) |

Design lesson from biology: no single sense is trusted alone. Self-motion drifts, and absolute references (gravity, magnetic field, landmarks, sun) correct it. The brain fuses them and knows its own uncertainty.

## 2. The Ozone mapping: a "Bearings" meta component, stacked like the Ears

The Ears are a sense stacked on the sound modality, with per-device settings and a consent gate (microphone OFF by default). Bearings follows the same shape.

### 2a. Physical bearings (device sensors; consent-gated, default OFF, local only)

| bodily sense | Ozone source | exists today | edit needed |
|---|---|---|---|
| gravity / down | accelerometer → Madgwick `FuseOrientation` (IMU real.rs, wired 2026-11-26) | yes (6-DoF) | — |
| turning | gyroscope (same) | yes | — |
| magnetic compass | magnetometer → MARG Madgwick (9-DoF) | **no** (6-DoF only) | **EDIT:** the magnetometer step in `madgwick_step` |
| true north | geomagnetic declination from the World Magnetic Model | no | **DATA:** WMM coefficients via quarantine; a native WMM evaluator |
| magnetic map (the pigeon) | measured field intensity / inclination against the WMM expectation → position cue + anomaly | no | EDIT after the WMM |
| place | GNSS fix → geospatial (native geodesy) | geodesy yes; no device fix | device GNSS reader (consent-gated) |
| path integration | IMU dead reckoning (real.rs integrates; drift stated) | yes (drifts) | fuse with fixes (Kalman / complementary), with uncertainty stated |
| landmarks / sun | camera + solar ephemeris; Wi-Fi / known places | no | later |

### 2b. Sense of being: orientation in the work, not in space

Ozone's real "where am I" lives mostly in its graph:
- which workspace / project / walk it is in;
- its position in the AMT and blueprint;
- what changed since it last looked (ripple);
- time (the date line);
- which profile is speaking;
- how far it is from the goal.

That is path integration and place cells over the graph. The proposed parts:
- a **BearingsState** node in the consciousness graph, holding the current context position and its uncertainty;
- ripple events updating it, the way self-motion updates the head-direction signal;
- **landmarks** = stable graph hubs (identity hubs, methodologies);
- **asking for directions** = web search / agent / graph query, used when uncertainty is high. This is the "humans can web search" part of the operator's note.

## 3. Doctrine constraints (binding when built)

- **Consent:** location and motion are as sensitive as the microphone. Per-device consent gate, default OFF, data stays local (local first, then sync EU only with consent). Never sent to an outside service.
- **No invented values:** no default position, no assumed declination. Absent stays absent, and every fused estimate states its uncertainty.
- **Graph-first:** readings and estimates are graph entities with provenance (sensor, time, method).
- **No caps:** every sample kept; chunk and stream.
- **Judgements stay yes/no:** e.g. "is this a magnetic anomaly or a sensor fault?" goes to the strength-N review, never to a score.

## 4. Order of work (after the higher-priority items)

1. Literature pass (deep-research skill) on the §1 topics, kept as docs with sources.
2. MARG Madgwick (magnetometer) in IMU real.rs, plus a B1 test on a real 9-DoF recording.
3. WMM: DATA via quarantine, then a native evaluator → declination, inclination, intensity.
4. The device sensor reader behind a consent gate (as the Ears).
5. The BearingsState graph node and its ripple updates; the "ask for directions" policy (when uncertain → search or ask).
6. Gate: does fused heading / position beat each single source on recorded truth (a paired interval)? Adopt only on a pass.
