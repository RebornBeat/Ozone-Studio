#!/usr/bin/env python3
"""Wire judged fills for `Unknown` type fields into a modality crate's create_graph (2026-12-16).

Doctrine (master prompt 2.3): an empty value is read, computed or JUDGED; "not stated" is the last step, not the first. For every enum that defaults to `Unknown` and is the type of
a struct field in a record list of the analysis passed to `create_graph`, this inserts, at the top of create_graph and only when judging is asked:

    judge::fill_unknown_field("<crate>:<field>", &mut analysis.<list>, "<field>", &[declared variants], |p| model_call::ask("<crate>", "<field>", p, 20)).await;

Nothing is guessed: the pick must be on the declared list and survives the strength-N vote, else the record stays Unknown and a row goes to the review store.
It reports every Unknown-default enum it could NOT place (no direct list of records on the analysis struct): those need a hand-written site.

usage: wire_unknown_fills.py <crate dir>            (dry run: prints the plan)
       wire_unknown_fills.py <crate dir> --apply    (edits main.rs)
Run `rustfmt --check --edition 2021 <crate>/main.rs` afterwards (parse only)."""
import re, sys, os

# FACTS, not judgements: an identity or looked-up value (an IUCN status, a PDB experimental method, a device model, a trust policy, a business criticality, a port's protocol, a road class in the source's own tags...) is READ from the source, COMPUTED
# from measurement, or looked up in a reference; a judge voting on a model's own pick would only rubber-stamp a possible fabrication. These stay Unknown (said so) until a reader / reference fills them.
FACT_FIELDS = {"conservation_status", "structure_method", "oligomerization_state", "trust_level", "criticality", "health_status", "application_protocol", "encapsulation", "road_class", "taxonomic_group", "sensor_model"}
SKIP_ENUMS = {"ProvisionalStatus", "EdgeProvenance", "ChangeType", "ChangeType3D", "GeoChangeType", "TactileFileFormat"}

def blocks(t, kind):
    for m in re.finditer(r'pub %s (\w+)\s*\{' % kind, t):
        d, j = 0, m.end() - 1
        while True:
            if t[j] == '{': d += 1
            elif t[j] == '}':
                d -= 1
                if d == 0: break
            j += 1
        yield m.group(1), t[m.end():j]

def main():
    crate = sys.argv[1].rstrip('/'); apply = '--apply' in sys.argv
    path = os.path.join(crate, 'main.rs'); t = open(path).read(); name = os.path.basename(crate)
    enums = {}
    for n, body in blocks(t, 'enum'):
        if n in SKIP_ENUMS or n.endswith('Action') or not re.search(r'#\[default\]\s*Unknown\b', body): continue
        body_nc = re.sub(r'//[^\n]*', '', body)
        vs = [v for v in re.findall(r'(?:^|[,{\s])([A-Z]\w*)(\s*\()?', body_nc) if True]
        variants = []
        for m in re.finditer(r'(?:^|[,\s{])([A-Z]\w*)(\s*\()?', body_nc):
            v, tup = m.group(1), m.group(2)
            if tup or v in ('Unknown', 'Custom') or v in variants: continue
            variants.append(v)
        enums[n] = variants
    structs = {n: body for n, body in blocks(t, 'struct')}
    fname = next((a.split('=',1)[1] for a in sys.argv if a.startswith('--fn=')), 'create_graph')
    sig = re.search(r'(async )?fn %s\s*\(([^)]*)\)' % fname, t)
    if not sig: print('no create_graph'); return
    am = re.search(r'(mut )?analysis\s*:\s*(\w+)', sig.group(2)); fl = re.search(r'(\w+)\s*:\s*bool', sig.group(2))
    if not am: print('create_graph takes no `analysis: T`'); return
    T = am.group(2); flag = fl.group(1) if fl else None
    tbody = structs.get(T, '')
    lists = dict((re.sub(r'^.*Vec<(\w+)>.*$', r'\1', m.group(0)), m.group(1)) for m in re.finditer(r'pub (\w+):\s*Vec<\w+>', tbody))
    lists = {}
    for m in re.finditer(r'pub (\w+):\s*Vec<(\w+)>', tbody): lists.setdefault(m.group(2), (m.group(1), 'vec'))
    for m in re.finditer(r'pub (\w+):\s*Option<(\w+)>', tbody): lists.setdefault(m.group(2), (m.group(1), 'opt'))
    for m in re.finditer(r'pub (\w+):\s*([A-Z]\w+)\s*,', tbody):
        if m.group(2) in structs: lists.setdefault(m.group(2), (m.group(1), 'one'))
    plan, unplaced = [], []
    for e, variants in enums.items():
        placed = False
        for s, sb in structs.items():
            for fm in re.finditer(r'pub (\w+):\s*%s\b(?!\s*<)' % e, sb):
                if fm.group(1) in FACT_FIELDS: continue
                if s in lists:
                    plan.append((lists[s], fm.group(1), e, variants, s)); placed = True
        if not placed: unplaced.append(e)
    has_judge = bool(re.search(r'^mod judge\b', t, re.M))
    via_model_call = bool(re.search(r'^mod model_call\b', t, re.M))
    via_executor = bool(re.search(r'executor\s*:\s*&\s*PipelineExecutor', sig.group(2))) and bool(re.search(r'async fn llm_zero_shot\(&self, prompt: &str, max_tokens: usize\) -> Result<String, String>', t))
    how = 'model_call' if via_model_call else ('executor' if via_executor else None)
    has_model_call = has_judge and how is not None
    print(f'{name}: analysis={T} flag={flag} judge={has_judge} ask-via={how}; {len(plan)} fills, {len(unplaced)} unplaced')
    for l, f, e, v, s in plan: print(f'  fill  {T}.{l[0]} ({l[1]})[{s}].{f}: {e} ({len(v)} variants)')
    for e in unplaced: print(f'  UNPLACED {e}')
    if not apply: return
    if not (has_model_call and flag): print('cannot apply: needs mod judge, a way to ask (mod model_call or an executor with llm_zero_shot) and a judge flag parameter'); return
    existing = 'tools/wire_unknown_fills.py' in t
    lines = []
    for l, f, e, v, s in plan:
        vs = ', '.join('"%s"' % x for x in v)
        ask = f'model_call::ask("{name}", "{f}", p, 20)' if via_model_call else 'executor.llm_zero_shot(&p, 20)'
        target = {'vec': f'&mut analysis.{l[0]}', 'opt': None, 'one': f'std::slice::from_mut(&mut analysis.{l[0]})'}[l[1]]
        call = f'judge::fill_unknown_field("{name}:{f}_fill", {{T}}, "{f}", &[{vs}], |p: String| async move {{ {ask}.await }}).await'
        if l[1] == 'opt': line = '        if let Some(r) = analysis.%s.as_mut() { let _ = %s; }' % (l[0], call.replace('{T}', 'std::slice::from_mut(r)'))
        else: line = '        let _ = ' + call.replace('{T}', target) + ';'
        if f'"{name}:{f}_fill"' in t and f'analysis.{l[0]}' in t: continue
        lines.append(line)
    if existing:
        if not lines: print('nothing new to add'); return
        i = t.index('tools/wire_unknown_fills.py'); j = t.index('    if %s {\n' % flag, i) + len('    if %s {\n' % flag)
        t = t[:j] + '\n'.join(lines) + '\n' + t[j:]; open(path, 'w').write(t); print('added', len(lines)); return
    block = ('    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record\'s stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).\n'
             '    let mut analysis = analysis;\n    if %s {\n%s\n    }\n' % (flag, '\n'.join(lines)))
    # insert after the signature's opening brace
    start = sig.end(); brace = t.index('{', start)
    t = t[:brace + 1] + '\n' + block + t[brace + 1:]
    open(path, 'w').write(t); print('applied')

main()
