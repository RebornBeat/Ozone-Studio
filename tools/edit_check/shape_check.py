#!/usr/bin/env python3
"""MECHANICAL SHAPE CHECK for edits that have not been compiled (2026-12-02). NOT a type checker: it runs rustfmt (colour off) on every changed file and finds common breakages by reading source text, comparing with a base commit:
(1) a struct that gained a field while a constructor (named or `Self {}`) does not set it and has no `..`; (2) an enum that gained a variant while a `match` with no catch-all does not
cover it; (3) a function (uniquely named in its crate) called with a different number of arguments. A clean run means only that none of these was FOUND.
Usage: shape_check.py [--base <commit>] [--root <dir>]   (read-only; exit 1 when there are findings)"""
import sys as _sys
_args=dict(zip(_sys.argv[1::2],_sys.argv[2::2]))
import re,subprocess,glob,os
import os as _os
BASE=_args.get('--base','1f1dea0d140cb77336bbfd5347e1433430924044')
_os.chdir(_args.get('--root','.'))
def sh(a): return subprocess.run(a,capture_output=True,text=True).stdout
def strip(s):
    # blank out comments, strings and chars, keeping offsets
    out=list(s); i=0; n=len(s)
    def blank(a,b):
        for k in range(a,b):
            if out[k]!='\n': out[k]=' '
    while i<n:
        c=s[i]
        if s.startswith('//',i):
            j=s.find('\n',i); j=n if j<0 else j; blank(i,j); i=j; continue
        if s.startswith('/*',i):
            j=s.find('*/',i+2); j=n if j<0 else j+2; blank(i,j); i=j; continue
        m=re.compile(r'b?r(#*)"').match(s,i)
        if m and (i==0 or not (s[i-1].isalnum() or s[i-1]=='_')):
            end='"'+m.group(1); j=s.find(end,m.end()); j=n if j<0 else j+len(end); blank(m.end(),j-len(end)); i=j; continue
        if c=='"':
            j=i+1
            while j<n and s[j]!='"':
                j+=2 if s[j]=='\\' else 1
            blank(i+1,min(j,n)); i=j+1; continue
        if c=="'":
            m=re.compile(r"'(\\.[^']*|[^\\'])'").match(s,i)
            if m: blank(i+1,m.end()-1); i=m.end(); continue
        i+=1
    return ''.join(out)
def block(s,open_idx):
    d=0
    for k in range(open_idx,len(s)):
        if s[k]=='{': d+=1
        elif s[k]=='}':
            d-=1
            if d==0: return k
    return len(s)
def defs(s):
    st,en={},{}
    for m in re.finditer(r'\b(struct|enum)\s+([A-Z]\w*)\s*(?:<[^>{]*>)?\s*\{',s):
        o=s.index('{',m.start()); c=block(s,o); body=s[o+1:c]
        # top-level items only
        items=[];depth=0;cur=''
        for ch in body:
            if ch in '{([<': depth+=1
            elif ch in '})]>': depth-=1
            if ch==',' and depth<=0: items.append(cur);cur=''
            else: cur+=ch
        items.append(cur)
        names=[]
        for it in items:
            it=re.sub(r'#\[[^\]]*(\[[^\]]*\])?[^\]]*\]','',it).strip()
            if not it: continue
            if m.group(1)=='struct':
                mm=re.match(r'(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:',it)
            else:
                mm=re.match(r'([A-Z]\w*)',it)
            if mm: names.append(mm.group(1))
        (st if m.group(1)=='struct' else en)[m.group(2)]=names
    return st,en
changed=sorted({f for f in sh(['git','diff','--name-only',BASE,'--','*.rs']).split()+sh(['git','ls-files','--others','--exclude-standard','--','*.rs']).split() if os.path.exists(f)})
def unit(f):
    if f.startswith('assets/pipelines/modalities/') or f.startswith('assets/pipelines/general/'): return '/'.join(f.split('/')[:4])
    if f.startswith('assets/pipelines/shared') or f.startswith('shared/'): return 'shared'
    return 'host'
allfiles=sorted({f for f in sh(['git','ls-files','*.rs']).split()+sh(['git','ls-files','--others','--exclude-standard','--','*.rs']).split() if os.path.exists(f)})
code={f:strip(open(f,errors='ignore').read()) for f in allfiles}
added_f,added_v={},{}
for f in changed:
    old=sh(['git','show',f'{BASE}:{f}'])
    if not old: continue
    os_,oe=defs(strip(old)); ns,ne=defs(code[f])
    for k,v in ns.items():
        if k in os_:
            a=[x for x in v if x not in os_[k]]
            if a: added_f[(unit(f),k)]=(a,v)
    for k,v in ne.items():
        if k in oe:
            a=[x for x in v if x not in oe[k]]
            if a: added_v[(unit(f),k)]=(a,v)
print('structs with added fields:',len(added_f),'| enums with added variants:',len(added_v))
bad=0
def scope(u): 
    return [f for f in allfiles if unit(f)==u] if u!='shared' else allfiles
for (u,name),(new,allf) in added_f.items():
    for f in scope(u):
        s=code[f]
        # a variant DEFINITION inside an `enum` body may share a struct's name; it is not a struct literal
        enum_bodies=[(m.end()-1,block(s,m.end()-1)) for m in re.finditer(r'\benum\s+\w+[^{;]*\{',s)]
        for m in re.finditer(r'(?<![\w:])(?:\w+::)?'+name+r'\s*\{',s):
            if any(a<m.start()<b for a,b in enum_bodies): continue
            pre=s[max(0,m.start()-30):m.start()]
            if re.search(r'(struct|enum|impl|for|trait|->|dyn)\s*(\w+::)?$',pre): continue
            o=s.index('{',m.start()); c=block(s,o); body=s[o+1:c]
            # depth-0 text of the literal
            d=0;top=''
            for ch in body:
                if ch in '{([': d+=1
                if d==0: top+=ch
                if ch in '})]': d-=1
            if '..' in top: continue
            # patterns (match arms / let) are fine
            after=s[c+1:c+40].lstrip()
            if after.startswith('=>') or after.startswith('=') and not after.startswith('=='): continue
            fields=set(re.findall(r'(?:^|,)\s*(\w+)\s*(?=:|,|$)',top))
            if not (fields & set(allf)): continue
            miss=[x for x in new if x not in fields]
            if miss:
                bad+=1; print(f'MISSING FIELD {f}:{s.count(chr(10),0,m.start())+1} {name} -> {miss}')
for (u,name),(new,allv) in added_v.items():
    for f in scope(u):
        s=code[f]
        for m in re.finditer(r'\bmatch\b[^{;]*\{',s):
            o=m.end()-1; c=block(s,o); body=s[o+1:c]
            d=0;top=''
            for ch in body:
                if ch in '{([': d+=1
                if d==0: top+=ch
                if ch in '})]': d-=1
            arms=re.findall(r'(?:^|,|\}|\)|\])\s*\|?\s*'+name+r'::(\w+)',top)
            if len(set(arms))<2: continue
            if re.search(r'(?:^|,|\}|\)|\])\s*(_|[a-z]\w*)\s*(if\b[^=]*)?=>',top): continue
            covered=set(re.findall(name+r'::(\w+)',top))
            miss=[x for x in allv if x not in covered]
            if miss and any(x in new for x in miss):
                bad+=1; print(f'NON-EXHAUSTIVE {f}:{s.count(chr(10),0,m.start())+1} {name} missing {miss[:6]}')
# Self { .. } literals inside `impl <Name>` blocks
for (u,name),(new,allf) in added_f.items():
    for f in scope(u):
        s=code[f]
        for im in re.finditer(r'\bimpl\b[^{;]*?\b'+name+r'\s*\{',s):
            o=im.end()-1; c=block(s,o)
            for m in re.finditer(r'(?<![\w:>])Self\s*\{',s[o:c]):
                a=o+m.end()-1
                if re.search(r'->\s*$',s[max(0,o+m.start()-6):o+m.start()]): continue
                b=block(s,a); body=s[a+1:b]
                d=0;top=''
                for ch in body:
                    if ch in '{([': d+=1
                    if d==0: top+=ch
                    if ch in '})]': d-=1
                if '..' in top: continue
                fields=set(re.findall(r'(?:^|,)\s*(\w+)\s*(?=:|,|$)',top))
                if not (fields & set(allf)): continue
                miss=[x for x in new if x not in fields]
                if miss: bad+=1; print(f'MISSING FIELD (Self) {f}:{s.count(chr(10),0,a)+1} {name} -> {miss}')
# ARITY
def top_split(a):
    d=0;cur='';out=[];bar=False
    for k,ch in enumerate(a):
        if ch in '([{<' : d+=1
        elif ch in ')]}' or (ch=='>' and a[k-1:k] not in ('-','=')): d-=1
        if ch=='|' and d==0: bar=not bar
        if ch==',' and d==0 and not bar: out.append(cur);cur=''
        else: cur+=ch
    out.append(cur)
    return [x for x in out if x.strip()]
def paren(s,i):
    d=0
    for k in range(i,len(s)):
        if s[k]=='(': d+=1
        elif s[k]==')':
            d-=1
            if d==0: return k
    return len(s)
def call_args(a):
    # commas inside generics only matter for turbofish; comparison operators must not change depth
    d=0;n=0;cur=False;bar=False;tf=0
    for k,ch in enumerate(a):
        if ch in '([{': d+=1
        elif ch in ')]}': d-=1
        elif ch=='<' and (a[k-2:k]=='::' or tf>0): d+=1; tf+=1
        elif ch=='>' and tf>0 and a[k-1:k] not in ('-','='): d-=1; tf-=1
        if ch=='|' and d==0: bar=not bar
        if ch==',' and d==0 and not bar:
            if cur: n+=1
            cur=False
        elif not ch.isspace(): cur=True
    return n+(1 if cur else 0)
fnre=re.compile(r'\bfn\s+(\w+)\s*(?:<(?:[^<>]|<(?:[^<>]|<[^<>]*>)*>)*>)?\s*\(')
units={}
for f in allfiles: units.setdefault(unit(f),[]).append(f)
sigs={}
for u,fs in units.items():
    for f in fs:
        s=code[f]
        for m in fnre.finditer(s):
            o=m.end()-1; ps=top_split(s[o+1:paren(s,o)])
            has_self=bool(ps) and re.match(r"\s*(&\s*('\w+\s+)?)?(mut\s+)?self\b",ps[0]) is not None
            sigs.setdefault((u,m.group(1)),set()).add((len(ps)-(1 if has_self else 0),has_self))
COMMON={'new','default','from','parse','read','get','set','run','main','fmt','execute','load','save','len','push','insert','contains','join','take','map','filter','next','find','split','lines','iter','add','write','open','close','start','stop','send','call','build','apply','update','remove','clear','min','max','count','last','first','value','name','text','path','id','key','all','any','one','flow','error','node','edge'}
checked=0
for u,name in sorted({(unit(f),m.group(1)) for f in changed for m in fnre.finditer(code[f])}):
    v=sigs.get((u,name),set())
    if len(v)!=1 or name in COMMON: continue
    n,has_self=next(iter(v))
    for f in units[u]:
        s=code[f]
        for m in re.finditer(r'(?<![\w])'+name+r'\s*(?:::<[^()]*>)?\(',s):
            before=s[max(0,m.start()-6):m.start()]
            if re.search(r'\bfn\s+$',before): continue
            if re.search(r'\blet\s+(mut\s+)?'+name+r'\s*=',s): continue   # a local closure shadows the name in this file
            if re.search(r'(tokio|std|time|chrono)::(\w+::)*$',s[max(0,m.start()-40):m.start()]): continue   # an external function of the same name
            method=before.endswith('.')
            if method and not has_self: continue
            if not method and has_self and not before.endswith('::'): continue
            o=s.index('(',m.start()); got=call_args(s[o+1:paren(s,o)])
            if has_self and not method: got-=1
            checked+=1
            if got!=n: bad+=1; print(f'ARITY {f}:{s.count(chr(10),0,m.start())+1} {name} expects {n}, got {got}')
print('calls checked:',checked)
# MODULES AND CRATES: per pipeline crate, every `name::` path root must be a declared `mod`, a `use`d name, a Cargo dependency, a std root, or a type / variable
import tomllib
declared_everywhere={m.group(1) for s in code.values() for m in re.finditer(r'\bmod\s+(\w+)\b',s)}
dep_names=set()
for u,fs in units.items():
    if not u.startswith('assets/pipelines/'): continue
    manifest=_os.path.join(u,'Cargo.toml')
    if not _os.path.exists(manifest): continue
    with open(manifest,'rb') as fh: toml=tomllib.load(fh)
    deps={k.replace('-','_') for k in toml.get('dependencies',{})}
    dep_names|=deps
    # files that make up the crate: its own sources plus every #[path] include
    own=[f for f in fs]
    seen=set(own); todo=list(own); mods=set()
    while todo:
        f=todo.pop(); raw=open(f,errors='ignore').read()
        mods|={m.group(1) for m in re.finditer(r'\bmod\s+(\w+)\b',code.get(f,''))}
        for m in re.finditer(r'^[ \t]*#\[path\s*=\s*"([^"]+)"\]',raw,re.M):   # at line start: a `//!` usage note is not an include
            q=_os.path.normpath(_os.path.join(_os.path.dirname(f),m.group(1)))
            if q in code and q not in seen: seen.add(q); todo.append(q)
            elif not _os.path.exists(q): bad+=1; print(f'MISSING FILE {f}: #[path = "{m.group(1)}"]')
    def nested_crate(f):   # a file under its own Cargo.toml below the unit (uidocument/py) belongs to that crate, not this one
        d=_os.path.dirname(f)
        while d.startswith(u+'/'):
            if _os.path.exists(_os.path.join(d,'Cargo.toml')): return True
            d=_os.path.dirname(d)
        return False
    for f in seen:
        if nested_crate(f): continue
        s=code[f]
        std_roots=('std','core','alloc','crate','self','super','Self')
        # names brought into scope by `use` (the leaf or its alias) may later start a path; the ROOT of a `use` must itself exist
        used=set()
        for m in re.finditer(r'\buse\s+([^;]+);',s):
            tree=m.group(1)
            used|=set(re.findall(r'(\w+)\s*(?=,|\}|$)',tree))
            used|=set(re.findall(r'\bas\s+(\w+)',tree))
            root=re.match(r'\s*(?:::)?([a-z_]\w*)',tree)
            if not root: continue
            r=root.group(1)
            if r=='crate':
                c=re.match(r'\s*crate::([a-z_]\w*)',tree)
                if c and c.group(1) in declared_everywhere and c.group(1) not in mods:
                    bad+=1; print(f'UNDECLARED {f}:{s.count(chr(10),0,m.start())+1} `use crate::{c.group(1)}` but crate {u} declares no such mod')
            elif r not in std_roots and r not in mods and r not in deps:
                bad+=1; print(f'UNDECLARED {f}:{s.count(chr(10),0,m.start())+1} `use {r}::` in crate {u} (no mod or dependency)')
                mods.add(r)
        for m in re.finditer(r'(?<![\w:.])([a-z_]\w*)::',s):
            r=m.group(1)
            if r in std_roots or r in mods or r in deps or r in used: continue
            if re.search(r'\b(let|for|fn)\s+(mut\s+)?'+r+r'\b|\b'+r+r'\s*:\s*[^:]',s): continue
            if r in ('str','u8','u16','u32','u64','u128','usize','i8','i16','i32','i64','isize','f32','f64','char','bool'): continue
            # only flag names that are a module or an external crate SOMEWHERE in the repository (otherwise it is likely a local path we cannot judge)
            if r in declared_everywhere or r in ('reqwest','chrono','tokio','serde','serde_json','regex','quote','syn','proc_macro2','anyhow','tracing','async_trait'):
                bad+=1; print(f'UNDECLARED {f}:{s.count(chr(10),0,m.start())+1} `{r}::` in crate {u} (no mod, use or dependency)')
                mods.add(r)
# SYNTAX: every changed Rust file must parse AND format cleanly (colour off — a coloured `error[internal]` once slipped past a `^error` grep, 2026-12-02)
import subprocess as _sp
for f in changed:
    r=_sp.run(['rustfmt','--color','never','--edition','2021','--emit','stdout',f],capture_output=True,text=True,errors='replace')
    msg=[l for l in r.stderr.split('\n') if l.startswith('error')]
    if r.returncode!=0 or msg:
        bad+=1; print(f'SYNTAX {f}: {msg[0] if msg else "rustfmt exit "+str(r.returncode)}')
print('files syntax-checked:',len(changed))
print('findings:',bad)
_sys.exit(1 if bad else 0)
