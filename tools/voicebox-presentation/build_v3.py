#!/usr/bin/env python3
"""Build the v3 narrated presentation (written 2026-11-23, NOT yet run). Inputs: page4.tpl.html (make_v3_template.py), baseline JSONs from corpus_baseline.py (speech: LibriSpeech + Commons per
language; non-speech per class), clip manifests, lang_picks.json, lang_measures.txt. Steps: render the narration per scene with the Voice Box (narrator profile = the CURRENT accepted default
when one exists, else the baseline-informed profile — the page says which), convert to mp3, add real-voice clips (9 languages, English real/default/informed, mammal/environment/instrument
exemplars from the class manifests: one short clip per class), fill the placeholders, write the artifact HTML (scratchpad path given on the command line).
Usage: build_v3.py <out.html> [--speech-baselines <json> ...] [--class-manifests <glob>] [--narrator-params <json>]"""
import base64, glob, json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from render import render

NARR = {
 0: "Everything we hear, kept alive. This is the baseline voice, in its third version: every voice, language, species and instrument we have captured, and the walks that keep running behind it.",
 1: "First, the gap. Listen. This is the default voice. This is the baseline-informed voice. And this is a real speaker.",
 2: "Six families of sound feed the baseline: people, instruments, mammals, environments, music, and our own ears.",
 3: "Nine languages, nine human voices, each a real recording.",
 4: "Now the baselines, measured from many speakers, per language and per profile. Male and female voices differ in pitch centre; the engine's default sits at the male centre and misses the range.",
 5: "The first seed, from eleven voices in nine languages, gave the same picture on a small scale.",
 6: "The baseline keeps updating from everything heard: many thin curves, one bold centre.",
 7: "The baseline is not the default. The default must be understandable, and inside the baseline. Every profile carries its own acceptance record.",
 8: "Speech recognition can now partly follow the Ozone voice. With the dictionary, the engine makes about two thirds errors, and about half with the acoustic stages. Piper scores a few percent. We found that guessed pronunciations, not only the sound, had hidden the real picture.",
 9: "Every sound has a domain, a class, a profile and, for speech, a language.",
 10: "Now mammals, environments and instruments, real recordings, one class at a time.",
 11: "Keywords found Seattle for seal. The category tree found the truth, including a trap: speech about animals.",
 12: "Judgment goes where a rule stands in for understanding: whether a category holds real recordings, which class a clip belongs to, which roots to explore, which clips are outliers.",
 13: "Then the system learns the sound itself, so a horse neigh is recognised from the sound, and languages are told apart the same way.",
 14: "Every language needs its own lexicon: words, sounds and tones. Only English exists today; we capture them all.",
 15: "Render, hear, compare, adjust. The same loop teaches it music.",
 16: "When Ozone replies, it replies to a human, so it selects the human profile, in the reply language set in settings.",
 17: "The walks keep running. They have already shown that the background loops spend the provider quota, that a modality mention could pause a whole walk, and that the CAD pipeline is an honest stub.",
 18: "The rules hold. Speakers are profiles, never individuals. Numbers come from measurements. Every licence is recorded. This is a baseline in progress: measured, and not yet finished.",
}
def mp3(src, dst, ss=None, t=None):
    a = ["ffmpeg", "-y", "-loglevel", "error"] + (["-ss", str(ss)] if ss is not None else []) + (["-t", str(t)] if t else []) + ["-i", src, "-ac", "1", "-ar", "22050", "-b:a", "48k", dst]; subprocess.run(a, check=True)
def dur(p): return round(float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", p], capture_output=True, text=True).stdout), 2)
def b64(p): return "data:audio/mpeg;base64," + base64.b64encode(open(p, "rb").read()).decode()

def baseline_table(paths):
    rows = ""
    for p in paths:
        b = json.load(open(p))
        for lang, v in sorted((b.get("by_language_sex") or b.get("by_language") or {}).items()):
            g = lambda k, f="{:.0f}": (f.format(v[k]["median"]) if v.get(k) else "—")
            rows += f"<tr><td>{lang}</td><td>{v['speakers']}</td><td>{g('f0_median_hz')}</td><td>{g('f0_range_st','{:.1f}')}</td><td>{g('tilt_db_oct','{:.1f}')}</td><td>{g('syll_per_s','{:.1f}')}</td></tr>"
    return "<table><tr><th>language | sex</th><th>speakers</th><th>F0 Hz</th><th>range st</th><th>tilt dB/oct</th><th>syll/s</th></tr>" + rows + "</table>"

def main(a):
    out = a[1]; D = "/tmp/claude-1000/narr/v3"; os.makedirs(D, exist_ok=True)
    params = json.load(open(a[a.index("--narrator-params") + 1])) if "--narrator-params" in a else {"breathiness": 0.08, "brightness": 0.2, "f0_hz": 130.0, "intensity": 0.8, "intonation": 2.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
    EV = []
    for s in range(19):
        w = f"{D}/n{s}.wav"; render(NARR[s], params, w); m = f"{D}/n{s}.mp3"; mp3(w, m); EV.append({"k": "n", "s": s, "a": b64(m), "cap": NARR[s], "d": dur(m)})
        if s == 1:   # default / informed / real English
            L = os.path.expanduser("~/ozone-data/real/speech_lang"); sent = "Glue the sheet to the dark blue background."
            dflt = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
            for hl, cap, pr in (("c-def", "Default voice", dflt), ("c-tun", "Baseline-informed voice", params)):
                w2 = f"{D}/{hl}.wav"; render(sent, pr, w2); m2 = f"{D}/{hl}.mp3"; mp3(w2, m2); EV.append({"k": "c", "s": 1, "a": b64(m2), "cap": cap, "hl": hl, "d": dur(m2)})
            m3 = f"{D}/c-real.mp3"; mp3(f"{L}/en_wc_m105_spoken_en.wav", m3, 1.5, 4.5); EV.append({"k": "c", "s": 1, "a": b64(m3), "cap": "Real speaker (English)", "hl": "c-real", "d": dur(m3)})
        if s == 3:   # nine languages
            for code, name in [("es", "Spanish"), ("ja", "Japanese"), ("zh", "Chinese"), ("fr", "French"), ("de", "German"), ("ru", "Russian"), ("pt", "Portuguese"), ("ar", "Arabic"), ("hi", "Hindi")]:
                m4 = f"{D}/l_{code}.mp3"; mp3(os.path.expanduser(f"~/ozone-data/real/speech_lang/{code}.wav"), m4, 2.0, 4.0); EV.append({"k": "c", "s": 3, "a": b64(m4), "cap": name, "hl": "t-" + code, "d": dur(m4)})
        if s == 10:  # class exemplars: one clip per class manifest
            tiles = ""
            for man in sorted(glob.glob(os.path.expanduser(a[a.index("--class-manifests") + 1] if "--class-manifests" in a else "~/ozone-data/quarantine/commons_class/manifest_*.jsonl"))):
                row = json.loads(open(man).readline()); hl = "k-" + row["domain"] + "-" + row["class"]
                m5 = f"{D}/{hl}.mp3"; mp3(row["path"], m5, 0, 5)
                tiles += f'<div class="card" id="{hl}"><b>{row["class"]}</b><small>{row["domain"]} · {row.get("license","")}</small></div>'
                EV.append({"k": "c", "s": 10, "a": b64(m5), "cap": f'{row["domain"]} / {row["class"]}', "hl": hl, "d": dur(m5)})
    t = open("page4.tpl.html").read()
    paths = a[a.index("--speech-baselines") + 1:a.index("--class-manifests")] if "--speech-baselines" in a and "--class-manifests" in a else (a[a.index("--speech-baselines") + 1:] if "--speech-baselines" in a else [])
    total = sum(e["d"] for e in EV); mm = f"{int(total // 60)}:{int(total % 60):02d}"
    t = t.replace("__EV__", json.dumps(EV)).replace("__BASELINE_TABLE__", baseline_table(paths)).replace("__CLIP_TILES__", tiles if "tiles" in dir() else "").replace("Play all 3 minutes", f"Play all {mm}").replace("0:00 / 3:00", f"0:00 / {mm}")
    t = t.replace("__ROWS__", "").replace("__CREDITS__", "see lang_picks.json and the class manifests")
    open(out, "w").write(t); print(out, len(t), mm)

if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 2 else print(__doc__)
