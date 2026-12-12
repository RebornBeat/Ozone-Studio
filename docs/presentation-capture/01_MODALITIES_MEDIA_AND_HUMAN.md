# 01 — Media and human modalities: the full spectrum of good

Proposals, not working features (see 00). Format: **ID Title** — what it does. *Data:* what real files would show it (HAVE = already in `~/ozone-data/real`; NEED = see 07).

---
## SPEECH (speech / voice)
Reads speech recordings; Ozone's own from-scratch Voice Box speaks and measures. Graph: words, phones, timing, speakers, prosody.

- SP-01 **Live accessible captions in any language** — hear, transcribe, and show text with word timing for deaf and hard-of-hearing people, privately on-device. *Data:* HAVE LibriSpeech; NEED multi-language corpora (Common Voice).
- SP-02 **Voice banking for people who will lose speech (ALS, throat cancer)** — record with consent, measure their own voice baseline, later speak in a voice measured from them. Never adopted as identity without consent. *Data:* NEED consented recordings.
- SP-03 **Speech-therapy mirror** — measure a learner's phones, timing and pitch against a measured baseline and show the difference, not a score. *Data:* HAVE LibriSpeech; NEED atypical-speech sets (licence-checked).
- SP-04 **Stutter and dysfluency mapping** — mark repetitions, blocks and prolongations on the timeline for clinicians' review. *Data:* NEED SEP-28k-style sets.
- SP-05 **Dysarthria intelligibility tracking over months** — a person's own baseline versus today, shown as a measured curve. *Data:* NEED consented longitudinal audio.
- SP-06 **Endangered-language documentation** — phone inventory, minimal pairs and example words of a language with few speakers, linked to text and maps. *Data:* NEED field recordings with community permission.
- SP-07 **Dialect atlas** — measured vowel spaces per region plotted on a map (speech → geospatial). *Data:* NEED regional corpora.
- SP-08 **Pronunciation coaching in a learner's own language pair** — contrast the learner's phones with the target language's measured ones.
- SP-09 **Child language development timeline (parent-owned)** — vocabulary and phone growth over years, kept by the family.
- SP-10 **Oral-history preservation** — an elder's recorded stories graphed by people, places, dates and linked to photographs and maps.
- SP-11 **Speech-in-noise hearing check** — measure comprehension difficulty across noise types for hearing-aid fitting research.
- SP-12 **Cognitive-change early signals (research)** — measure pause patterns and word-finding gaps across years for researchers, never a diagnosis.
- SP-13 **Singing voice study** — vibrato, register breaks, breath, for vocal-health teaching (Ozone has singing as a measured class).
- SP-14 **Emotion-aware reading for audiobooks** — measured prosody of a narrator reused as a template for expressive reading.
- SP-15 **Lecture-to-study-guide** — transcribe, segment by topic, link each segment to figures and slides.
- SP-16 **Courtroom / meeting transcripts with speaker turns** — turn-taking, overlap and speaking-time balance shown neutrally.
- SP-17 **Call-for-help triage research** — language identification and calm routing aids for emergency lines, with human decision-makers.
- SP-18 **Telephone-quality restoration of archive speech** — measure degradation and show the same words at higher clarity.
- SP-19 **Speech from EEG, speech from brain (research)** — align heard speech with EEG epochs (speech ↔ EEG) to study language processing. *Data:* HAVE KaraOne EEG.
- SP-20 **Whisper / lip-reading support** — pair low-volume speech with lip video for people who need both channels (speech ↔ video).
- SP-21 **Speaker diversity audit of a dataset** — measure which voices a corpus actually contains, so gaps are visible (bias audit exists in tools).
- SP-22 **Translation with voice preserved** — speak a translation in a voice measured from the original speaker, with consent.

## AUDIO / MUSIC
Reads recordings and music; graph: beats, key, chords, sections, instruments.

- AU-01 **Music learned by how it sounds** — a creative collaborator that builds music from measured structure, not from copied files (operator direction).
- AU-02 **Score reconstruction from a recording** — notes, rhythm and chords into notation for learners.
- AU-03 **Music-therapy research layer** — tempo, key and dynamic range of the pieces used in a study, linked to outcomes.
- AU-04 **Stem separation as accessibility** — raise the voice, lower the band, for hard-of-hearing listeners.
- AU-05 **Instrument learning companion** — listen to a student, show timing and pitch drift against the measured piece.
- AU-06 **Lost-folk-song preservation** — recordings, lyrics, maps and performers linked together.
- AU-07 **Cover and sample provenance** — show what a track shares with earlier works by measured melody and rhythm (judged, reviewed).
- AU-08 **Sonification of any data** — turn a genome, a protein, an EEG, a river's flow or a hospital's queue into sound so blind scientists can explore it. *(cross-modal)*
- AU-09 **Room-acoustics fixing** — measure a classroom's echo and suggest placement for speech clarity.
- AU-10 **Hearing-protection monitoring** — loudness exposure across a day for workers and musicians.
- AU-11 **Podcast-to-chapters** — structure, topics and links to references.
- AU-12 **Heart and lung sounds study (research)** — stethoscope recordings aligned with ECG and breathing data. *Data:* NEED PhysioNet PCG sets.
- AU-13 **Sleep-sound study** — snore, apnea-like pauses and ambient noise on a night's timeline.
- AU-14 **Music across cultures** — scale and rhythm structure compared across traditions without ranking them.
- AU-15 **Audio forensics for accountability** — verify a recording's continuity and edits for human-rights documentation.
- AU-16 **Silent-film live scoring** — video scene structure drives a measured accompaniment.

## SOUND (animals, environment, instruments, machines) — the living-baseline domains
Taxonomy already captured: human speech; **mammals** (canid, felid, equid, bovid, cetacean, pinniped, primate, chiropteran, elephantid, ursid, mustelid, rodent); **birds** (songbird, corvid, raptor, owl, waterfowl); **other animals** (amphibian, insect, reptile, fish); instruments; music; **environment** (rain, thunder, wind, water, fire, traffic, crowd, urban, indoor, nature); machines (engine, alarm, appliance, tool).

- SN-01 **Biodiversity census from sound** — who is calling, where, when; a living species list per site. *Data:* NEED xeno-canto, BirdCLEF.
- SN-02 **Individual identification** — recognise the same whale / elephant / bird by its call signature, to follow lives without tagging.
- SN-03 **Call-type dictionaries** — catalogue each species' call types and when they occur, as hypotheses for biologists (never claimed as translation).
- SN-04 **Cetacean and ship-noise mitigation** — link whale calls to vessel traffic so slow-down zones can be evidence-based. *(sound ↔ geospatial)*
- SN-05 **Elephant infrasound and early warning** — low-frequency calls and ground vibration for human-wildlife conflict.
- SN-06 **Bat echolocation near wind farms** — find the nights and conditions bats are active so turbines can pause. *(sound ↔ geospatial ↔ control)*
- SN-07 **Poaching and illegal-logging detection (protective)** — gunshot and chainsaw patterns raise alerts for rangers.
- SN-08 **Beehive health from hum** — colony state, queen presence, swarming signs from sound and temperature.
- SN-09 **Grain-pest detection** — hear weevils inside stored grain before loss.
- SN-10 **Coral-reef health soundscape** — healthy reefs are loud; track recovery after restoration.
- SN-11 **Insect-decline monitoring** — long, cheap recorders give trends where nets cannot.
- SN-12 **Frog and amphibian disease signals** — call changes as an early flag for survey teams.
- SN-13 **Pet and farm-animal welfare** — distress and pain vocalisations in sheep, pigs, cattle, dogs, for earlier human attention.
- SN-14 **Wildlife-corridor planning** — where animals call becomes a map layer.
- SN-15 **Soundscape of a city and public health** — traffic, crowd and nature indices per neighbourhood against noise guidelines.
- SN-16 **Machine health by ear** — an engine, pump or hospital air handler that sounds different before it fails.
- SN-17 **Seismic and volcanic sound (infrasound)** — long-wave arrays as another hazard layer.
- SN-18 **Cross-species comparison** — measured pitch range, rate and structure across all classes, human as the template (operator ruling).
- SN-19 **Language of animals as a research question** — test which call properties carry reproducible context (playback only under ethics review).
- SN-20 **Instrument identification and tuning** — keyboard, string, wind, brass, percussion measured for teaching and restoration.
- SN-21 **Weather by ear** — rain intensity, hail, thunder distance from microphones in remote sensors.
- SN-22 **Ocean-noise baselines** — fix the quiet reference so the rise is measurable. *Data:* NEED Watkins, DCLDE, Orcasound.
- SN-23 **Living baseline voice** — the default voice built from everything heard (many speakers, species, instruments), each with provenance.
- SN-24 **Rare-sound library for education** — a classroom hears and sees a call, its spectrogram and its species page together.

## TEXT
- TX-01 **Plain-language versions of legal and medical documents** — each simple sentence linked to the sentence it came from.
- TX-02 **Literature graph with contradictions** — find claims two papers make that cannot both hold, for human review.
- TX-03 **Reading support for dyslexia** — structure, short paragraphs and spoken text in the user's own voice choice.
- TX-04 **Multilingual lexicons for all languages** — the Lexicon of every language graphed from real text.
- TX-05 **Archive search that understands paragraphs** — find a passage by its meaning inside a million pages.
- TX-06 **Provenance-tracked summaries** — every summary sentence points back to its source span.
- TX-07 **Policy and law diff** — what changed between two versions of a regulation, in plain words.
- TX-08 **Historical-text normalisation** — old spellings mapped to modern forms without losing the original.
- TX-09 **Biography graph** — people, places, dates and relations from a body of letters.
- TX-10 **Patient-readable discharge notes (consented)** — the clinician's note beside a plain-language version.
- TX-11 **Misinformation context cards** — show what a claim's sources say, and what they do not.
- TX-12 **Teaching texts at several levels** — one concept at five reading levels, all linked.
- TX-13 **Poetry and rhythm analysis** — metre and sound patterns across a tradition.
- TX-14 **Standards and manuals cross-references** — find every place a rule is cited across a document set.

## IMAGE
- IM-01 **Art study and cultural heritage** — composition, colour, symmetry across paintings, linked to texts about them. *Data:* HAVE Vitruvian Man, Monet, Vermeer, Caravaggio.
- IM-02 **Alt text that is true** — descriptions of what is measured in the picture, for blind users.
- IM-03 **Plant-disease field guide** — leaf photos linked to hyperspectral and weather data. *Data:* NEED PlantVillage-style sets.
- IM-04 **Pathology slide organisation (research)** — tissue regions and counts for pathologists' review. *Data:* NEED TCGA, Camelyon.
- IM-05 **Retina and dermatology photo organisation (research)** — a clinician's own cases arranged, never diagnosed by Ozone.
- IM-06 **Handwriting and manuscript reading** — transcribe and link to the text modality.
- IM-07 **Damage tracking of monuments** — compare images across years.
- IM-08 **Astronomical image catalogue** — objects and transients from public survey images. *Data:* NEED NASA FITS.
- IM-09 **Satellite change maps** — forests, floods, informal settlements, linked to geospatial.
- IM-10 **Microscopy counting** — cells, crystals, plankton, pollen.
- IM-11 **Colour-blind-safe redesign** — show the same chart as a colour-blind person sees it.
- IM-12 **Museum-wide visual search** — find "all works with this composition".
- IM-13 **Forgery and restoration study** — brushwork and pigment layers with hyperspectral. *(image ↔ hyperspectral)*
- IM-14 **X-ray / CT / MRI slice organisation (research)** — slices of a scan arranged and linked to the 3D model. *Data:* NEED OpenNeuro, TCIA.
- IM-15 **Weather and cloud atlas** — cloud types linked to radar and forecasts.

## VIDEO
- VD-01 **Sign-language to text and voice** — video of signing into written and spoken language, both ways (needs a sign-language capability).
- VD-02 **Scene structure and captioning aid** — shots, scenes, speakers, silence. *Data:* HAVE Sintel.
- VD-03 **Surgical and procedure video structure** — phases and instruments timeline for teaching.
- VD-04 **Camera-trap wildlife census** — species, counts, behaviour from remote cameras, linked to sound. *(video ↔ sound ↔ geospatial)*
- VD-05 **Gait and movement analysis from ordinary video** — joint angles over time for rehab (video ↔ kinematics).
- VD-06 **Sports and ergonomics injury prevention** — posture and load patterns.
- VD-07 **Lecture indexing** — slides, speaker and board synchronised with speech.
- VD-08 **Film study across cultures** — editing rhythm and shot types compared.
- VD-09 **Time-lapse biology** — cell division, plant growth, wound closure as measured curves.
- VD-10 **Traffic-safety near-miss study** — junction designs compared with measured movement.
- VD-11 **Animal behaviour ethograms** — behaviours labelled and timed for welfare studies.
- VD-12 **Wildfire smoke spotting** — early plume detection from fixed cameras (protective).
- VD-13 **Lip-reading support** — silent speech visualised for people with hearing loss.
- VD-14 **Misinformation provenance** — find where a clip first appeared and what it was cut from.

## UIDOCUMENT (interfaces)
- UI-01 **Accessibility audit of any interface** — contrast, order, labels, targets measured and listed.
- UI-02 **One interface, many renderings** — the same app as voice-only, large-print, switch-access.
- UI-03 **Government-form simplification** — find the redundant fields and the confusing wording.
- UI-04 **Interface translation** — preserving layout, not only words.
- UI-05 **Legacy screen migration** — screens of an old system into modern ones with every function kept.
- UI-06 **Usability for older adults** — measured touch targets and text sizes against guidelines.
- UI-07 **Medical-device interface review** — find ambiguous alarms and units before they confuse a clinician.
- UI-08 **Chatbot-in-context accessibility** — voice and text agree about what is on screen.

## MATH
- MA-01 **Proof checking and gap finding** — steps, assumptions and scope, with the unsupported step marked for a human.
- MA-02 **Formula-to-code verification** — link the equation in a paper to the function that implements it and test both agree. *(math ↔ code ↔ text)*
- MA-03 **Conjecture patterns across theorem libraries** — find structural similarities for mathematicians to examine. *Data:* NEED Lean mathlib, Metamath.
- MA-04 **Teaching graph of mathematics** — every concept, prerequisite and worked example linked.
- MA-05 **Units and dimensions checking** — catch a physics or medical dosage formula with inconsistent units.
- MA-06 **Statistics reproducibility** — recompute a paper's reported numbers from its data.
- MA-07 **Symbolic derivations for engineers** — step-by-step with each rule named.
- MA-08 **Proofs about safety rules** — show a control law stays inside bounds under stated assumptions. *(math ↔ control)*
- MA-09 **Number-theory and combinatorial exploration** — find and record patterns in large computed tables.
- MA-10 **Math for the blind** — LaTeX to speakable and tactile forms. *(math ↔ haptic ↔ speech)*

## CODE
- CO-01 **Understand any codebase** — dependencies, data flow, call structure and design patterns, shown as a graph.
- CO-02 **Vulnerability and secret finding (protective)** — data flows from untrusted input to sensitive actions.
- CO-03 **Scientific-code reproducibility** — which functions produce which figures in a paper.
- CO-04 **Legacy-code rescue** — COBOL, Fortran, old scripts mapped before rewriting.
- CO-05 **Medical-device software review aid** — traceability from requirement to function to test.
- CO-06 **App accessibility from source** — missing labels found where they are made.
- CO-07 **Open-hardware firmware ↔ schematic link** — which pin each driver uses. *(code ↔ PCB)*
- CO-08 **Education** — a learner clicks a function and sees what calls it and what it changes.
- CO-09 **Licence and dependency audit** — everything a project pulls in, with licences.
- CO-10 **Self-description** — Ozone reading its own code and docs as a demonstration of the graph.

---
Counts: speech 22, audio 16, sound 24, text 14, image 15, video 14, uidocument 8, math 10, code 10 = **133**.
