import math, struct
f32 = lambda x: struct.unpack('f', struct.pack('f', x))[0]
_HERE = __import__("os").path.dirname(__import__("os").path.abspath(__file__))
_SRC = open(_HERE + "/hs_replica_1_rx_kernel_cbad.py", encoding="utf-8").read()
exec(_SRC.split("print(\"== RX test cube\")")[0])  # the first script's functions, run from any directory

print("== local RX with the REAL window: 1x5 [5,1,1,1,1], outer 2, pixel excluded")
V=[[5.0],[1.0],[1.0],[1.0],[1.0]]; L=1; S=5
for p in range(5):
    lo=max(0,p-2); hi=min(S,p+2+1)
    idx=[i for i in range(lo,hi) if i!=p]
    try:
        sc=mh_scores(fit_mahalanobis([V[i] for i in idx]),[V[p]])[0]
        print(" pixel",p,"neighbours",[V[i][0] for i in idx],"score",sc)
    except Exception as e:
        print(" pixel",p,"neighbours",[V[i][0] for i in idx],"UNSCORED",type(e).__name__)
# a 1-D fit helper for the hand check
def m1(vals, x):
    m=sum(vals)/len(vals); v=sum((a-m)**2 for a in vals)/len(vals); return (x-m)**2/v
print(" hand: {5,1,1} mean 7/3 var 8/3 score(1) =", m1([5,1,1],1.0), " {5,1,1,1}:", m1([5,1,1,1],1.0))

print("== f32-exact large radiance: does the OLD raw-sum determinant survive?")
def old_det(xs):
    n=len(xs); sxx=sum(x*x for x in xs); sx=sum(xs); return n*sxx-sx*sx
def new_sxx(xs):
    mx=sum(xs)/len(xs); return sum((x-mx)**2 for x in xs)
import random
random.seed(3)
def old_gain(xs, ys):
    n=len(xs); sx=sum(xs); sy=sum(ys); sxx=sum(x*x for x in xs); sxy=sum(x*y for x,y in zip(xs,ys))
    d=n*sxx-sx*sx
    return None if abs(d)<=1e-12 else (n*sxy-sx*sy)/d
def new_gain(xs, ys):
    mx=sum(xs)/len(xs); my=sum(ys)/len(ys)
    sxx=sum((x-mx)**2 for x in xs); sxy=sum((x-mx)*(y-my) for x,y in zip(xs,ys))
    return None if not sxx>1e-12*max(abs(x) for x in xs)**2*len(xs) else sxy/sxx
print(" three targets at 1e8, one f32 step apart, true gain 0.01")
xs=[1e8,1e8+8,1e8+16]; ys=[0.25,0.25+0.08,0.25+0.16]
print("  xs",xs,"old gain",old_gain(xs,ys),"new gain",new_gain(xs,ys))
worst=None
for trial in range(20000):
    base=random.choice([1e6,1e7,1e8,3e8,5e7]); step=8 if base>=1e8 else (1 if base>=1e7 else 0.125)
    n=random.choice([3,4,5])
    xs=[f32(base+step*k) for k in range(n)]
    if len(set(xs))<2: continue
    g=random.choice([0.01,0.003,0.25,-0.05])
    ys=[f32(0.2+g*(x-base)+random.choice([0,0.01,-0.01])) for x in xs]
    o=old_gain(xs,ys); nw=new_gain(xs,ys)
    if nw is None or o is None:
        if o is None and nw is not None: worst=("old refused, new %.6g"%nw,xs,ys); break
        continue
    rel=abs(o-nw)/max(abs(nw),1e-300)
    if worst is None or rel>worst[0]: worst=(rel,xs,ys,o,nw)
print(" worst old-vs-new relative difference over 20000 draws:",worst)
print("== NMF / SBL on G=[[1,1]], s=[2]")
g=[[1.0,1.0]]; s=[2.0]; e=2
gtg=[[sum(g[r][i]*g[r][j] for r in range(1)) for j in range(e)] for i in range(e)]
gts=[sum(g[r][i]*s[r] for r in range(1)) for i in range(e)]
a=[0.5,0.5]
for _ in range(200):
    a=[ (a[i]*gts[i]/sum(gtg[i][j]*a[j] for j in range(e))).max(0.0) if False else max(a[i]*gts[i]/sum(gtg[i][j]*a[j] for j in range(e)),0.0) for i in range(e)]
print(" NMF ->",a)
alpha=[1.0,1.0]; beta=1.0; mu=[0.0,0.0]
for it in range(500):
    m=[[beta*gtg[i][j]+(alpha[i] if i==j else 0.0) for j in range(e)] for i in range(e)]
    inv=gauss_jordan_inverse(m); mu=[beta*sum(inv[i][j]*gts[j] for j in range(e)) for i in range(e)]
    gs=0.0
    for i in range(e):
        gam=(1.0-alpha[i]*inv[i][i]); gs+=gam; mu2=mu[i]*mu[i]
        alpha[i]=gam/mu2 if mu2>1e-300 else 1e12
    rs=sum((s[r]-sum(g[r][j]*mu[j] for j in range(e)))**2 for r in range(1))
    if rs<=1e-300: break
    num=1.0-gs
    if num>0.0: beta=num/rs
    if it in (0,1,2,499): print("  it",it,"mu",mu,"alpha",alpha,"beta",beta)
print(" SBL ->",mu,"2/3 =",2/3)
print("== QUAC with f32-exact library [0.25,0.5],[0.5,0.25]")
print(" avg",(f32(0.25)+f32(0.5))/2,"gain",((f32(0.25)+f32(0.5))/2)/5)
print("== UCLS min-norm / NCLS / FCLS on G=[[1,1]]")
print(" FCLS retained:", (1*2+1e4*1e4)/(1+1e4*1e4))
