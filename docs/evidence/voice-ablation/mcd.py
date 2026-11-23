import numpy as np,wave,glob,os,subprocess,json
def load(p):
    subprocess.run(["ffmpeg","-y","-loglevel","error","-i",p,"-ac","1","-ar","16000","/tmp/claude-1000/narr/_m.wav"],check=True)
    w=wave.open("/tmp/claude-1000/narr/_m.wav"); x=np.frombuffer(w.readframes(w.getnframes()),dtype="<i2").astype(float)/32768; return x
def mel_fb(n=40,nfft=512,sr=16000):
    f=lambda m:700*(10**(m/2595)-1); m=lambda h:2595*np.log10(1+h/700)
    pts=f(np.linspace(m(60),m(7600),n+2)); bins=np.floor((nfft+1)*pts/sr).astype(int); fb=np.zeros((n,nfft//2+1))
    for i in range(n):
        a,b,c=bins[i],bins[i+1],bins[i+2]
        for k in range(a,b): fb[i,k]=(k-a)/max(1,b-a)
        for k in range(b,c): fb[i,k]=(c-k)/max(1,c-b)
    return fb
FB=mel_fb()
def mcep(x):
    x=np.append(x[0],x[1:]-0.97*x[:-1]); n=400; h=160
    fr=np.array([x[i:i+n]*np.hanning(n) for i in range(0,len(x)-n,h)])
    S=np.abs(np.fft.rfft(fr,512))**2; L=np.log(S@FB.T+1e-10)
    N=L.shape[1]; k=np.arange(N); D=np.cos(np.pi*np.outer(np.arange(1,14),(k+0.5))/N)
    c=L@D.T
    # drop low-energy frames (silence)
    e=L.mean(axis=1); keep=e>np.percentile(e,25); return c[keep]
def dtw(a,b):
    n,m=len(a),len(b); C=np.sqrt(((a[:,None,:]-b[None,:,:])**2).sum(-1)); D=np.full((n+1,m+1),np.inf); D[0,0]=0
    for i in range(1,n+1):
        for j in range(1,m+1): D[i,j]=C[i-1,j-1]+min(D[i-1,j],D[i,j-1],D[i-1,j-1])
    return D[n,m]/(n+m)
def mcd(a,b): return dtw(mcep(load(a)),mcep(load(b)))*(10/np.log(10))*np.sqrt(2)
if __name__=="__main__":
    D="/tmp/claude-1000/narr/abl"; R=os.path.expanduser("~/ozone-data/voicebox/reference")
    out={}
    for name in ["none","vot","locus","vot_locus","poles","nasal","fric","vot_locus_fric","all"]:
        v=[mcd(f"{D}/{name}_{i:02d}.wav",f"{R}/piper_{i:02d}.wav") for i in range(1,11)]; out[name]=round(float(np.mean(v)),3); print(name,out[name],flush=True)
    # reference points: piper vs real-ish? piper vs piper(other sentence) and engine default vs piper for scale
    json.dump(out,open(f"{D}/mcd.json","w"),indent=1)
