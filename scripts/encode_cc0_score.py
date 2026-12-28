#!/usr/bin/env python3
"""Encode two creator-dedicated CC0 tracks for the Warpbound runtime.
Usage: python3 scripts/encode_cc0_score.py /path/to/BarrenPlanets.ogg /path/to/CyberAnxiety.mp3
Includes no source audio or external downloads; supply authorized local files.
"""
import array
import math
from pathlib import Path
import struct
import subprocess
import sys

RATE = 24000
BLOCK = 256
STEP = [7,8,9,10,11,12,13,14,16,17,19,21,23,25,28,31,34,37,41,45,50,55,60,66,
        73,80,88,97,107,118,130,143,157,173,190,209,230,253,279,307,337,371,408,449,
        494,544,598,658,724,796,876,963,1060,1166,1282,1411,1552,1707,1878,2066,2272,
        2499,2749,3024,3327,3660,4026,4428,4871,5358,5894,6484,7132,7845,8630,9493,
        10442,11487,12635,13899,15289,16818,18500,20350,22385,24623,27086,29794,32767]
INDEX = [-1,-1,-1,-1,2,4,6,8]

def clamp(x, lo, hi):
    return max(lo,min(hi,x))

def quantize(x, predictor, index):
    step=STEP[index]
    diff=x-predictor
    code=8 if diff<0 else 0
    diff=abs(diff)
    delta=step>>3
    for bit,threshold in ((4,step),(2,step>>1),(1,step>>2)):
        if diff>=threshold:
            code|=bit
            diff-=threshold
            delta+=threshold
    predictor=clamp(predictor+(-delta if code&8 else delta),-32768,32767)
    index=clamp(index+INDEX[code&7],0,88)
    return code,predictor,index

def encode(pcm,dst):
    count=len(pcm)//2
    index=[28,28]
    squared=signal=0
    data=bytearray(struct.pack("<4sIIHH",b"WBS3",RATE,count,BLOCK,0))
    for start in range(0,count,BLOCK):
        predictor=list(pcm[start*2:start*2+2])
        data.extend(struct.pack("<hBBhBB",predictor[0],index[0],0,predictor[1],index[1],0))
        for i in range(1,BLOCK):
            frame=min(count-1,start+i)
            codes=[]
            for ch in range(2):
                actual=pcm[frame*2+ch]
                code,predictor[ch],index[ch]=quantize(actual,predictor[ch],index[ch])
                codes.append(code)
                if start+i<count:
                    squared+=(actual-predictor[ch])**2
                    signal+=actual**2
            data.append(codes[0] | (codes[1]<<4))
    dst.write_bytes(data)
    rms=math.sqrt(sum(x*x for x in pcm)/len(pcm))/32768
    peak=max(abs(x) for x in pcm)/32768
    seam=max(abs(pcm[ch]-pcm[-2+ch]) for ch in range(2))/32768
    print(f"{dst.name}: {count/RATE:.2f}s, {len(data):,} bytes, peak {peak:.4f}, RMS {rms:.4f}, seam delta {seam:.5f}, IMA SNR {10*math.log10(signal/max(squared,1)):.1f} dB")

def prepare(source, start, length, fade, target, tame=False):
    cmd=["ffmpeg","-hide_banner","-loglevel","error","-ss",str(start),"-i",str(source),"-t",str(length),"-ar",str(RATE),"-ac","2"]
    if tame:
        cmd += ["-af","acompressor=threshold=0.11:ratio=2.5:attack=15:release=150"]
    raw=subprocess.check_output(cmd+["-f","f32le","-"])
    pcm=array.array("f"); pcm.frombytes(raw)
    if sys.byteorder!="little": pcm.byteswap()
    assert len(pcm)%2==0 and len(pcm)>RATE*2*30
    overlap=round(RATE*fade); count=len(pcm)//2-overlap
    # Overlap the tail and original opening; rotate to a continuous, exact sample seam.
    out=array.array("f",pcm[2*overlap:2*count])
    for i in range(overlap):
        t=(i+1)/overlap; w=t*t*(3-2*t)
        for ch in range(2):
            out.append((1-w)*pcm[2*(count+i)+ch]+w*pcm[2*i+ch])
    peak=max(map(abs,out)); gain=target/max(peak,1e-6)
    return array.array("h",(clamp(round(x*gain*32767),-32768,32767) for x in out))

if len(sys.argv)!=3:
    sys.exit(__doc__)
output=Path(__file__).resolve().parent.parent/"crates"/"warpbound"/"assets"/"music"
for name, source, start, length, fade, target, tame in (
    ("exploration",Path(sys.argv[1]),0,45,0.35,0.195,True),
    ("combat",Path(sys.argv[2]),24,108,1.6,0.22,False),
):
    encode(prepare(source,start,length,fade,target,tame),output/(name+".wbs"))
