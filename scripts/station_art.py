"""Build the six operational Warpbound stations with Blender.
blender -b --factory-startup --python scripts/station_art.py [-- --blend-dir /tmp/stations]
Coordinates stay in the original engine frame (Y up, operational dock faces -Z).
"""
import argparse
from math import cos, sin, pi
from pathlib import Path
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bpy
from mathutils import Vector
from construction_art import ASSETS, MATS, beam, box, create, cylinder, export, material, setup

# Alloy and graphite match the hangar. Saturated paint is restricted to
# navigation lamps, paint stripes, and small service identifiers.
PALETTE = {
    "alloy": (.58, .62, .64, 0), "panel": (.48, .53, .56, 0),
    "bulkhead": (.30, .35, .39, 0), "shadow": (.076, .092, .105, 0),
    "window": (.16, .24, .30, .5), "habitat": (.42, .47, .50, .24),
    "copper": (.49, .33, .25, 0), "solar": (.24, .34, .43, 0),
    "caution": (.75, .52, .26, 0), "warm": (.95, .79, .56, .85),
}
STYLES = {
    "hub": (1.226, (.24, .91, .98)),
    "research": (1.290, (.56, .49, 1.)),
    "outpost": (.977, (.28, .98, .66)),
    "mining": (1.194, (1., .69, .07)),
    "refinery": (1.131, (1., .42, .17)),
    "shipyard": (1.065, (.22, .69, 1.)),
}


def frame(name, z, w, h, rail, tone="bulkhead", y=0):
    x, q = w / 2, h / 2
    points = [(-.73*x,-q),(.73*x,-q),(x,-.65*q),(x,.65*q),
              (.73*x,q),(-.73*x,q),(-x,.65*q),(-x,-.65*q)]
    for (ax, ay), (bx, by) in zip(points, points[1:] + points[:1]):
        beam(name, (ax,ay+y,z), (bx,by+y,z), rail, tone, rail*1.2)


def dock(front=-.87, width=.57, height=.35):
    # The recess has real depth. Its aperture isn't a solid luminous sticker.
    frame("Outer docking collar", front, width, height, .063, "alloy")
    frame("Inside door track", front+.085, width*.91, height*.86, .036)
    box("Recessed dark pressure door", (0,0,front+.19),
        (width*.88,height*.79,.028), "shadow")
    box("Split seam behind aperture", (0,0,front+.169),
        (.015,height*.63,.007), "bulkhead", 0)
    for side in [-1,1]:
        box("Docking alignment bar", (side*width*.29,-height*.35,front-.031),
            (.095,.018,.013), "nav", 0)
        box("Guidance lamp", (side*width*.43,height*.32,front-.034),
            (.026,.026,.012), "warm", 0)
    box("Raised numbered lintel", (0,height*.53,front-.035), (.17,.038,.019), "shadow")
    for x, mark in [(-.046,.020),(-.015,.027),(.011,.020),(.040,.028)]:
        box("Lintel stencil", (x,.53*height,front-.047), (.013,mark,.004), "alloy", 0)


def deck(x, y, z, depth, width, height, tone="alloy"):
    box("Pressure module", (x,y,z), (width,height,depth), tone, .044)
    for s in [-1,1]:
        box("Longitudinal stringer", (x+s*width*.48,y+height*.47,z),
            (.026,.033,depth*.87), "bulkhead", 0)
    for j in range(4):
        q = z + (j-1.5)*depth*.196
        box("Removable alloy deck panel", (x,y+height*.505,q),
            (width*.80,.024,depth*.167), "panel" if j%3 else "alloy", .008)
        box("Fastener seam", (x,y+height*.522,q-depth*.079),
            (width*.78,.006,.008), "bulkhead", 0)


def solar(y, start, end, z, depth):
    lo, hi = sorted((start,end))
    span = hi-lo
    box("Array support spar", ((lo+hi)/2,y,z), (span,.038,depth), "bulkhead", .008)
    for j in range(4):
        x = lo+(j+.5)*span/4
        box("Solar cassette", (x,y+.030,z), (span*.224,.022,depth*.90), "solar", .004)
        beam("Cell bus", (x-span*.10,y+.043,z), (x+span*.10,y+.043,z), .009, "alloy")


def annular_segment(label, start, end, profile, tone, steps):
    # Closed chamfered ring segment. The profile uses (radius, height);
    # the seam between sectors is real geometry rather than paint.
    vertices = []
    for i in range(steps + 1):
        angle = start + (end - start) * i / steps
        vertices.extend((r*cos(angle), y, r*sin(angle)) for r, y in profile)
    n = len(profile)
    faces = [tuple(reversed(range(n))), tuple(range(steps*n, (steps+1)*n))]
    for i in range(steps):
        for j in range(n):
            k = (j + 1) % n
            faces.append((i*n+j, i*n+k, (i+1)*n+k, (i+1)*n+j))
    create(label, vertices, faces, tone, 0)


def hub():
    # Signature trade-hub wheel: the outer ring and four spokes are retained,
    # with a dark pressure spine and thin running lights in place of neon rims.
    dock(-.57,.49,.30)
    cylinder("Central cargo transfer drum",(0,-.35,0),(0,.29,0),.355,"habitat",16)
    cylinder("Lower gravity bearing",(0,-.40,0),(0,-.29,0),.240,"bulkhead",12)
    cylinder("Upper transport collar",(0,.24,0),(0,.38,0),.253,"panel",16)
    box("Raised port access spine",(0,-.065,-.32),(.49,.30,.36),"bulkhead",.051)
    box("Traffic control bridge",(0,.355,-.06),(.39,.16,.31),"alloy",.035)
    box("Traffic control glazing",(0,.38,-.223),(.29,.055,.026),"window",.009)
    beam("Port comms mast",(.11,.40,-.02),(.11,.54,-.02),.024,"alloy")
    box("High clearance light",(.11,.54,-.02),(.026,.024,.025),"warm",0)
    profile = [(.739,-.233),(.770,-.276),(.997,-.276),(1.039,-.228),
               (1.039,-.133),(1.003,-.095),(.776,-.095),(.739,-.131)]
    for i in range(12):
        t = 2*pi*i/12
        annular_segment("Welded pressure-ring section",t+.010,t+pi/6-.010,
                        profile,"habitat" if i%3==1 else "alloy", 4)
        annular_segment("Raised perimeter service plate",t+.051,t+pi/6-.051,
                        [(.848,-.096),(.978,-.096),(.978,-.076),(.848,-.076)],"panel",3)
        at = t+pi/12
        box("Perimeter traffic light",(cos(at)*1.043,-.178,sin(at)*1.043),
            (.030,.020,.030),"nav" if i%3==0 else "warm",0)
    for i in range(8):
        t = i*pi/4
        for y in [-.213,-.132]:
            beam("Load-bearing pressure spoke",(.27*cos(t),y,.27*sin(t)),
                 (.807*cos(t),y,.807*sin(t)),.096,"bulkhead",.046)
        # Compact wheel-rim maintenance pods at the spoke junctions.
        radial_box("Rim service enclosure",(1.025,-.155,0),(.159,.147,.182),
                   t,"bulkhead",.019)
        radial_box("Rim service armor",(1.035,-.071,0),(.136,.037,.171),
                   t,"alloy",.008)
        for k,q in enumerate([.50,.66]):
            end=q+.12
            beam("Spoke service line",(q*cos(t),-.103,q*sin(t)),
                 (end*cos(t),-.103,end*sin(t)),.034,"copper" if k==0 else "alloy")


def research():
    # Original orbital observatory: a deep dish, paired large solar wings,
    # and a compact round laboratory between them.
    dock(-.54,.39,.27)
    cylinder("Vertical laboratory",(0,-.57,0),(0,.30,0),.324,"habitat",16)
    for y in [-.44,-.20,.11]:
        cylinder("Laboratory pressure seam",(0,y-.024,0),(0,y+.024,0),.354,"bulkhead",16)
    for s in [-1,1]:
        beam("Solar wing thrust spar",(s*.21,-.07,0),(s*1.13,-.07,0),.055,"alloy")
        solar(-.082,s*.45,s*1.15,0,1.16)
        for z in [-.49,.49]:
            beam("Array outer edge support",(s*.47,-.052,z),(s*1.15,-.052,z),.023,"bulkhead")
    for i in range(20):
        a,b=i*pi/10,(i+1)*pi/10
        p=(.58*cos(a),.60,.58*sin(a))
        q=(.58*cos(b),.60,.58*sin(b))
        surface=[p,q,(.15*cos(b),.34,.15*sin(b)),(.15*cos(a),.34,.15*sin(a))]
        create("Survey reflector segment", surface + [(x,y-.018,z) for x,y,z in surface],
               [(0,1,2,3),(7,6,5,4),(1,0,4,5),(2,1,5,6),(3,2,6,7),(0,3,7,4)],
               "panel" if i%4 else "alloy",0)
        beam("Reflector structural edge",p,q,.019,"alloy")
    cylinder("Reflector feed",(0,.29,0),(0,.90,0),.026,"copper")
    box("Survey pickup",(0,.87,0),(.091,.116,.082),"bulkhead",.013)


def radial_xy(x, y, z, theta):
    """Rotate local X/Y/Z around the shared vertical axis."""
    return (x*cos(theta)-z*sin(theta), y, x*sin(theta)+z*cos(theta))


def radial_box(label, position, size, theta, tone, bevel=None):
    obj=box(label,radial_xy(*position,theta),size,tone,bevel)
    obj.rotation_euler.y=-theta
    return obj


def outpost():
    # Keep the original cross with its dark round observation dome.
    # The terminal extends past the old collar at z=-.83. Put the port
    # outside the terminal front (z=-.97) rather than inside its bulkhead.
    dock(-1.02,.39,.27)
    cylinder("Octagonal core ring",(0,-.25,0),(0,.13,0),.465,"alloy",12)
    cylinder("Window gasket",(0,.10,0),(0,.19,0),.375,"bulkhead",16)
    # Stepped curved pressure glazing, with a broad base and compact crown.
    for bottom,top,r0,r1 in [(.17,.29,.35,.30),(.29,.40,.30,.19),(.40,.44,.19,.058)]:
        n=20
        vertices=[(r*cos(i*2*pi/n),y,r*sin(i*2*pi/n))
                  for y,r in [(bottom,r0),(top,r1)] for i in range(n)]
        faces=[tuple(range(n)),tuple(reversed(range(n,2*n)))]
        faces.extend((i,i+n,(i+1)%n+n,(i+1)%n) for i in range(n))
        create("Observation dome glazing",vertices,faces,"window",0)
    for i in range(4):
        t=i*pi/2
        radial_box("Four-way transfer arm",(.58,-.055,0),(.45,.20,.24),t,"bulkhead",.033)
        radial_box("Terminal access module",(.835,-.04,0),(.27,.24,.28),t,"panel",.039)
        for x in [.55,.70]:
            radial_box("Air pressure frame",(x,-.055,0),(.035,.23,.28),t,"alloy",.007)
        radial_box("Access status lamp",(.947,.020,0),(.026,.022,.075),t,"nav",0)
    for x,z in [(-.23,.18),(.31,.16)]:
        beam("Survey mast",(x,.18,z),(x,.63,z),.024,"alloy")
        box("Mast warning light",(x,.63,z),(.026,.029,.026),"warm",0)


def mining():
    # Three open radial conveyor gantries distinguish the mining station.
    dock(-.50,.40,.28)
    cylinder("Ore sorting hub",(0,-.30,0),(0,.24,0),.386,"bulkhead",12)
    cylinder("Sorting vessel upper shield",(0,.23,0),(0,.31,0),.34,"panel",12)
    for k in range(3):
        t=k*2*pi/3
        radial_box("Conveyor deck",(.66,-.05,0),(.76,.105,.27),t,"panel",.016)
        radial_box("Raised ore loading terminal",(1.005,.34,0),(.247,.25,.29),t,"copper",.030)
        for s in [-1,1]:
            beam("Rising conveyor brace",radial_xy(.26,.035,s*.13,t),
                 radial_xy(1.02,.40,s*.13,t),.058,"bulkhead")
            beam("Conveyor overhead flange",radial_xy(.36,.20,s*.13,t),
                 radial_xy(1.02,.49,s*.13,t),.046,"alloy")
            beam("Hopper return support",radial_xy(.76,-.24,s*.135,t),
                 radial_xy(1.02,.31,s*.135,t),.038,"copper")
        for s in [-1,1]:
            for lo,hi,ylo,yhi in [(.34,.97,.10,.10),(.33,.97,-.16,-.16),(.41,.68,-.15,.18),
                                  (.68,.96,.18,-.16)]:
                beam("Open conveyor truss",radial_xy(lo,ylo,s*.148,t),
                     radial_xy(hi,yhi,s*.148,t),.039,"alloy" if ylo==yhi else "copper")
        radial_box("Hopper warning ribbon",(1.029,.469,0),(.10,.014,.22),t,"caution",0)
        radial_box("Ore transfer lamp",(1.13,.40,0),(.016,.026,.065),t,"nav",0)
    beam("Crane mast",(0,.29,.19),(0,.78,.19),.049,"bulkhead")
    beam("Crane articulated head",(0,.78,.19),(0,.70,-.26),.044,"copper")


def refinery():
    # Six tall pressure towers arranged around the central refining drum.
    dock(-.74,.41,.29)
    cylinder("Refinery process drum",(0,-.33,0),(0,.48,0),.43,"habitat",16)
    cylinder("Central roof collar",(0,.36,0),(0,.54,0),.34,"bulkhead",12)
    for i in range(6):
        a=i*pi/3
        x,z=.56*cos(a),.56*sin(a)
        ceiling=.78 if i%2 else .70
        cylinder("Pressure tower",(x,-.30,z),(x,ceiling,z),.183,"panel",12)
        for y in [-.26,-.025,.31,ceiling-.103]:
            cylinder("Pressure-vessel seam",(x,y-.026,z),(x,y+.026,z),.197,"bulkhead",12)
        cylinder("Insulated exchange stack",(x,ceiling-.035,z),(x,ceiling+.096,z),.102,"copper",10)
        cylinder("Warm status cap",(x,ceiling+.092,z),(x,ceiling+.107,z),.060,"warm",10,0)
        beam("Low fluid transfer manifold",(x*.60,-.12,z*.60),(x,-.12,z),.062,"copper")


def shipyard():
    # Rectangular open slip under tall side walls; no roof across the span.
    dock(-.80,.36,.25)
    for s in [-1,1]:
        x=s*.412
        box("Full-length shipyard side wall",(x,.25,0),(.098,.96,1.46),"alloy",.016)
        box("Internal gantry rail",(s*.35,.48,-.01),(.098,.036,1.46),"bulkhead",.006)
        for z in [-.58,-.29,0,.29,.58]:
            box("Side wall pressure panel",(s*.468,.27,z),(.028,.72,.232),"panel",.010)
            box("Side rail guide shoe",(s*.35,.44,z),(.112,.081,.083),"alloy",.011)
            box("Long-slip stiffener",(s*.356,.29,z),(.059,.85,.044),"bulkhead",.008)
        beam("Lower slip beam",(s*.36,-.23,-.70),(s*.36,-.23,.70),.078,"bulkhead")
        for z in [-.58, .52]:
            box("Clearance strip",(s*.354,.55,z),(.015,.088,.052),"caution",0)
    for z in [-.54,-.27,0,.27,.54]:
        beam("Open slipway floor bridge",(-.401,-.20,z),(.401,-.20,z),.055,"panel")
    beam("Travelling overhead crane",(-.36,.53,.43),(.36,.53,.43),.046,"alloy")
    box("Lift trolley",(.17,.49,.43),(.124,.092,.098),"copper",.010)
    box("Tall aft slip bulkhead",(0,.31,.70),(.81,.80,.100),"bulkhead",.019)
    box("Aft bulkhead counterweight",(0,.734,.70),(.79,.11,.141),"alloy",.021)
    box("Aft transfer stripe",(0,.70,.64),(.62,.020,.018),"caution",0)
    box("Berthing approach head",(0,-.08,-.68),(.49,.29,.22),"bulkhead",.031)


def fit_radius(limit):
    # Never extend farther from the nav marker than the mesh being replaced.
    bpy.context.view_layer.update()
    objects = list(bpy.context.scene.objects)
    deps = bpy.context.evaluated_depsgraph_get()
    r = max((o.matrix_world @ Vector(v)).length
            for orig in objects for o in [orig.evaluated_get(deps)] for v in o.bound_box)
    scale = limit/r
    for obj in objects:
        obj.location *= scale
        obj.scale *= scale
    bpy.context.view_layer.update()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--blend-dir", type=Path)
    p.add_argument("--out-dir", type=Path, default=ASSETS)
    args = p.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for build in [hub, research, outpost, mining, refinery, shipyard]:
        name = build.__name__
        setup()
        radius, accent = STYLES[name]
        for key, (*rgb, code) in PALETTE.items():
            MATS[key] = material(key, rgb, code)
        MATS["nav"] = material("nav", accent, .85)
        build()
        fit_radius(radius)
        export(args.out_dir / (name+".mesh"))
        if args.blend_dir:
            args.blend_dir.mkdir(parents=True, exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=str(args.blend_dir / (name+".blend")))


if __name__ == "__main__":
    main()
