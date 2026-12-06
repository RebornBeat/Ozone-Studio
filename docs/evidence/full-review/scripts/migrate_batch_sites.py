import re,glob,sys,json,math
APPLY = len(sys.argv)>1 and sys.argv[1]=='apply'
ROWS = {
 ('BCI','infer_brain_regions'): {"signal_id": 12, "brain_region": "Hippocampus"},
 ('BCI','classify_motor_imagery_epochs'): {"epoch_id": 12, "decoded_label": "Left", "probabilities": {"Left": 0.62, "Right": 0.21, "Foot": 0.09, "Rest": 0.08}},
 ('biology','compute_pathway_enrichment_llm'): {"pathway_id": "pathway:7", "enriched": "yes"},
 ('depth','classify_clusters_llm'): {"cluster_id": 12, "class_label": "Vegetation_High", "reasoning": "tall narrow cluster above ground with irregular top"},
 ('electromagnetic','classify_signals_llm'): {"signal_id": 12, "modulation": "QPSK", "protocol_hint": "LTE control channel"},
 ('electromagnetic','classify_emitters_llm'): {"emitter_id": 12, "emitter_class": "BaseStation"},
 ('geospatial','classify_region_types_llm'): {"region_id": 12, "region_type": "Residential"},
 ('haptic','classify_contact_events_llm'): {"event_id": 12, "contact_type": "Sliding", "reasoning": "tangential force rose while normal force stayed flat"},
 ('hyperspectral','identify_materials_from_signatures'): {"signature_id": 12, "identified_materials": ["Alunite", "Muscovite"], "identified_chemicals": ["KAl3(SO4)2(OH)6"], "material_class": "SilicateMinereal", "key_absorption_assignments": [{"wavelength_nm": 1400.0, "compound": "Water", "bond": "hydroxyl"}, {"wavelength_nm": 2200.0, "compound": "Al-OH", "bond": "hydroxyl"}]},
 ('network','classify_hosts_llm'): {"host_id": 12, "host_type": "DatabaseServer", "criticality": "High"},
 ('proteomics','infer_protein_functions'): {"protein_id": 12, "molecular_functions": ["ATP binding", "protein kinase activity", "phosphorylation"], "biological_processes": ["signal transduction", "cell cycle"], "subcellular_location": "Nucleus", "domain_class": "kinase"},
 ('proteomics','infer_ptm_effects'): {"ptm_id": 12, "functional_effect": "phosphorylation activates the kinase domain"},
 ('sound','identify_species_llm'): {"vocalization_id": 12, "common_name": "Little Brown Bat", "scientific_name": "Myotis lucifugus", "detection_note": "high steady frequency with a short duration matches echolocation calls"},
 ('sound','classify_call_types_llm'): {"vocalization_id": 12, "call_type": "Echolocation", "behavioral_context": "Foraging"},
 ('thermal','classify_hotspots_llm'): {"hotspot_id": 12, "classification": "ElectricalFault", "reasoning": "small very hot spot above a switch"},
 ('thermal','classify_material_zones_llm'): {"zone_id": 12, "inferred_material": "Metal", "reasoning": "fast cooling after the heat source left"},
 ('thermal','interpret_biological_signatures_llm'): {"signature_id": 12, "medical_note": "warm symmetrical pattern over the forehead, consistent with normal variation"},
}
def reply_tokens(key):
    t=len(json.dumps(ROWS[key],separators=(", ", ": ")))//4+1
    return t, int(math.ceil(t*1.5/8)*8)      # the shared estimator on the row, plus half as much again
FIT = re.compile(r'let fit = window_batch::first_batch_len\(&(\w+), [^,]+, (\d+) \+ 1024, \|v\| v\.to_string\(\)\);')
PARSED = re.compile(r'serde_json::from_str::<Vec<serde_json::Value>>\(&json_str\)\s*\.unwrap_or_default\(\)')
CAPPED = re.compile(r'self\.llm_zero_shot\(&prompt, \d+\)\.await')
def fn_bounds(src,pos):
    starts=[m.start() for m in re.finditer(r'\n[ ]*(?:pub )?(?:async )?fn [a-z_0-9]+', src[:pos])]
    s=starts[-1] if starts else 0
    m=re.search(r'\n[ ]*(?:pub )?(?:async )?fn [a-z_0-9]+', src[pos:])
    return s,(pos+m.start() if m else len(src))
done=[];skipped=[]
for f in sorted(glob.glob('assets/pipelines/modalities/*/main.rs')):
    src=open(f).read(); crate=f.split('/')[-2]; seen=set()
    while True:
        site=None
        for m in FIT.finditer(src):
            s,e=fn_bounds(src,m.start()); body=src[s:e]
            name=re.match(r'\s*(?:pub )?(?:async )?fn ([a-z_0-9]+)', body).group(1)
            if (crate,name) not in seen: site=(m,s,e,body,name); break
        if not site: break
        m,s,e,body,name=site; seen.add((crate,name)); key=(crate,name)
        if key not in ROWS: skipped.append((key,'no reply shape registered')); continue
        list_var,cap=m.group(1),m.group(2); ind=src[:m.start()].split('\n')[-1]
        sb=re.search(r'^[ ]*if fit < (\w+)\.len\(\) \{\n(.*?)\n[ ]*return out;\n[ ]*\}\n', body, re.M|re.S) or re.search(r'^[ ]*if fit < (\w+)\.len\(\) \{ (.*?return out;) \}\n', body, re.M|re.S)
        if not sb: skipped.append((key,'split block not recognised')); continue
        items=sb.group(1); calls=re.findall(r'Box::pin\(self\.(\w+)\((.*?)\)\)\.await', sb.group(0))
        if len(calls)!=2 or calls[0][0]!=name or calls[1][0]!=name: skipped.append((key,'recursion calls not recognised')); continue
        a1,a2=calls[0][1],calls[1][1]
        if '[..fit]' not in a1 or '[fit..]' not in a2: skipped.append((key,'split ranges not recognised')); continue
        pm=re.search(r'^[ ]*let prompt = format!\(r#"(.*?)"#,\n(.*?)\);\n', body, re.M|re.S)
        if not pm: skipped.append((key,'prompt statement not recognised')); continue
        text,args=pm.group(1),pm.group(2)
        last='serde_json::to_string_pretty(&%s).unwrap_or_default()'%list_var
        if not args.rstrip().endswith(last): skipped.append((key,'list argument not last')); continue
        others=args.rstrip()[:-len(last)].rstrip().rstrip(',')
        holes=[x.start() for x in re.finditer(r'(?<!\{)\{\}(?!\})', text)]
        if not holes: skipped.append((key,'no plain {} in the prompt')); continue
        h=holes[-1]; newtext=text[:h]+'{list_json}'+text[h+2:]
        caps=list(CAPPED.finditer(body)); parses=list(PARSED.finditer(body))
        if len(caps)!=1 or len(parses)!=1: skipped.append((key,'reply call %d / parse line %d not recognised'%(len(caps),len(parses)))); continue
        cap_call, old = caps[0].group(0), parses[0].group(0)
        t,r=reply_tokens(key)
        others_fmt=(',\n'+ind+'    '+others.replace(',\n',',\n'+ind+'    ')) if others else ''
        newfit = ('// one answer of the shape the prompt requests ({tok} tokens by the shared estimator on a representative row), plus half as much again\n'
                  '{ind}let reply_item_tokens: usize = {r};\n'
                  '{ind}// the prompt with no items in it is what each batch is charged for; the same text renders every batch\n'
                  '{ind}let render = |list_json: &str| format!(r#"{text}"#{others});\n'
                  '{ind}// the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent\n'
                  '{ind}let fit = window_batch::first_batch_len_with_reply(&{lv}, &render(""), reply_item_tokens, |v| v.to_string());').format(ind=ind,tok=t,r=r,text=newtext,others=others_fmt,lv=list_var)
        prompt_line = 'let prompt = render(&serde_json::to_string_pretty(&{lv}).unwrap_or_default());'.format(lv=list_var)
        parse = ('(match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {{\n'
                 '{ind}    // an answer for this batch: it parses and names something\n'
                 '{ind}    Ok(rows) if !rows.is_empty() || {it}.len() == 1 => rows,\n'
                 '{ind}    // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site\'s name and the batch is\n'
                 '{ind}    // split and asked again, down to one item — never an empty answer for many items\n'
                 '{ind}    _ if {it}.len() > 1 => {{\n'
                 '{ind}        let mid = {it}.len() / 2;\n'
                 '{ind}        let mut both = Box::pin(self.{fn}({a1})).await;\n'
                 '{ind}        both.extend(Box::pin(self.{fn}({a2})).await);\n'
                 '{ind}        return both;\n'
                 '{ind}    }}\n'
                 '{ind}    _ => Vec::new(),\n'
                 '{ind}}})').format(ind=ind,it=items,fn=name,a1=a1.replace('[..fit]','[..mid]'),a2=a2.replace('[fit..]','[mid..]'))
        nb=body.replace(m.group(0), newfit, 1).replace(pm.group(0), prompt_line+'\n', 1)
        nb=nb.replace(cap_call, 'self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(%s.len(), reply_item_tokens)).await'%list_var, 1).replace(old, parse, 1)
        done.append((crate,name,t,r))
        if APPLY: src=src[:s]+nb+src[e:]
    if APPLY: open(f,'w').write(src)
for d in done: print("migrated %-15s %-38s row %3d tokens -> reply_item %3d%s"%(d[0],d[1],d[2],d[3],'  [applied]' if APPLY else ''))
for s_ in skipped: print("SKIPPED   %-15s %-38s %s"%(s_[0][0],s_[0][1],s_[1]))
print("migrated:",len(done),"skipped:",len(skipped))
