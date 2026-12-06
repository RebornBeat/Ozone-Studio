import re,sys
APPLY=len(sys.argv)>1 and sys.argv[1]=='apply'
f='assets/pipelines/modalities/text/main.rs'
L=open(f).read().split('\n'); n1=n2=0
for i,l in enumerate(L):
    m=re.search(r'"max_tokens": *([0-9_]+)', l)
    if m and int(m.group(1).replace('_',''))>20:
        site='?'
        for j in range(i,max(0,i-60),-1):
            s=re.search(r'llm_execute_at\("([a-z_0-9]+)"', L[j])
            if s: site=s.group(1); break
        print("reply  line %-6d %-36s was %-5s -> derived"%(i+1,site,m.group(1)))
        if APPLY: L[i]=l[:m.start(1)]+'semantic_relations::reply_budget_tokens()'+l[m.end(1):]
        n1+=1
    m=re.search(r'fit_chunk_to_window\("([a-z_.]+)", *([a-z_]+), *([0-9_]+), *(&build|build)\)', l)
    if m and int(m.group(3).replace('_',''))>20:   # a yes/no validator's 20-token reserve stays
        print("chunk  line %-6d section %-34s reserve %-5s -> derived"%(i+1,m.group(1),m.group(3)))
        if APPLY: L[i]=l[:m.start(3)]+'semantic_relations::call_reserve_tokens()'+l[m.end(3):]
        n2+=1
if APPLY: open(f,'w').write('\n'.join(L))
print("reply budgets:",n1,"chunk reserves:",n2, "[applied]" if APPLY else "(dry run)")
