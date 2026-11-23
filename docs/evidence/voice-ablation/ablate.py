import sys,json,os,subprocess,base64
sys.path.insert(0,"/tmp/claude-1000/narr")
from wer import score
ref=json.load(open(os.path.expanduser("~/ozone-data/voicebox/reference/reference_measures.json")))["sentences"]
BIN="/home/rebornbeat/Projects/Ozone-Studio/target/pipelines/release/voice_ablate"
P={"breathiness":0.08,"brightness":0.5,"f0_hz":130.0,"intensity":0.8,"intonation":1.0,"rate":1.0,"roughness":0.04,"tract":1.0,"whisper":0.0}
D="/tmp/claude-1000/narr/abl"; os.makedirs(D,exist_ok=True)
def render(text,out,abl):
    env=dict(os.environ,OZONE_ABL=abl)
    r=subprocess.run([BIN,"--input",json.dumps({"action":"Speak","text":text,"voice":"avb","speed":1.0,"play_locally":False,"profile_params":P})],capture_output=True,text=True,env=env,timeout=300)
    j=json.loads(r.stdout.strip().splitlines()[-1]); open(out,"wb").write(base64.b64decode(j["audio_base64"]))
res={}
for name,abl in [("none",""),("vot","vot"),("locus","locus"),("vot+locus","vot,locus"),("poles","poles"),("nasal","nasal"),("fric","fric"),("vot+locus+fric","vot,locus,fric"),("all","all")]:
    items=[]
    for i,t in enumerate(ref):
        w=f"{D}/{name.replace('+','_')}_{i+1:02d}.wav"; render(t,w,abl); items.append((w,t))
    e,n,rows=score(items); res[name]={"wer":round(e/n,3),"sample":rows[0][3],"s3":rows[2][3]}
    print(name,round(e/n,3),"|",rows[0][3],"|",rows[2][3],flush=True)
json.dump(res,open(f"{D}/ablation.json","w"),indent=1)
