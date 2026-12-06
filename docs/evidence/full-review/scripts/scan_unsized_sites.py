import re,glob
CALL=re.compile(r'(?:self\.|executor\.)?llm_zero_shot\(&?(\w+), *([0-9_]+)\)|"max_tokens": *([0-9_]+)')
def fn_at(src,pos):
    ms=list(re.finditer(r'\n[ ]*(?:pub )?(?:async )?fn [a-z_0-9]+', src[:pos])); m=ms[-1]
    nxt=re.search(r'\n[ ]*(?:pub )?(?:async )?fn [a-z_0-9]+', src[pos:])
    return m.group(0).strip()[:60], m.end()-m.start()+m.start(), (pos+nxt.start() if nxt else len(src)), m.start()
rows=[];ok=[]
for f in sorted(glob.glob('assets/pipelines/modalities/*/main.rs')):
    src=open(f).read(); crate=f.split('/')[-2]
    for m in CALL.finditer(src):
        sig,s,e,s0=fn_at(src,m.start()); body=src[s0:e]
        name=re.search(r'fn ([a-z_0-9]+)',sig).group(1); cap=m.group(2) or m.group(3)
        sized=('window_batch::' in body) or ('windows_for(' in body) or ('all_pairs_plan' in body) or ('batches_with_reply' in body)
        lists=bool(re.search(r'to_string_pretty\(&|\.join\("\\n"\)|\.join\(", "\)', body))
        takes=re.findall(r'\.take\(([0-9a-zA-Z_:.]+)\)', body)
        line=src.count('\n',0,m.start())+1
        small = int(cap.replace('_',''))<=20
        rows.append((crate,name,line,cap,sized,lists,takes,small))
unsized=[r for r in rows if r[5] and not r[4] and not r[7]]
takes=[r for r in rows if r[6]]
print("model calls with a literal budget:",len(rows),"| list-sending and sized:",len([r for r in rows if r[5] and r[4]]),"| yes/no or tiny (<=20):",len([r for r in rows if r[7]]),"| single-value:",len([r for r in rows if not r[5] and not r[7]]))
print("--- list-sending, NOT window-sized (cap, crate, function, line) ---")
for r in sorted(unsized,key=lambda r:(r[0],r[2])): print("%-15s %-44s line %-5d cap %-5s take=%s"%(r[0],r[1],r[2],r[3],r[6]))
print("--- any .take(n) inside a function that calls the model (n, crate, function, line of the call) ---")
for r in takes: print("%-15s %-44s call line %-5d take=%s sized=%s"%(r[0],r[1],r[2],r[6],r[4]))
