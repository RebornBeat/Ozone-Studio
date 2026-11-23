import sys,json,os,subprocess,base64
sys.path.insert(0,"/tmp/claude-1000/narr")
import numpy as np
from mcd import mcd
from wer import score
ref=json.load(open(os.path.expanduser("~/ozone-data/voicebox/reference/reference_measures.json")))["sentences"]
R=os.path.expanduser("~/ozone-data/voicebox/reference")
BIN="/home/rebornbeat/Projects/Ozone-Studio/target/pipelines/release/voice_ablate"
D="/tmp/claude-1000/narr/abl2"; os.makedirs(D,exist_ok=True)
base={"breathiness":0.08,"brightness":0.5,"f0_hz":130.0,"intensity":0.8,"intonation":1.0,"rate":1.0,"roughness":0.04,"tract":1.0,"whisper":0.0}
def render(text,out,abl,P):
    r=subprocess.run([BIN,"--input",json.dumps({"action":"Speak","text":text,"voice":"avb","speed":1.0,"play_locally":False,"profile_params":P})],capture_output=True,text=True,env=dict(os.environ,OZONE_ABL=abl),timeout=300)
    open(out,"wb").write(base64.b64decode(json.loads(r.stdout.strip().splitlines()[-1])["audio_base64"]))
res={}
for name,abl,over in [("all_b0.5","all",{}),("all_b0.8","all",{"brightness":0.8}),("all_b1.0","all",{"brightness":1.0}),("all_b1.0_i1.6","all",{"brightness":1.0,"intonation":1.6}),("none_b1.0","",{"brightness":1.0})]:
    P=dict(base); P.update(over); items=[]; v=[]
    for i,t in enumerate(ref):
        w=f"{D}/{name}_{i+1:02d}.wav"; render(t,w,abl,P); items.append((w,t)); v.append(mcd(w,f"{R}/piper_{i+1:02d}.wav"))
    e,n,rows=score(items); res[name]={"mcd":round(float(np.mean(v)),1),"wer":round(e/n,3),"s1":rows[0][3]}; print(name,res[name],flush=True)
json.dump(res,open(f"{D}/res.json","w"),indent=1)
