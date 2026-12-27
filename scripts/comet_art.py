#!/usr/bin/env python3
"""Deterministic smooth, irregular bilobed icy comet mesh in Warpbound format."""
from pathlib import Path
import math, struct

def noise(x,y,z):
    # Continuous waves of several spatial scales, no stochastic seams.
    return (math.sin(x*11.2+y*4.7+z*8.1)*math.sin(y*13.8-z*3.1+x*7.4)
          +0.53*math.sin(x*24.5-y*18.1+z*11.7)*math.cos(z*23.1+x*15.4)
          +0.26*math.sin(x*45.1+y*37.2-z*31.3)*math.cos(y*42.8+z*36.2))/1.79

def smooth_min(a,b,k):
    h=max(0.0, min(1.0, 0.5+0.5*(b-a)/k))
    return b*(1-h)+a*h-k*h*(1-h)

def field(x,y,z):
    # Unequal lobes, joined by a narrow but broad neck rather than two
    # intersecting low-poly rocks. Scaled ellipsoid distance approximation.
    a=(math.sqrt(((x+.40)/.76)**2+(y/.61)**2+((z+.06)/.69)**2)-1)*.64
    b=(math.sqrt(((x-.48)/.59)**2+((y+.08)/.48)**2+((z-.09)/.53)**2)-1)*.49
    base=smooth_min(a,b,.13)
    depression=0.065*math.exp(-((x-.64)**2+(y-.18)**2+(z-.35)**2)/.045)
    return base+0.077*noise(x,y,z)+depression

def point(theta,phi):
    d=(math.sin(theta)*math.cos(phi),math.cos(theta), math.sin(theta)*math.sin(phi))
    lo,hi=0.,1.65
    for _ in range(29):
        r=(lo+hi)/2
        if field(*(r*v for v in d))<0:lo=r
        else:hi=r
    r=(lo+hi)/2
    x,y,z=(r*v for v in d)
    e=.001
    n=(field(x+e,y,z)-field(x-e,y,z),field(x,y+e,z)-field(x,y-e,z),field(x,y,z+e)-field(x,y,z-e))
    mag=math.sqrt(sum(v*v for v in n)) or 1.0
    return (x,y,z,*(v/mag for v in n),.48,.48,.46,1.)

def mesh():
    rings,segs=64,96
    verts=[point(math.pi*j/rings,2*math.pi*i/segs) for j in range(rings+1) for i in range(segs+1)]
    idx=[]
    for j in range(rings):
        for i in range(segs):
            a=j*(segs+1)+i;b=a+segs+1
            idx.extend((a,b,a+1,a+1,b,b+1))
    out=bytearray(struct.pack("<I",len(verts)))
    for v in verts:out.extend(struct.pack("<10f",*v))
    out.extend(struct.pack("<"+"H"*len(idx),*idx))
    return out
if __name__=="__main__":
    out=Path(__file__).resolve().parent.parent/"crates/warpbound/assets/comet_nucleus.mesh"
    out.write_bytes(mesh())
    print(f"{out.name}: {out.stat().st_size} bytes")
