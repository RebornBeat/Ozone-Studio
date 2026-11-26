"""J5/J6 (written 2026-11-25, EDITED — not run): EEG TRIALS and WINDOWS as a graph, linked to WORDS through the Lexicon's Lexeme containers (the cross-modal hub). Input JSON config (modality `eeg_trials`, ext .json):
  {"kind": "karaone", "subject": "MM05", "root": "<…/MM05 dir>", "window_s": 1.0, "hop_s": 0.5, "fs_hz": 1000, "lexicon_language": "en"}
  {"kind": "sentdex", "root": "<…/sentdex_extracted/model_data>"}
KARAONE (imagined speech; subject MM05): EEGRecording > Trial (165: index, prompt, kind = word | phoneme) > Phase {clearing, stimulus, thinking, speaking} (start/end SAMPLE from epoch_inds.mat: `clearing_inds`, `thinking_inds`, `speaking_inds` = two per trial, [2i] = the heard stimulus (it follows clearing), [2i+1] = the vocalised window (it follows thinking) — an INFERENCE from timing order,
recorded as a property and checked by verify_karaone_pairing.py) > Window (fixed length `window_s`, hop `hop_s`, sample start/end; features are NOT computed here — they are native measurements of the EEG engine, J11). Relationships: Contains (Recording→Trial→Phase→Window), Precedes (trials in order; phases in time order; windows in time order), SameTrialAs (the phases of one trial), OccursDuring (Window→Phase),
Mentions (Trial→LexemeRef for the 4 WORD prompts pat/pot/knew/gnaw when the Lexicon has materialised the word), Realises (Trial→PhonemeRef for the 7 phonemic prompts /iy/ /uw/ /m/ /n/ /piy/ /tiy/ /diy/ with their ARPAbet), RelatedTo (clearing Phase → State `Rest`). A word the Lexicon has not materialised gets NO edge and is listed in `gap_words` (never guessed).
SENTDEX (OpenBCI, 16 ch): Corpus > Session (one 250×16×60 window per file; unix timestamp, label, split train|validation, file path) with Precedes in time order. Labels: `left`/`right` are INTENT labels (Intent node; Mentions → LexemeRef of the word; Session —CorrelatesWithIntent→ Intent); **`none` is a STATE label, not a word**: node type State `NoCommand` with label_kind=state and semantic=unverified
("rest / no-command class added so the model can separate real left/right from noise; whether the person was told to clear the mind is not documented") — no Lexeme link by default, only an optional `NamedBy` edge to the word's Lexeme as a NAME. Sessions —RelatedTo→ State for none.
Entry points: the recording / corpus node. No scores; counts and measured sample indices only."""
import glob, json, os
from graph_extract import G
PHON = {"iy": "IY", "uw": "UW", "m": "M", "n": "N", "piy": "P IY", "tiy": "T IY", "diy": "D IY"}
def lexeme_ledger(lang):
    p = os.path.join(os.environ.get("OZONE_ZSEI_DATA_DIR", "zsei_data"), "lexicon", lang, "materialized.json")
    return json.load(open(p)) if os.path.exists(p) else {}
def _native_karaone(root):
    """NATIVE .mat reads (2026-11-25, replaces scipy.io.loadmat): prompts (cell of strings) and the epoch index pairs, via the EEG pipeline's ReadMat."""
    import sys as _s, numpy as _np
    _s.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "shared") if "graph-mcp" in os.path.abspath(__file__) else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared"))
    from native_mat import loadmat
    af = loadmat(os.path.join(root, "all_features_simple.mat"))["all_features"]
    prompts = [p if isinstance(p, str) else str(_np.ravel(p)[0]) for p in af["prompts"]]
    ei = loadmat(os.path.join(root, "epoch_inds.mat"))
    rows = lambda x: [_np.ravel(v) for v in x] if isinstance(x, list) else [_np.ravel(r) for r in _np.asarray(x)]
    return prompts, rows(ei["clearing_inds"]), rows(ei["thinking_inds"]), rows(ei["speaking_inds"])
def karaone(cfg, g):
    root = os.path.expanduser(cfg["root"]); fs = int(cfg.get("fs_hz", 1000)); ws, hs = float(cfg.get("window_s", 1.0)), float(cfg.get("hop_s", 0.5)); led = lexeme_ledger(cfg.get("lexicon_language", "en"))
    prompts, clr, thk, spk = _native_karaone(root)   # native .mat reads (scipy removed 2026-11-25)
    n = len(prompts); rec = g.node("EEGRecording", cfg.get("subject", "MM05"), f"KaraOne {cfg.get('subject', 'MM05')} raw EEG", dataset="KaraOne imagined speech (Zhao & Rudzicz 2015)", channels=62, fs_hz=fs, raw_dir=root, trials=n)
    # K13 (EDITED 2026-11-25, uncompiled/untested): optional `features` = the *_karaone_windows.jsonl written by build_eeg_features.py (native eeg Measure per window). A Window whose (trial, phase, start_sample) has a measured row gets its band power as properties: `band_relative_power_json` (channel → band → %) and the scalar band means over channels (`rel_delta`…`rel_gamma`) so the graph query can group/aggregate them. A window with no row stays WITHOUT features (reported in `windows_without_features`), never zero-filled.
    meas = {}
    if cfg.get("features"):
        for l in open(os.path.expanduser(cfg["features"])):
            r = json.loads(l)
            if r.get("status") == "ok": meas[(r["trial"], r["phase"], r["start_sample"])] = r["band_relative_power"]
    n_feat = 0; gap = []; lex_ref = {}; ph_ref = {}; rest = g.node("State", "Rest", "clearing / rest period of the paradigm", label_kind="state"); prev_trial = None
    def windows(start, end):
        a = start
        while a + int(ws * fs) <= end: yield a, a + int(ws * fs); a += max(1, int(hs * fs))
    for i in range(n):
        p = prompts[i]; word = not p.startswith("/")
        t = g.node("Trial", f"trial {i + 1}", f"{p} ({'word' if word else 'phoneme'})", index=i, prompt=p, kind="word" if word else "phoneme", positional_pairing="prompt[i] <-> epoch i by position (unverified against a third source)")
        g.edge(rec, t, "Contains")
        if prev_trial is not None: g.edge(prev_trial, t, "Precedes")
        prev_trial = t
        phases = [("clearing", clr[i]), ("stimulus", spk[2 * i] if len(spk) > 2 * i else None), ("thinking", thk[i]), ("speaking", spk[2 * i + 1] if len(spk) > 2 * i + 1 else None)]
        pn = []
        for name, iv in phases:
            if iv is None: continue
            s0, s1 = int(iv[0]), int(iv[1]); ph = g.node("Phase", f"{name} {i + 1}", f"{name} {s0}–{s1}", phase=name, start_sample=s0, end_sample=s1, duration_s=(s1 - s0) / fs, fs_hz=fs, naming_inference=("speaking_inds[2i]=stimulus, [2i+1]=vocalised (timing order)" if name in ("stimulus", "speaking") else None))
            g.edge(t, ph, "Contains"); pn.append((s0, ph))
            if name == "clearing": g.edge(ph, rest, "RelatedTo")
            prevw = None
            for a, b in windows(s0, s1):
                bp = meas.get((i, name, a)); extra = {}
                if bp:
                    n_feat += 1; extra["band_relative_power_json"] = json.dumps(bp)
                    for band in ("Delta", "Theta", "Alpha", "Beta", "Gamma"):
                        v = [c[band] for c in bp.values() if band in c]
                        if v: extra["rel_" + band.lower()] = round(sum(v) / len(v), 4)
                w = g.node("Window", f"w {i + 1}.{name}.{a}", f"{a}–{b}", start_sample=a, end_sample=b, phase=name, trial=i, **extra); g.edge(ph, w, "Contains"); g.edge(w, ph, "OccursDuring")
                if prevw is not None: g.edge(prevw, w, "Precedes")
                prevw = w
        pn.sort(key=lambda x: x[0])
        for (_, a), (_, b) in zip(pn, pn[1:]): g.edge(a, b, "Precedes"); g.edge(a, b, "SameTrialAs")
        if word:
            cid = led.get(p)
            if cid is None: gap.append(p)
            else:
                if cid not in lex_ref: lex_ref[cid] = g.node("LexemeRef", p, f"Lexeme container {cid}", lexeme_container=cid, language=cfg.get("lexicon_language", "en"))
                g.edge(t, lex_ref[cid], "Mentions")
        else:
            key = p.strip("/").lower()
            if key not in ph_ref: ph_ref[key] = g.node("PhonemeRef", p, f"prompt {p}", arpabet=PHON.get(key), arpabet_known=key in PHON)
            g.edge(t, ph_ref[key], "Realises")
    n_win = sum(1 for nd in g.nodes if nd["node_type"] == "Window")
    return rec, {"gap_words": sorted(set(gap)), "trials": n, "windows": n_win, "windows_with_features": n_feat, "windows_without_features": n_win - n_feat}
def sentdex(cfg, g):
    import numpy as np
    root = os.path.expanduser(cfg["root"]); led = lexeme_ledger(cfg.get("lexicon_language", "en")); corp = g.node("EEGCorpus", "Sentdex BCI", "OpenBCI 16-channel sessions, left/right/none", dataset="Sentdex/BCI (recovered), OpenBCI Cyton 16 ch", shape="250 frames × 16 channels × 60 spectral bins", root=root)
    intents = {}; gap = []; state = g.node("State", "NoCommand", "'none' class: rest / no-command (instruction undocumented; possibly a clear mind)", label_kind="state", semantic="unverified")
    sessions = []
    for split, base in (("train", "data"), ("validation", "validation_data")):
        for lab in ("left", "right", "none"):
            for f in sorted(glob.glob(os.path.join(root, base, lab, "*.npy"))):
                ts = int(os.path.basename(f).split(".")[0]); sessions.append((ts, lab, split, f))
    sessions.sort(); prev = None
    for ts, lab, split, f in sessions:
        s = g.node("Session", f"{ts}", f"{lab} {split}", timestamp=ts, label=lab, split=split, path=f); g.edge(corp, s, "Contains")
        if prev is not None: g.edge(prev, s, "Precedes")
        prev = s
        if lab == "none": g.edge(s, state, "RelatedTo")
        else:
            if lab not in intents:
                intents[lab] = g.node("Intent", lab, f"intended direction: {lab}", label_kind="intent"); cid = led.get(lab)
                if cid is None: gap.append(lab)
                else: lx = g.node("LexemeRef", lab, f"Lexeme container {cid}", lexeme_container=cid); g.edge(intents[lab], lx, "Mentions")
            g.edge(s, intents[lab], "CorrelatesWithIntent")
    cid = led.get("none")
    if cid is not None: lx = g.node("LexemeRef", "none", f"Lexeme container {cid} (NAME only)", lexeme_container=cid); g.edge(state, lx, "NamedBy")
    return corp, {"sessions": len(sessions), "gap_words": sorted(set(gap))}
def extract(path):
    cfg = json.load(open(path)); g = G(); root, info = (karaone if cfg["kind"] == "karaone" else sentdex)(cfg, g)
    name = [n for n in g.nodes if n["node_id"] == root][0]["name"]
    return g.out([f"EEG {cfg['kind']}: {len(g.nodes)} nodes, {len(g.edges)} edges; {info}"], domain="eeg trials", entry_points=[name], **info)
