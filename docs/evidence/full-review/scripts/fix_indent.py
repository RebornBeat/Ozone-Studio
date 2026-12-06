import re,sys
for f in sys.argv[1:]:
    L=open(f).read().split('\n'); fixed=0; blocks=0
    # 1. the `let prompt = render(` line that lost its indentation (and the blank line the rewrite left after it)
    for i,l in enumerate(L):
        if l.startswith('let prompt = render('):
            j=i+1
            while j<len(L) and L[j].strip()=='': j+=1
            ind=len(L[j])-len(L[j].lstrip(' '))
            L[i]=' '*ind+l
            if i+1<len(L) and L[i+1].strip()=='': del L[i+1]
            fixed+=1
    # 2. the match block: from the `(match` line to the first line that CLOSES it (starts with `})`), arms indented from that line
    i=0
    while i<len(L):
        m=re.match(r'^([ ]*)\(match serde_json::from_str::<Vec<serde_json::Value>>\(&json_str\) \{$',L[i])
        if m:
            ind2=len(m.group(1)); base=8
            for k in range(i-1,max(0,i-80),-1):
                if L[k].lstrip(' ').startswith('let reply_item_tokens'): base=len(L[k])-len(L[k].lstrip(' ')); break
            j=i+1; guard=0
            while j<len(L) and not L[j].lstrip(' ').startswith('})') and guard<40:
                if L[j].strip():
                    old=len(L[j])-len(L[j].lstrip(' '))
                    L[j]=' '*(ind2+4+max(0,old-base))+L[j].lstrip(' ')
                j+=1; guard+=1
            assert guard<40 and j<len(L), 'match block end not found near line %d in %s'%(i+1,f)
            L[j]=' '*ind2+L[j].lstrip(' '); blocks+=1; i=j
        i+=1
    open(f,'w').write('\n'.join(L)); print('%-15s prompt lines %d, match blocks %d'%(f.split('/')[-2],fixed,blocks))
