# Natural sense of direction: a researched study (2026-11-26, DEFERRED, docs only)

## 0. What the operator asked (verbatim), and a correction

> "now with the tests and live surgery and everything we have prepared its interesting I magnetism and geo and all so ozone-studio can have a natural scene of direction and like humans we can do web search but also pigeons magnetics geo all stability how humans this natural mechanism for the body to know like gravity all how we do it naturally"

> "I saying human we use magnetism or w.e for a natural sense of direction or pigeons do or something like pigeons have the best one but we all have we can add a meta component like our assistant and ripple and others or w.e for a sense of direction or sense of being? but again it is just interesting studies but this is after you complete everything else of higher importance"

> "i never said anything about ears etc I just said sense of direction we have naturally do a web search on it all capture it correctly and pigeons and all"

**Correction.** The first version of this file (commit 901dce1) framed the idea around "the Ears" and the inner ear, as if those came from the operator. They did not: that framing was mine. This version is rebuilt from a web search, with sources cited. Claims are stated at the strength the sources support, and contested points are marked as contested.

**Scope:** a study for a future meta component (the operator's words: "like our assistant and ripple"). Nothing is built. It comes after everything of higher importance.

## 1. What the research says

### 1.1 The general principle (animals and humans)
- Navigation is commonly described in two steps, a **map** ("where am I relative to the goal") and a **compass** ("which way is that"). This is Kramer's map-and-compass model, built on homing-pigeon experiments.
  - Sources: Tufts / Bingman chapter (pigeon.psy.tufts.edu/asc/Bingman); Lohmann et al. 2022 review (lohmannlab.web.unc.edu …/2022_MagneticMapReview_Lohmann_et_al_JCPA.pdf).
- **Path integration** (dead reckoning: keeping track of where you are from your own movement) needs three parts: a compass, an odometer (distance), and an integrator.
  - Without an external compass reference the errors accumulate, and over long distances the strategy becomes useless. External cues are what correct it.
  - Sources: Sussex insect-navigation chapters (sussex.ac.uk/lifesci/insectnavigation); PMC6462409; PMC7700066.

### 1.2 Pigeons ("pigeons have the best one")
- **Compass:** birds use the sun, the stars and Earth's magnetic field. A *magnetic compass* (keeping a direction) is distinct from a *magnetic map* (knowing position) (Lohmann 2022; Bingman).
- **Map:** what the pigeon's map is made of is **still debated**.
  - A 2024 review (Gagliardo & Bingman, *Curr. Opin. Neurobiol.*) supports an **olfactory map** from unfamiliar sites. A second, hippocampus-dependent system uses **familiar visual landmarks**, which takes over within a few km of the loft. GPS tracking transformed this research. (arpi.unipi.it, Gagliardo & Bingman 2024)
  - A 2025 review (Hagstrum, *J. Comp. Physiol. A*) argues for **infrasound** direction-finding and questions the olfactory map. Critics say the infrasound case lacks a described navigation system and statistics. (usgs.gov publication 70269513; PMC4203629)
  - The **magnetic map** is called well-established in some animals (Lohmann 2022). For pigeons the evidence is mixed: magnetic anomalies sometimes disrupt homing, and a Conversation explainer calls the magnetic-map hypothesis largely unsupported for pigeons. (theconversation.com/explainer-how-do-homing-pigeons-navigate-25633)
- **Mechanism candidates** for magnetic sensing in animals include magnetite-based receptors and light-dependent (cryptochrome) compasses. This is an active research area, and nothing here is settled.

### 1.3 Other animals (for the "all" in the operator's question)
- **Sea turtles, salmon and some birds** appear to imprint on the magnetic field of their birthplace when young (inclination and intensity give regions distinct "signatures") and use it to return as adults. This is the geomagnetic imprinting hypothesis. (Lohmann 2022; tethys.pnnl.gov geomagnetic-imprinting; PMC8918461)
- **Bees and desert ants:** a sky compass (the sun, and **polarized skylight**, which works even when the sun is hidden). The odometer differs: optic flow in bees, step-based proprioception in desert ants. Bees communicate direction and distance with the waggle dance. (Labhart & Meyer 2002, imls.uzh.ch; Wehner 1996; Sussex chapters)
- **Celestial cues** are widespread; even dung beetles use them. (nwf.org Animal Navigators)

### 1.4 Humans ("like humans … the natural mechanism for the body to know, like gravity")
- In mammals (mostly rodents), **head-direction cells** encode heading, likely via a ring-attractor circuit, and **grid / place cells** support a spatial map. These cells combine **self-motion cues** (vestibular, proprioceptive, motor copies, optic flow) with **environmental cues** rather than doing pure path integration. (Nature Neurosci nn.4658; PMC5108893; pure.mpg.de 2024 Curr. Opin. Neurobiol.; Scientific American "The brain cells behind a sense of direction")
- **Humans:** our sense of direction comes from integrating visual and non-visual (vestibular / gravity, proprioceptive) cues. Human entorhinal cortex shows head-direction-like activity, and the same signal appears when people *imagine* a goal direction. (Scientific American; WEF "How do we navigate?")
- **Human magnetic sense: unresolved.** Wang et al. 2019 (*eNeuro*) found that EEG alpha power drops when an Earth-strength field is rotated, only for Northern-Hemisphere-like geometry, and argued for a magnetite-type transducer. It is a single-lab study and replication is open. Rats' head-direction cells do **not** appear to track the geomagnetic field. (pubmed 31028046; PMC6494972; eneuro.org ENEURO.0483-18.2019)
- **Culture and learning matter.** Guugu Yimithirr speakers describe space in absolute cardinal directions rather than left/right, and are reported to point to north to within about 13°. A strong sense of direction can be **trained by habit and language**, not only inherited. (Levinson 1997, pure.mpg.de; Haviland 1998)
- **"We can do web search":** humans also correct their sense of direction from outside: asking others, maps, search. In animal terms that is an external correction, like a landmark.

### 1.5 Design lessons (what the research consistently shows)
1. No single cue is trusted alone. Self-motion drifts, and absolute references (sun / sky polarization, magnetic field, landmarks, smell or sound gradients) correct it.
2. Map and compass are separate problems: knowing where you are is not the same as knowing which way to go.
3. Senses are learned and imprinted (turtles, salmon, Guugu Yimithirr). A good sense of direction is calibrated by experience.
4. Where the evidence is contested (the pigeon map, human magnetoreception), a system should hold the alternatives open and test, not pick one.

## 2. Proposal for Ozone (Claude Code's design, labelled as such, deferred)

A meta component, as the operator said, "like our assistant and ripple": a **sense-of-direction / sense-of-being** layer with two parts.

**2a. Direction in the physical world.** Only if a device has the sensors, and only with consent: default OFF, stays local, the same consent rule as the microphone.

| research element | Ozone counterpart | exists | needed |
|---|---|---|---|
| self-motion / path integration | IMU orientation fusion + integration (IMU `real.rs` FuseOrientation, wired 2026-11-26; gravity and turning from the accelerometer and gyroscope) | yes, drifts | fusion with absolute fixes, uncertainty stated |
| magnetic compass | magnetometer heading (a 9-axis fusion) | no | EDIT: the magnetometer step in the fusion |
| magnetic map / imprinting | measured field intensity and inclination against the World Magnetic Model, and against what Ozone "imprinted" at its home location | no | DATA: WMM coefficients (via quarantine) + a native evaluator |
| sky compass | sun position from time + location (ephemeris) | no | later |
| landmarks / familiar map | geospatial graphs (native geodesy), known places | geodesy yes | later |
| asking / web search | web search, agents, the graph | yes | the policy for when to ask (§2b) |

**2b. Direction in its own work ("sense of being").** Ozone's main "where am I" is in its graph: which workspace, project and walk it is in; its position in the task tree and blueprint; what changed (ripple); time; which profile is speaking; how far it is from the goal.
- Map = the graph.
- Compass = the goal direction (what the next step serves).
- Path integration = accumulated steps since the last checkpoint (it drifts).
- Landmarks = stable hubs (identity hubs, methodologies).
- Web search / asking = the correction to use when its own estimate is uncertain.
- Proposed: a `BearingsState` graph node (position in the work + uncertainty), updated by ripple events, with the asking policy as a yes/no call site ("is my position uncertain enough to ask?").

**Binding doctrines:** consent; local-first; no invented position, direction or declination (absent stays absent); graph-first with provenance; no caps; judgements stay yes/no; contested science stays an open hypothesis, tested with gates.

## 3. Order (after the higher-priority work)
1. A deeper literature pass from the primary sources above (deep-research), saved here.
2. The sense-of-being part (2b) first, since it needs no device sensors: the BearingsState node, ripple updates, the asking call site.
3. The physical part (2a), consent-gated: magnetometer fusion, then WMM data and evaluator, then the device reader, then a gate (does fused direction beat each single cue on recorded truth?).

## Sources
- [Lohmann et al. 2022, magnetic map review (J. Comp. Physiol. A)](https://lohmannlab.web.unc.edu/wp-content/uploads/sites/8154/2023/09/2022_MagneticMapReview_Lohmann_et_al_JCPA.pdf) · [PMC8918461](https://pmc.ncbi.nlm.nih.gov/articles/PMC8918461)
- [Bingman: Behavioral and Neural Mechanisms of Homing and Migration in Birds](https://pigeon.psy.tufts.edu/asc/Bingman)
- [The Conversation: how do homing pigeons navigate?](https://theconversation.com/explainer-how-do-homing-pigeons-navigate-25633)
- [Gagliardo & Bingman 2024, olfactory system and hippocampus in pigeon navigation](https://arpi.unipi.it/retrieve/61149bde-950d-42ed-90af-2a5954ea6c29/Gagliardo%20and%20Bingman%202024The%20avian%20olfactory%20system%20and%20hippocampus%20Complementary%20roles%20in%20the%20olfactory%20and%20visual%20guidance%20of%20homing%20pigeon%20navigation.pdf)
- [USGS: olfactory map vs infrasound direction finding](https://www.usgs.gov/publications/avian-navigation-comparing-olfactory-navigational-map-and-infrasound-direction-finding) · [PMC4203629](https://pmc.ncbi.nlm.nih.gov/articles/PMC4203629)
- [Geomagnetic imprinting hypothesis (salmon, sea turtles)](https://tethys.pnnl.gov/publications/geomagnetic-imprinting-unifying-hypothesis-long-distance-natal-homing-salmon-sea)
- [Labhart & Meyer 2002, polarization vision](https://www.imls.uzh.ch/static/CMS_publications/neuhauss/literatur_labhart/pdf/Labhart_Meyer_CurrOp2002.pdf) · [Sussex insect navigation](https://www.sussex.ac.uk/lifesci/insectnavigation/documents/graham-2019-encyc-anim-behav.pdf) · [PMC6462409](https://pmc.ncbi.nlm.nih.gov/articles/PMC6462409) · [PMC7700066](https://pmc.ncbi.nlm.nih.gov/articles/PMC7700066)
- [NWF: Animal Navigators](https://nwf.org/Magazines/National-Wildlife/2014/FebMarch/Animals/Animal-Navigation)
- [Nature Neuroscience nn.4658](https://www.nature.com/articles/nn.4658) · [PMC5108893](https://pmc.ncbi.nlm.nih.gov/articles/PMC5108893) · [Scientific American: the brain cells behind a sense of direction](https://www.scientificamerican.com/article/the-brain-cells-behind-a-sense-of-direction/) · [Scientific American: do humans have some kind of magnetic sense?](https://www.scientificamerican.com/article/do-humans-have-some-kind/) · [WEF: how do we navigate?](https://www.weforum.org/stories/all/how-do-we-navigate/)
- [Wang et al. 2019, eNeuro (human alpha-band response to geomagnetic rotation)](https://www.eneuro.org/content/6/2/ENEURO.0483-18.2019) · [PubMed 31028046](https://pubmed.ncbi.nlm.nih.gov/31028046/)
- [Levinson 1997, Guugu Yimithirr spatial description](https://pure.mpg.de/pubman/item/item_66622_3/component/file_66623/1997_Spatial_description_in_Guugu_Yimithirr.pdf) · [Haviland 1998](https://pages.ucsd.edu/~jhaviland/Publications/ETHOSw.Diags.pdf)
