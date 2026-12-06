import re,glob,sys
APPLY = len(sys.argv)>1 and sys.argv[1]=='apply'
def fn_at(src,pos):
    ms=list(re.finditer(r'\n    (?:pub )?(?:async )?fn ([a-z_0-9]+)', src[:pos]))
    m=ms[-1]; start=m.start()
    nxt=re.search(r'\n    (?:pub )?(?:async )?fn [a-z_0-9]+', src[pos:])
    return m.group(1), start, (pos+nxt.start() if nxt else len(src))
total=0; skipped=[]
for f in sorted(glob.glob('assets/pipelines/modalities/*/main.rs')):
    src=open(f).read(); crate=f.split('/')[-2]
    if crate=='text': continue
    for m in re.finditer(r'semantic_relations::windows_for\(', src):
        a_name,a_s,a_e=fn_at(src,m.start()); A=src[a_s:a_e]
        # the window function B, if A hands each window to one
        bs=re.findall(r'self\.([a-z_0-9]+)\(&[a-z_]+\[a\.\.b\]\)', A)
        if bs:
            b_name=bs[0]
            bm=re.search(r'\n    (?:async )?fn %s\b'%re.escape(b_name), src)
            if not bm: skipped.append((crate,a_name,b_name,'fn not found')); continue
            _,b_s,b_e=fn_at(src,bm.start()+1); body=src[b_s:b_e]
        else:
            b_name='(same fn)'; b_s,b_e=a_s,a_e; body=A
        calls=[c for c in re.finditer(r'llm_zero_shot\(&prompt, *([0-9_]+)\)\.await', body)]
        if len(calls)!=1: skipped.append((crate,a_name,b_name,'%d reply-shaped calls'%len(calls))); continue
        c=calls[0]; n=c.group(1); line=src.count('\n',0,b_s+c.start())+1
        total+=1
        if APPLY:
            new=src[:b_s+c.start()]+'llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await'+src[b_s+c.end():]
            open(f,'w').write(new)
        print("%-15s %-48s -> %-34s line %-5d was %s%s"%(crate,a_name,b_name,line,n,'  [applied]' if APPLY else ''))
print("sites:",total,"skipped:",skipped)
