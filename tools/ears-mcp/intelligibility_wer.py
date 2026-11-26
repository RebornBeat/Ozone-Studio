import sys,json,re,os,glob,subprocess
from pywhispercpp.model import Model
m=Model(os.path.expanduser("~/ozone-models/whisper/ggml-base.en.bin"),print_progress=False,n_threads=3)
def norm(s): return re.sub(r"[^a-z0-9' ]"," ",s.lower()).split()
def wer(ref,hyp):
    r,h=norm(ref),norm(hyp); d=list(range(len(h)+1))
    for i in range(1,len(r)+1):
        p=d[:]; d[0]=i
        for j in range(1,len(h)+1): d[j]=min(p[j]+1,d[j-1]+1,p[j-1]+(r[i-1]!=h[j-1]))
    return d[len(h)],len(r)
def tr(path):
    wav="/tmp/claude-1000/narr/_w.wav"
    subprocess.run(["ffmpeg","-y","-loglevel","error","-i",path,"-ac","1","-ar","16000",wav],check=True)
    return " ".join(s.text for s in m.transcribe(wav))
def score(items):
    e=n=0; rows=[]
    for path,ref in items:
        hyp=tr(path); a,b=wer(ref,hyp); e+=a; n+=b; rows.append((os.path.basename(path),a,b,hyp.strip()[:70]))
    return e,n,rows
if __name__=="__main__":
    ref=json.load(open(os.path.expanduser("~/ozone-data/voicebox/reference/reference_measures.json")))["sentences"]
    D=os.path.expanduser("~/ozone-data/voicebox/reference")
    out={}
    for r in ("engine","piper"):
        e,n,rows=score([(f"{D}/{r}_{i+1:02d}.wav",ref[i]) for i in range(10)]); out[r]={"errors":e,"words":n,"wer":round(e/n,3),"rows":rows}
        print(r,"WER",round(e/n,3),e,"/",n,flush=True)
        for x in rows[:4]: print("   ",x)
    # real control: LibriSpeech with transcripts
    R=os.path.expanduser("~/ozone-data/real/librispeech_dev_clean/LibriSpeech/dev-clean")
    items=[]
    # 2026-11-26: EVERY speaker, chapter and utterance of the split (the first-10-speakers / first-utterance sample was a cap); whole utterances are transcribed
    for spk in sorted(os.listdir(R),key=int):
        for ch in sorted(os.listdir(f"{R}/{spk}")):
            for tf in glob.glob(f"{R}/{spk}/{ch}/*.trans.txt"):
                for line in open(tf):
                    fid,txt=line.rstrip("\n").split(" ",1); items.append((f"{R}/{spk}/{ch}/{fid}.flac",txt))
    e,n,rows=score(items); out["real_librispeech"]={"errors":e,"words":n,"wer":round(e/n,3)}
    print("real LibriSpeech (every utterance,",len(items),"items) WER",round(e/n,3),e,"/",n)
    json.dump(out,open("/tmp/claude-1000/narr/wer_ref.json","w"),indent=1)
