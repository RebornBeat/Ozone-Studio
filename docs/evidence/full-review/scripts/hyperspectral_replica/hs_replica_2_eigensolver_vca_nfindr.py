import math
def gj(a):
    n=len(a); sc=max(abs(v) for r in a for v in r)
    if sc==0: return None
    tol=1e-12*sc; m=[list(r)+[1.0 if i==j else 0.0 for j in range(n)] for i,r in enumerate(a)]
    for c in range(n):
        p=max(range(c,n),key=lambda x:abs(m[x][c]))
        if abs(m[p][c])<tol: return None
        m[c],m[p]=m[p],m[c]; d=m[c][c]; m[c]=[v/d for v in m[c]]
        for i in range(n):
            if i!=c:
                f=m[i][c]
                if f!=0: m[i]=[v-f*w for v,w in zip(m[i],m[c])]
    return [r[n:] for r in m]
def det(a):
    m=[list(r) for r in a]; n=len(m); d=1.0
    for c in range(n):
        p=max(range(c,n),key=lambda x:abs(m[x][c]))
        if m[p][c]==0.0: return 0.0
        if p!=c: m[c],m[p]=m[p],m[c]; d=-d
        d*=m[c][c]
        for i in range(c+1,n):
            f=m[i][c]/m[c][c]
            if f!=0:
                for j in range(c+1,n): m[i][j]-=f*m[c][j]
    return d
def orth(v,basis):
    for _ in range(2):
        for b in basis:
            pr=sum(x*y for x,y in zip(v,b))
            v=[x-pr*y for x,y in zip(v,b)]
    return v
def norm(v): return math.sqrt(sum(x*x for x in v))
def top_eig(m,k):
    n=len(m); tr=sum(m[i][i] for i in range(n))
    ap=lambda v:[sum(m[i][j]*v[j] for j in range(n)) for i in range(n)]
    basis=[]; vals=[]
    for c in range(k):
        v=None; st=0
        while v is None and st<=n:
            cand=[1/math.sqrt(n)]*n if st==0 else [1.0 if i==st-1 else 0.0 for i in range(n)]
            cand=orth(cand,basis); cn=norm(cand)
            if cn>1e-8:
                cand=[x/cn for x in cand]
                if norm(ap(cand))>0.0: v=cand
            st+=1
        if v is None: break
        conv=False
        for _ in range(100000):
            nx=ap(v); nx=orth(nx,basis); nn=norm(nx)
            if not nn>0: break
            nx=[x/nn for x in nx]; v=nx
            cv=orth(ap(v),basis); val=sum(x*y for x,y in zip(v,cv))
            if not val>0: break
            res=norm([c-val*x for c,x in zip(cv,v)])/val
            if res<1e-8: conv=True; break
        else:
            break
        if not conv or not (val>1e-12*max(abs(tr),1e-300)): break
        basis.append(v); vals.append(val)
    return basis,vals
class R:
    def __init__(s,seed): s.s=seed
    def nxt(s):
        s.s=(s.s*6364136223846793005+1442695040888963407)%(1<<64); return (s.s>>11)/9007199254740992.0
def vca(P,p,snr_override,seed):
    n=len(P); L=len(P[0])
    mean=[sum(q[j] for q in P)/n for j in range(L)]
    C=[[x-m for x,m in zip(q,mean)] for q in P]
    cov=[[sum(c[i]*c[j] for c in C)/n for j in range(L)] for i in range(L)]
    udp,_=top_eig(cov,p)
    xp=[[sum(u[k]*c[k] for k in range(L)) for u in udp] for c in C]
    py=sum(x*x for q in P for x in q)/n
    px=sum(x*x for c in xp for x in c)/n+sum(x*x for x in mean)
    th=15+10*math.log10(p)
    if snr_override is not None: snr=snr_override; defined=True
    else:
        num=px-p/L*py; den=py-px
        if num>0 and den>0: snr=10*math.log10(num/den); defined=True
        else: snr=float('nan'); defined=False
    proj=True if not defined else not (snr<th)
    if proj:
        sm=[[sum(q[i]*q[j] for q in P)/n for j in range(L)] for i in range(L)]
        ud,_=top_eig(sm,p); d=len(ud)
        x=[[sum(u[k]*q[k] for k in range(L)) for u in ud] for q in P]
        um=[sum(c[i] for c in x)/n for i in range(d)]
        y=[[x[j][i]/(sum(x[j][kk]*um[kk] for kk in range(d))+1e-7) for j in range(n)] for i in range(d)]
    else:
        if len(udp)<p-1: raise ValueError("fewer than p-1 directions")
        ud=udp[:p-1]; d=p-1
        x=[[sum(u[k]*c[k] for k in range(L)) for u in ud] for c in C]
        c=max(norm(xx) for xx in x)
        y=[[x[j][i] for j in range(n)] for i in range(d)]+[[c]*n]
    while len(y)<p: y.append([0.0]*n)
    rng=R(seed); idx=[]; basis=[[1.0 if i==p-1 else 0.0 for i in range(p)]]; rep=[]
    for i in range(p):
        f=None
        for att in range(16):
            w=[rng.nxt() for _ in range(p)]; w=orth(w,basis); wn=norm(w)
            if wn>1e-12: f=[a/wn for a in w]; break
        k=max(range(n),key=lambda j:(sum(f[q]*y[q][j] for q in range(p)) and abs(sum(f[q]*y[q][j] for q in range(p)))) )
        # first max like Rust: emulate .then(b.cmp(&a)) (ties -> smaller index)
        vals=[abs(sum(f[q]*y[q][j] for q in range(p))) for j in range(n)]
        k=max(range(n),key=lambda j:(vals[j],-j))
        if k in idx: rep.append(i)
        if i==0: basis=[]
        v=[y[q][k] for q in range(p)]; v0=norm(v); v=orth(v,basis); vn=norm(v)
        if vn>1e-12*max(v0,1e-300): basis.append([a/vn for a in v])
        idx.append(k)
    specs=[[sum(u[bb]*t for u,t in zip(ud,x[k]))+(0.0 if proj else mean[bb]) for bb in range(L)] for k in idx]
    return dict(projective=proj,snr=snr,defined=defined,idx=idx,specs=specs,rep=rep,d=d)

print("== VCA two-material scene")
A=[1,0,0];B=[0,1,0];P=[[1.0,0,0],[0,1.0,0],[0.5,0.5,0],[0.25,0.75,0],[0.75,0.25,0]]
for seed in (7,1,12345):
    for ov in (0.0,60.0,None):
        r=vca(P,2,ov,seed)
        print(" seed",seed,"override",ov,"-> projective" if r["projective"] else "-> p-1","snr",r["snr"],"idx",r["idx"],"specs",[[round(x,9) for x in s] for s in r["specs"]],"repeated",r["rep"])
print("== VCA 3-material scene p=3")
Q=[[1.0,0,0],[0,1.0,0],[0,0,1.0],[1/3,1/3,1/3],[0.5,0.25,0.25],[0.2,0.2,0.6],[0.6,0.2,0.2]]
for seed in (7,3):
    for ov in (0.0,80.0,None):
        r=vca(Q,3,ov,seed)
        print(" seed",seed,"override",ov,"-> projective" if r["projective"] else "-> p-1","snr",r["snr"],"idx",r["idx"],"repeated",r["rep"])
print("== VCA 2-pixel QUAC scene A=[10,20] B=[20,10] p=2 no override")
r=vca([[10.0,20.0],[20.0,10.0]],2,None,5)
print(r["projective"],r["snr"],r["defined"],r["idx"],r["specs"])
print("== N-FINDR")
def nfindr(P,p):
    n=len(P);L=len(P[0])
    mean=[sum(q[j] for q in P)/n for j in range(L)]
    C=[[x-m for x,m in zip(q,mean)] for q in P]
    cov=[[sum(c[i]*c[j] for c in C)/n for j in range(L)] for i in range(L)]
    ud,_=top_eig(cov,p-1)
    if len(ud)<p-1: raise ValueError("fewer than p-1 directions")
    y=[[sum(u[k]*c[k] for k in range(L)) for u in ud] for c in C]
    fact=1.0
    for q in range(2,p): fact*=q
    vol=lambda st: abs(det([[1.0]+y[i] for i in st]))/fact
    first=max(range(n),key=lambda i:(sum(v*v for v in y[i]),-i))
    st=[first]; init=[]
    for _ in range(1,p):
        best=max((i for i in range(n) if i not in st),key=lambda i:(vol(st+[i]),-i))
        st.append(best); init.append(best)
    bv=vol(st); sw=0; conv=False
    while sw<100:
        sw+=1; repl=0
        for cand in range(n):
            if cand in st: continue
            for k in range(p):
                old=st[k]; st[k]=cand; v=vol(st)
                if v>bv*(1+1e-12): bv=v; repl+=1
                else: st[k]=old
        if repl==0: conv=True; break
    return st,bv,sw,conv,init,first
for p in (2,):
    print(" two-material scene p",p,nfindr(P,p)[:4])
print(" three-material scene p3",nfindr(Q,3))
print("== determinant [[1,2],[3,4]]",det([[1.0,2.0],[3.0,4.0]])," [[1,0,2],[1,1,0],[1,3,1]]",det([[1.0,0.0,2.0],[1.0,1.0,0.0],[1.0,3.0,1.0]]))
print("== QUAC arithmetic: offsets",min(10,20),"denom",(0+10)/2,"gain",0.3/5,"fit offset",-0.06*10)
print("== Planck 4500K on [500,600,650,700,1000] nm")
h=6.62607015e-34;c=299792458.0;k=1.380649e-23
wl=[500,600,650,700,1000]
cur=[(2*h*c*c)/(((w*1e-9)**5)*(math.exp(h*c/((w*1e-9)*k*4500.0))-1.0)) for w in wl]
pk=max(cur); print([round(v/pk,6) for v in cur],"argmax",cur.index(pk),"Wien lambda_max nm",2.897771955e-3/4500*1e9)
print("== empirical line big radiance [1e8,1e8+1] reflectance [0.25,0.5]")
xs=[1e8,1e8+1]; ys=[0.25,0.5]; mx=sum(xs)/2; my=sum(ys)/2
sxx=sum((x-mx)**2 for x in xs); sxy=sum((x-mx)*(y-my) for x,y in zip(xs,ys))
g=sxy/sxx; o=my-g*mx
print("gain",g,"offset",o,"old raw-sum det",2*sum(x*x for x in xs)-sum(xs)**2)
print("old-form gain", (2*sum(x*y for x,y in zip(xs,ys))-sum(xs)*sum(ys))/(2*sum(x*x for x in xs)-sum(xs)**2))
xs=[1.0,1.0+1e-7]; mx=sum(xs)/2; sxx=sum((x-mx)**2 for x in xs)
print("spread 1e-7: sxx",sxx,"threshold",1e-12*max(abs(x) for x in xs)**2*2, "fitted" if sxx>1e-12*max(abs(x) for x in xs)**2*2 else "not fitted")
