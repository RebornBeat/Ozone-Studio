import re,glob
H=('OnGraphCreated','OnInferRelationships','OnEdgeCompletion','OnCrossModalityLink')
print("%-15s %-16s %-16s %-12s %s"%('crate','OnGraphCreated','OnInferRel','OnEdgeCompl','OnXLink'))
for f in sorted(glob.glob('assets/pipelines/modalities/*/main.rs')):
    src=open(f).read(); crate=f.split('/')[-2]
    m=re.search(r'::TriggerSemanticHook \{ graph_id, hook \} => \{', src)
    if not m:
        print("%-15s %s"%(crate,'(no such match arm)')); continue
    start=m.end()
    endm=re.search(r'\n        [A-Za-z0-9_]+::[A-Za-z0-9_]+(?: \{| \()', src[start:])
    body=src[start:start+(endm.start() if endm else 6000)]
    out=[]
    for k,hook in enumerate(H):
        i=body.find(hook)
        if i<0: out.append('absent'); continue
        j=body.find('=>',i); seg=body[j+2:]
        nxt=len(seg)
        for h2 in H[k+1:]:
            p=seg.find(h2)
            if p!=-1: nxt=min(nxt,p)
        seg=seg[:nxt]
        code=[l for l in seg.split('\n') if l.strip() and not l.strip().startswith('//')]
        llm=('.llm_' in seg) or ('llm_execute' in seg) or ('infer_' in seg and '(' in seg)
        tag='REFUSE' if 'success: false' in seg else ('state' if 'SemanticEnriched' in seg else ('note' if ('version_notes' in seg or 'VersionNote' in seg) else 'work'))
        out.append(f"{tag}{'/llm' if llm else ''}/{max(0,len(code)-1)}L")
    print("%-15s %-16s %-16s %-12s %s"%(crate,*out))
