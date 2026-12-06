import re,glob,sys
FULL = set(sys.argv[1:])
KEYS = ('let fit','if fit','let mut out','out.extend','return out','match self.llm','self.llm_zero_shot','serde_json::from_str','let prompt','let scaffold','let batches','[{{','for r in','for (a, b) in')
def fn_bounds(src,pos):
    starts=[m.start() for m in re.finditer(r'\n    (?:pub )?(?:async )?fn [a-z_0-9]+', src[:pos])]
    s=starts[-1] if starts else 0
    m=re.search(r'\n    (?:pub )?(?:async )?fn [a-z_0-9]+', src[pos:])
    return s,(pos+m.start() if m else len(src))
for f in sorted(glob.glob('assets/pipelines/modalities/*/main.rs')):
    src=open(f).read(); crate=f.split('/')[-2]
    for m in re.finditer(r'window_batch::(batches|first_batch_len|fit_count_by_chars|all_pairs_plan)\(', src):
        s,e=fn_bounds(src,m.start()); body=src[s:e]; base=src.count('\n',0,s)
        name=re.search(r'fn ([a-z_0-9]+)', src[s:s+200]).group(1)
        print("################ %s  %s  (line %d)"%(crate,name,src.count('\n',0,m.start())+1))
        full = crate in FULL
        for i,l in enumerate(body.split('\n')):
            t=l.strip()
            if not t: continue
            if full or t.startswith(KEYS) or 'Return ONLY' in t or 'window_batch::' in t or (t.startswith('for ') and (' in ' in t)):
                print("%d: %s"%(base+i+1,l[:170]))
