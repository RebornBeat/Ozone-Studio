import re,glob,sys,os
# For every window_batch call site: the reservation it passes, the reply cap the same function sends, and what a failed parse becomes.
def fn_bounds(src, pos):
    starts=[m.start() for m in re.finditer(r'\n    (?:pub )?(?:async )?fn [a-z_0-9]+', src[:pos])]
    s=starts[-1] if starts else 0
    m=re.search(r'\n    (?:pub )?(?:async )?fn [a-z_0-9]+', src[pos:])
    e=pos+m.start() if m else len(src)
    return s,e
out=[]
for f in sorted(glob.glob('assets/pipelines/**/main.rs', recursive=True)+glob.glob('assets/pipelines/shared/*.rs')):
    if f.endswith('shared/window_batch.rs'): continue
    src=open(f).read()
    for m in re.finditer(r'window_batch::(batches|first_batch_len|fit_count_by_chars|all_pairs_plan|items_budget_tokens)\(', src):
        s,e=fn_bounds(src,m.start())
        body=src[s:e]
        name=re.search(r'fn ([a-z_0-9]+)', src[s:s+200]).group(1)
        line=src.count('\n',0,m.start())+1
        call=src[m.start():src.find(';',m.start())]
        args=call[call.find('(')+1:]
        # third argument (output reserve) = literal expression up to the next top-level comma
        depth=0;parts=[];cur=''
        for ch in args:
            if ch in '([': depth+=1
            if ch in ')]': depth-=1
            if ch==',' and depth==0: parts.append(cur.strip()); cur=''; continue
            cur+=ch
        parts.append(cur.strip())
        reserve=parts[2] if len(parts)>2 else parts[-1] if parts else '?'
        caps=sorted(set(re.findall(r'llm_zero_shot\(&?prompt, *([0-9_]+)', body)+re.findall(r'"max_tokens": *([0-9_]+)', body)))
        silent='unwrap_or_default()' in body and ('from_str' in body)
        retry = bool(re.search(r'split|halve|retry|recurs', body))
        out.append((f.replace('assets/pipelines/',''),line,name,m.group(1),reserve[:40],'/'.join(caps) or '(none in fn)','silent-empty' if silent else 'handled?', 'split-on-fail' if retry else ''))
print("sites:",len(out),"files:",len(set(o[0] for o in out)))
for o in out: print("%-34s %-5s %-34s %-15s %-22s %-10s %-13s %s"%o)
