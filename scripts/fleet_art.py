"""Generate Warpbound's original low-poly fleet meshes and matching icons.

Run from any directory: python3 scripts/fleet_art.py (stdlib only).
The mesh format is vertex count, position/normal/RGBA floats, then u16 indices.
"""
from pathlib import Path
from math import sqrt
from struct import pack
import zlib

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "crates/warpbound/assets"
ICONS = ROOT / "web/assets"
faces = []

def sub(a, b):
    return tuple(x-y for x,y in zip(a,b))

def dot(a, b):
    return sum(x*y for x,y in zip(a,b))

def triangle(a,b,c,rgb):
    ab,ac=sub(b,a),sub(c,a)
    n=(ab[1]*ac[2]-ab[2]*ac[1], ab[2]*ac[0]-ab[0]*ac[2], ab[0]*ac[1]-ab[1]*ac[0])
    norm=sqrt(dot(n,n))
    if norm:
        faces.append(((a,b,c),tuple(x/norm for x in n),rgb))

def loft(levels, color):
    """Join successive 8-sided chamfered cross-sections along forward (+Z)."""
    rings=[]
    for z,x,y,w,h in levels:
        shape=[(-.72,-1),(.72,-1),(1,-.56),(1,.56),(.72,1),(-.72,1),(-1,.56),(-1,-.56)]
        rings.append([(x+dx*w,y+dy*h,z) for dx,dy in shape])
    for lo, hi in zip(rings,rings[1:]):
        for i in range(8):
            j=(i+1)%8
            triangle(lo[i],lo[j],hi[j],color)
            triangle(lo[i],hi[j],hi[i],color)
    for i in range(1,7):
        start,end=rings[0],rings[-1]
        triangle(start[0],start[i+1],start[i],color)
        triangle(end[0],end[i],end[i+1],color)

def plate(outline, y, thickness, rgb):
    bot=[(x,y,z) for x,z in outline]
    top=[(x,y+thickness,z) for x,z in outline]
    for i in range(1,len(bot)-1):
        triangle(top[0],top[i],top[i+1],rgb)
        triangle(bot[0],bot[i+1],bot[i],rgb)
    for i in range(len(bot)):
        j=(i+1)%len(bot)
        triangle(bot[i],bot[j],top[j],rgb)
        triangle(bot[i],top[j],top[i],rgb)

def block(x,y,start,end,w,h,rgb):
    loft([(start,x,y,w*.72,h*.72),(start+.11,x,y,w,h),
          (end-.11,x,y,w,h),(end,x,y,w*.76,h*.76)],rgb)

NAVY=(.24,.34,.43)
METAL=(.66,.78,.81)
BLACK=(.10,.18,.24)
GLASS=(.10,.58,.80)
AZURE=(.25,.85,1.0)
AMBER=(.97,.56,.17)
MINT=(.32,.79,.63)
RED=(.87,.28,.17)

def poyraz():
    loft([(-1.08,0,0,.26,.15),(-.62,0,0,.30,.20),(.42,0,0,.24,.15),(1.46,0,-.035,.035,.035)],METAL)
    plate([(-.92,-.83),(-.26,-.63),(0,.49),(.26,-.63),(.92,-.83),(0,-.95)],.02,.07,AMBER)
    loft([(-.44,0,.15,.16,.07),(.08,0,.17,.15,.10),(.65,0,.11,.043,.025)],GLASS)
    for side in (-1,1):
        block(side*.31,.035,-1.14,-.56,.105,.105,NAVY)
        block(side*.31,.035,-1.17,-.94,.067,.065,AZURE)
        # Trailing fins set the silhouette apart from the starter shuttle.
        loft([(-.91,side*.69,.11,.10,.12),(-.49,side*.59,.068,.035,.025)],AMBER)

def siper():
    loft([(-1.07,0,0,.48,.28),(-.78,0,0,.53,.30),(.58,0,0,.50,.24),
          (1.12,0,-.04,.33,.18),(1.24,0,-.04,.26,.135)],NAVY)
    block(0,.22,.42,1.01,.30,.10,GLASS)
    for side in (-1,1):
        block(side*.55,.01,-1.11,.44,.25,.225,MINT)
        block(side*.61,-.035,-1.16,-.85,.13,.133,AZURE)
        block(side*.71,.24,-.77,.12,.115,.105,METAL)
        block(side*.77,-.011,.34,.65,.085,.115,AMBER)
    block(0,.29,-.70,.35,.25,.095,METAL)
    block(0,-.252,-.22,.56,.23,.08,BLACK)

def atlas():
    loft([(-1.28,0,0,.52,.30),(-.94,0,0,.62,.31),(.83,0,0,.61,.29),(1.32,0,0,.40,.28)],BLACK)
    for i,x in enumerate((-.69,0,.69)):
        block(x,.06,-1.07,.79,.35,.34,AMBER if i==1 else RED)
        for z in (-.76,-.14,.47):
            block(x,.36,z,z+.22,.32,.044,METAL)
        block(x,.02,-1.36,-.97,.20,.17,NAVY)
        block(x,.02,-1.42,-1.13,.133,.119,AZURE)
    block(0,.33,.45,1.27,.36,.168,METAL)
    block(0,.395,.93,1.32,.31,.09,GLASS)
    for side in (-1,1):
        block(side*.84,-.215,-.40,.68,.10,.11,METAL)

def mesh(path):
    n=len(faces)*3
    assert 0<n<65536
    vertices=[]
    for points, normal, color in faces:
        vertices.extend(pack("<10f",*p,*normal,*color,1) for p in points)
    path.write_bytes(pack("<I",n)+b"".join(vertices)+pack("<"+"H"*n,*range(n)))

def icon(path):
    size=256
    pixel=bytearray(size*size*4)
    # Orthographic hangar view; project the actual model rather than a second drawing.
    right=(.84,0.,-.54)
    up=(.22,.91,.34)
    view=(.49,-.40,.76)
    def project(p):
        return size/2+68*dot(p,right),size/2-68*dot(p,up)
    def edge(a,b,p):
        return (b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0])
    ordered=sorted(faces,key=lambda f:sum(dot(p,view) for p in f[0]))
    for points, n, rgb in ordered:
        a,b,c=map(project,points)
        d=edge(a,b,c)
        if abs(d)<1e-7:
            continue
        shade=.56+.40*max(0,dot(n,(-.3,.81,.48)))
        fill=bytes([min(255,round(255*pow(x*shade,.8))) for x in rgb]+[255])
        bounds=lambda axis:(max(0,int(min(p[axis] for p in (a,b,c)))),min(size-1,int(max(p[axis] for p in (a,b,c)))+1))
        x0,x1=bounds(0)
        y0,y1=bounds(1)
        for y in range(y0,y1+1):
            for x in range(x0,x1+1):
                pt=(x+.5,y+.5)
                if all(edge(f,g,pt)*d>=0 for f,g in ((a,b),(b,c),(c,a))):
                    offset=(y*size+x)*4
                    pixel[offset:offset+4]=fill
    def chunk(kind,data):
        return pack(">I",len(data))+kind+data+pack(">I",zlib.crc32(kind+data))
    rows=b"".join(b"\x00"+pixel[i:i+size*4] for i in range(0,len(pixel),size*4))
    header=pack(">IIBBBBB",size,size,8,6,0,0,0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",header)+chunk(b"IDAT",zlib.compress(rows,9))+chunk(b"IEND",b""))

if __name__ == "__main__":
    for build in (poyraz,siper,atlas):
        faces.clear()
        build()
        mesh(ASSETS/(build.__name__+".mesh"))
        icon(ICONS/("ship-"+build.__name__+".png"))
