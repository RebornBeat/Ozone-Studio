import re,sys,collections
src=open(sys.argv[1]).read()
reg=src.split('### 7.2 Register by crate')[1].split('### 7.3 Progress ledger')[0]
rows=[];bad=[]
for ln in reg.split('\n'):
    if not ln.startswith('| '): continue
    cells=[c.strip() for c in ln.strip().strip('|').split('|')]
    if len(cells)!=6 or cells[0] in('pipeline','---'): 
        if set(cells[0])!={'-'}: bad.append((len(cells),ln[:70]))
        continue
    rows.append(cells)
lab=collections.Counter(); build=collections.Counter(); bypipe=collections.Counter()
for p,a,l,li,w,b in rows:
    first=re.split(r'[ /+(]',l.strip('*'))[0]
    lab[first]+=1; build[b]+=1; bypipe[p]+=1
print("rows:",len(rows)); print("by first label:",dict(lab)); print("by build column:",dict(build))
print("malformed rows:",bad)
print("pipelines with rows:",len(bypipe),dict(bypipe))
