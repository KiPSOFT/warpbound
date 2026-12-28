#!/usr/bin/env python3
"""Generate three original, smooth, pitted low-memory asteroid silhouettes."""
from pathlib import Path
import math, struct

def mode(x,y,z,k,p):
    return math.sin(k*x + .71*k*y - .39*k*z+p)*math.cos(.53*k*x-k*y+.81*k*z-p*.7)

def shape(d, seed):
    x,y,z=d
    p=seed*1.71
    # Distinct ellipsoids with broad depressions and asymmetric fractured faces.
    scales=[(.96,.72,.81),(.79,.91,.69),(.85,.67,.97)][seed]
    base=1./math.sqrt(sum((v/a)**2 for v,a in zip(d,scales)))
    broad=.12*mode(x,y,z,4.1,p)+.075*mode(x,y,z,7.9,p+1.)
    detail=.034*mode(x,y,z,15.4,p+2.)+.016*mode(x,y,z,27.7,p-2.)
    pit=.10*math.exp(-((x-math.sin(p)*.66)**2+(y-.42)**2+(z-math.cos(p)*.66)**2)/.14)
    return min(.99,max(.38,base+broad+detail-pit))

def norm(v):
    l=math.sqrt(sum(a*a for a in v)) or 1.
    return tuple(a/l for a in v)

def field(p,seed):
    return math.sqrt(sum(a*a for a in p))-shape(norm(p),seed)

def point(theta,phi,seed):
    d=(math.sin(theta)*math.cos(phi),math.cos(theta),math.sin(theta)*math.sin(phi))
    r=shape(d,seed)
    p=tuple(a*r for a in d)
    e=.001
    n=norm(tuple(field(tuple(v+(e if j==i else 0.) for j,v in enumerate(p)),seed)-
                 field(tuple(v-(e if j==i else 0.) for j,v in enumerate(p)),seed) for i in range(3)))
    return (*p,*n,.30,.27,.24,1.)

def mesh(seed):
    rings,segs=32,48
    verts=[point(math.pi*j/rings,math.tau*i/segs,seed) for j in range(rings+1) for i in range(segs+1)]
    idx=[]
    for j in range(rings):
        for i in range(segs):
            a=j*(segs+1)+i;b=a+segs+1
            idx.extend((a,b,a+1,a+1,b,b+1))
    out=bytearray(struct.pack("<I",len(verts)))
    for v in verts: out.extend(struct.pack("<10f",*v))
    out.extend(struct.pack("<"+"H"*len(idx),*idx))
    return out

if __name__=="__main__":
    out=Path(__file__).resolve().parent.parent/"crates/warpbound/assets"
    for i in range(3):
        f=out/f"asteroid{i}.mesh"
        f.write_bytes(mesh(i)); print(f.name, f.stat().st_size)
