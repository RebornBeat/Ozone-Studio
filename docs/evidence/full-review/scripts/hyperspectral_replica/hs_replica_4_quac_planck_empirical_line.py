import math, struct, random
f32 = lambda x: struct.unpack('f', struct.pack('f', x))[0]
def old_gain(xs, ys):
    n=len(xs); sx=sum(xs); sy=sum(ys); sxx=sum(x*x for x in xs); sxy=sum(x*y for x,y in zip(xs,ys))
    d=n*sxx-sx*sx
    return None if abs(d)<=1e-12 else (n*sxy-sx*sy)/d
def new_gain(xs, ys):
    mx=sum(xs)/len(xs); my=sum(ys)/len(ys)
    sxx=sum((x-mx)**2 for x in xs); sxy=sum((x-mx)*(y-my) for x,y in zip(xs,ys))
    thr=1e-24*max(abs(x) for x in xs)**2*len(xs)
    return None if not sxx>thr else sxy/sxx
random.seed(5)
print("tiny radiance (1e-9, 2e-9), reflectance (0.2, 0.4): true gain 0.2e9")
print("  old:",old_gain([1e-9,2e-9],[0.2,0.4])," new:",new_gain([1e-9,2e-9],[0.2,0.4]))
print("no spread (1.0, 1.0):"," old:",old_gain([1.0,1.0],[0.2,0.4])," new:",new_gain([1.0,1.0],[0.2,0.4]))
print("one f32 ulp apart (1.0, 1.0000001):"," new:",new_gain([1.0,1.0000001],[0.2,0.4]), " (0.2/1.1920929e-7 =",0.2/1.1920928955078125e-07,")")
worst=0; wc=None; refused_old=0; both=0; newonly=0
for trial in range(200000):
    base=random.choice([1e6,1e7,1e8,3e8,5e7,12345678.0,99999999.0]); 
    n=random.choice([3,4,5,6])
    step = 8 if base>=1e8 else (1 if base>=2**23 else 0.5)
    xs=[f32(base+step*random.randint(0,4)) for k in range(n)]
    if max(xs)==min(xs): continue
    g=random.choice([0.01,0.003,0.25,-0.05,2.0])
    ys=[f32(0.2+g*(x-min(xs))+random.choice([0,0.01,-0.01,0.003])) for x in xs]
    o=old_gain(xs,ys); nw=new_gain(xs,ys)
    if o is not None and nw is not None:
        both+=1; rel=abs(o-nw)/max(abs(nw),1e-300)
        if rel>worst: worst=rel; wc=(xs,ys,o,nw)
    elif nw is not None: newonly+=1
print(" both computed:",both," worst relative old-vs-new:",worst); print("  case:",wc)
print(" old refused while new computed:",newonly)
# exact reference for the worst case: use Fraction
from fractions import Fraction
if wc:
    xs,ys,o,nw=wc
    X=[Fraction(x) for x in xs]; Y=[Fraction(y) for y in ys]
    mx=sum(X)/len(X); my=sum(Y)/len(Y)
    ex=float(sum((x-mx)*(y-my) for x,y in zip(X,Y))/sum((x-mx)**2 for x in X))
    print("  exact gain:",ex," old rel err:",abs(o-ex)/abs(ex)," new rel err:",abs(nw-ex)/abs(ex))
