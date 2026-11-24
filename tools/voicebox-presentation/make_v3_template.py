#!/usr/bin/env python3
"""Assemble the v3 presentation template (page4.tpl.html) from the v2 template (page3.tpl.html): v1 + v2 content is KEPT (operator: no omissions) and the new scenes are added.
Scene order: 0 idea | 1 hear the gap | 2 sources by family (v1) | 3 hear nine languages | 4 baselines from all data (__BASELINE_TABLE__) | 5 the living baseline schematic (v1) |
6 baseline vs default + acceptance | 7 why it is not understandable (WER + ablation) | 8 taxonomy and profiles | 9 hear mammals, environments, instruments (__CLIP_TILES__) |
10 the category-graph lesson | 11 where intelligence helps (call sites) | 12 native identification and language ID | 13 lexicon per language | 14 render-hear-compare loop (v1) |
15 when Ozone replies | 16 the walks | 17 the rules. The build script (build_v3.py) renders the narration, fills __EV__, __ROWS__ (11-voice seed), __BASELINE_TABLE__, __CLIP_TILES__ and __CREDITS__."""
import re
t = open("page3.tpl.html").read()
scenes = re.findall(r'  <div class="scene" data-s="\d+"[^>]*>.*?\n  </div>\n', t, re.S)
head = t[:t.index('  <div class="scene" data-s="0">')]; tail = t[t.index(' </section>'):]
byid = {i: sc for i, sc in enumerate(scenes)}          # v2 scenes: 0 idea,1 gap,2 world,3 seed,4 lexicon,5 next,6 reply,7 walks,8 rules
def sc(tag, title, body, hidden=True):
    return f'  <div class="scene" data-s="0"{" hidden" if hidden else ""}>\n   <span class="tag">{tag}</span>\n   <h2 class="rise">{title}</h2>\n{body}\n  </div>\n'
new = {}
new["sources"] = sc("sources by family", "Six families of sound, each with its source.", '''   <div class="grid3 three rise">
    <div class="card"><b>People</b><span class="n">2,484</span><small>LibriSpeech speakers · plus 110 in VCTK</small><small>CC BY 4.0 · check VCTK</small></div>
    <div class="card"><b>Instruments</b><span class="n">1,006</span><small>NSynth instruments, 305,979 notes</small><small>CC BY 4.0</small></div>
    <div class="card"><b>Mammals</b><span class="n">6,823</span><small>species in AnimalCLAP · dolphins, otters, horses</small><small>CC per recording</small></div>
    <div class="card"><b>Environment</b><span class="n">50k</span><small>FSD50K clips · ESC-50 · AudioSet labels</small><small>per clip · NC items flagged</small></div>
    <div class="card"><b>Music</b><span class="n">106,574</span><small>FMA songs · MedleyDB 122 · GiantSteps key and tempo</small><small>verify each</small></div>
    <div class="card"><b>Our own ears</b><span class="n">live</span><small>everything the ears label, behind a consent gate</small><small>local only</small></div>
   </div>''')
new["baselines"] = sc("baselines from all the data", "What real voices are, per language and per profile.", '''   <div class="scroll rise">__BASELINE_TABLE__</div>
   <p class="lede small">Per speaker first (median of that speaker's windows), then the distribution across speakers; counts are speakers. Pitch ranges use a continuity filter for the tracker's octave errors. Figures marked derived say so.</p>''')
new["schematic"] = sc("the living baseline", "The baseline keeps updating from everything heard.", '''   <svg class="rise" viewBox="0 0 640 190" width="100%" role="img" aria-label="Schematic: many thin curves, one per source, and a bold curve for their combined baseline with its centre marked"><g id="curves"></g>
    <line x1="320" y1="14" x2="320" y2="150" stroke="var(--warm)" stroke-width="2" stroke-dasharray="4 4"/><text x="326" y="22" style="fill:var(--warm)">baseline centre</text>
    <text class="mut" x="8" y="176">lower pitch</text><text class="mut" x="632" y="176" text-anchor="end">higher pitch</text></svg>
   <p class="lede small">Schematic of the idea, not data. Each baseline row keeps counts, measured values, the source and its licence. No confidence scores.</p>''')
new["accept"] = sc("baseline is not the default", "The default has to be understandable and inside the baseline.", '''   <ul class="ins rise">
    <li><b>Baseline</b>: what real voices are, as measured distributions per class, profile and language.</li>
    <li><b>Default</b>: the voice used when nothing else is chosen; accepted only if it is understandable (word error rate under the stage threshold) and every measured descriptor sits inside the baseline's 10th to 90th percentile.</li>
    <li><b>Every profile</b> carries its own acceptance record; the voice selector only offers accepted profiles and says why one is withheld.</li>
    <li>A failed check keeps the previous accepted voice and reports the failure.</li>
   </ul>''')
new["wer"] = sc("why the voice is not understandable", "Speech recognition cannot follow the Ozone voice yet.", '''   <div class="scroll rise"><table>
    <tr><th>voice</th><th>word error rate</th><th>heard as</th></tr>
    <tr><td>Real speakers (LibriSpeech)</td><td>3.3%</td><td>—</td></tr>
    <tr><td>Piper neural voice</td><td>3.8%</td><td>The birch canoes slid on the smooth planks.</td></tr>
    <tr><td>Ozone engine, original acoustics, real pronunciations (Lexicon)</td><td>67%</td><td>The earth's loose with the smooth legs.</td></tr>
    <tr><td>Ozone engine, all stages tried, real pronunciations</td><td>53%</td><td>the works can lose weight in the smooth legs.</td></tr>
    <tr><td>Same engine speaking from guessed pronunciations (letter rules)</td><td>94–106%</td><td>the expand oscillator's smooth lens.</td></tr>
   </table></div>
   <p class="lede small">Pronunciation was the dominant problem: with the dictionary the engine goes from about 100% to 67% errors, and the acoustic stages (aspiration, transitions, extra resonators, nasals, fricatives) take it to 53%. Learned tables from a crude alignment made it worse and were rejected, so a real aligner comes first. Whisper base.en is a blunt ruler on synthetic audio.</p>''')
new["taxonomy"] = sc("taxonomy and profiles", "Domain, class, profile, language.", '''   <div class="three rise">
    <div class="card"><b>Human speech</b><small>profiles: language, sex, age band, accent · tested for intelligibility</small></div>
    <div class="card"><b>Mammals</b><small>canid, felid, equid, bovid, cetacean, pinniped, primate, bat, elephant, bear … profiles: species, call type</small></div>
    <div class="card"><b>Birds and other animals</b><small>songbird, corvid, raptor, owl … amphibian, insect</small></div>
    <div class="card"><b>Instruments and music</b><small>keyboard, string, wind, brass, percussion, synth · genre, key, tempo</small></div>
    <div class="card"><b>Environment and machines</b><small>rain, thunder, wind, water, traffic, crowd · engine, alarm</small></div>
    <div class="card"><b>How it is kept</b><small>a baseline per class, profile and language; graph reach first, keywords only to find a node</small></div>
   </div>''')
new["clips"] = sc("hear mammals, environments, instruments", "Real recordings, one class at a time.", '''   <div class="langs rise">__CLIP_TILES__</div>
   <p class="lede small">Each clip is a real recording from a category a judgment marked as recordings of that class, with its licence and source kept.</p>''')
new["catgraph"] = sc("the category-graph lesson", "Keywords found Seattle for seal. The tree found the truth.", '''   <ul class="ins rise">
    <li>Searching category names for "seal" returned Seattle maps; "bat" returned alarm clocks; "dog" a sound studio.</li>
    <li>Walking the real tree from "Audio files of animals" showed Xeno-canto (7,643 files, mostly birds), "Audio files of animal sounds" (85 files, 13 subcategories) and a trap: "Human audio files about animals" (speech about animals).</li>
    <li>So: traverse from known roots, record the tree as a graph, and let a judgment decide whether a category holds real recordings of a class.</li>
   </ul>''')
new["callsites"] = sc("where intelligence helps", "Judgment goes where a rule stands in for understanding.", '''   <div class="three rise">
    <div class="card"><b>corpus_category_relevance</b><small>real recordings of class X, or speech about X?</small></div>
    <div class="card"><b>sound_class_assignment</b><small>which taxonomy node does this clip belong to; unknown is allowed</small></div>
    <div class="card"><b>corpus_discovery_assist</b><small>which roots to traverse next; a listing confirms they exist</small></div>
    <div class="card"><b>baseline_outlier_review</b><small>different sound or natural variation; removal needs unanimity and evidence</small></div>
    <div class="card"><b>prompt_language_handling</b><small>native, pivot or both, per prompt and per setting</small></div>
    <div class="card"><b>language_identify</b><small>only when script and lexicon hit rate are ambiguous</small></div>
   </div>''')
new["native"] = sc("native identification", "Learn the sound, not the category name.", '''   <ul class="ins rise">
    <li>Labelled clips become sound events; a native detector is trained on them and replaces the working one only if it wins on held-out sounds.</li>
    <li>Then a horse neigh is recognised from the sound itself, including in recordings no category ever labelled.</li>
    <li>Language identification works the same way: VoxLingua107 (107 languages, 6,628 hours) and FLEURS (102 languages) are the training sources.</li>
    <li>Later the same idea reaches mammal calls with structure, and language labels on the EEG recordings.</li>
   </ul>''')
new["loop"] = sc("hearing itself, hearing music", "Render, hear, compare, adjust.", '''   <div class="loop rise"><span class="node on" id="n0">render</span><span class="arrow">→</span><span class="node" id="n1">hear it back</span><span class="arrow">→</span><span class="node" id="n2">compare to baseline</span><span class="arrow">→</span><span class="node" id="n3">adjust</span></div>
   <p class="lede">The ears already hear the Voice Box and label it as speech. The same loop, fed with instruments and music, is how it learns to create what it hears.</p>''')
order = [byid[0], byid[1], new["sources"], byid[2], new["baselines"], byid[3], new["schematic"], new["accept"], new["wer"], new["taxonomy"], new["clips"], new["catgraph"], new["callsites"], new["native"], byid[4], new["loop"], byid[6], byid[7], byid[8]]
out = head + "".join(order) + tail
out = out.replace("const NS=9,", f"const NS={len(order)},")
# CSS for the small additions
out = out.replace("</style>", ".grid3 .card small:last-child{margin-top:2px}\n</style>", 1)
out = re.sub(r'<span class="tag">\d+ · ', '<span class="tag">', out).replace("· v2<", "· v3<")
# v1 behaviours restored: schematic curves + the render-hear-compare animation
curves = """(function(){const g=document.getElementById('curves');if(!g)return;let h='';
 for(let k=0;k<9;k++){const mu=320+(k-4)*16+((k*37)%11-5),sg=34+((k*13)%9);let d='';for(let x=20;x<=620;x+=10){const y=150-118*Math.exp(-((x-mu)**2)/(2*sg*sg))*(0.55+((k*7)%5)*0.06);d+=(d?'L':'M')+x+' '+y.toFixed(1)}
 h+='<path d="'+d+'" fill="none" stroke="var(--trace)" stroke-opacity=".35" stroke-width="1.5"/>'}
 let d='';for(let x=20;x<=620;x+=10){const y=150-128*Math.exp(-((x-320)**2)/(2*52*52));d+=(d?'L':'M')+x+' '+y.toFixed(1)}
 h+='<path d="'+d+'" fill="none" stroke="var(--trace)" stroke-width="3.5"/><line x1="20" y1="150" x2="620" y2="150" stroke="var(--line)"/>';g.innerHTML=h})();
let loopTimer=0;function loopAnim(on){clearInterval(loopTimer);const lo=['n0','n1','n2','n3'].map(i=>document.getElementById(i)).filter(Boolean);if(!on||!lo.length)return;let j=0;const f=()=>{lo.forEach((n,k)=>n.classList.toggle('on',k===j));j=(j+1)%lo.length};f();loopTimer=setInterval(f,1100)}
"""
out = out.replace("const NS=", curves + "const NS=", 1)
out = out.replace("cap.textContent=e.k==='c'", "loopAnim(!!scenes[e.s].querySelector('#n0'));cap.textContent=e.k==='c'", 1)
open("page4.tpl.html", "w").write(out); print(len(order), "scenes")
