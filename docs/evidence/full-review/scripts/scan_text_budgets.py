import re
for crate in ('text','code'):
    src=open('assets/pipelines/modalities/%s/main.rs'%crate).read()
    print("=== %s: every literal max_tokens — line | site | max_tokens | how the input is sized in the same function (first match) ==="%crate)
    starts=[(m.start(),m.group(1)) for m in re.finditer(r'\n    (?:pub )?(?:async )?fn ([a-z_0-9]+)', src)]
    for m in re.finditer(r'"max_tokens": *([0-9_]+)', src):
        n=int(m.group(1).replace('_',''))
        fn=[s for s in starts if s[0]<m.start()][-1][1]
        s0=[s for s in starts if s[0]<m.start()][-1][0]
        nxt=[s for s in starts if s[0]>m.start()]
        body=src[s0:(nxt[0][0] if nxt else len(src))]
        site=re.search(r'llm_execute_at\("([a-z_0-9]+)"', body[m.start()-s0:])
        sizing=re.findall(r'fit_chunk_to_window\("[a-z_.]+", *[a-z_]+, *([0-9A-Za-z_+ ()]+), |first_batch_len[a-z_]*\([^;]*?, *([0-9A-Za-z_+ ()]+), |batches[a-z_]*\([^;]*?, *([0-9A-Za-z_+ ()]+), |reach_tokens[^;]*;|output_reserve[^;]*;|\.len\(\) *<= *[0-9_]+|take\([0-9]+\)', body)
        flat=[x for tup in sizing for x in tup if x] or [s for s in sizing if s and isinstance(s,str)]
        print("%-6d %-40s %-6d %s"%(src.count('\n',0,m.start())+1, site.group(1) if site else '?', n, (flat[:2] or ['(no window sizing found in the function)'])))
