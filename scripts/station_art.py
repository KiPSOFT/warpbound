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


def hub():
    dock()
    deck(0,-.055,.05,1.27,.79,.46)
    for side in [-1,1]:
        cylinder("Transfer throat", (side*.16,.02,.14), (side*.85,.02,.14), .116, "bulkhead", 8)
        deck(side*.68,-.035,.11,.77,.34,.32,"habitat")
        for z in [-.23,.12,.44]:
            box("Freight bay seal", (side*.68,-.04,z), (.38,.37,.050), "bulkhead", .014)
        box("Traffic guidance", (side*.67,.15,-.28), (.19,.016,.041), "caution", 0)
    box("Raised loading spine", (0,.204,-.24), (.61,.074,.42), "panel", .022)
    for s in [-1,1]:
        for z in [-.39,-.23,-.06]:
            beam("Cargo sill stiffener",(s*.17,.265,z),(s*.38,.16,z),.045,"bulkhead")
        for j in range(6):
            box("Freight machinery ventilation", (s*.818,.077,.27+j*.033),
                (.035,.118,.013), "bulkhead", 0)
        beam("Underslung freight rail",(s*.43,-.246,-.47),(s*.43,-.246,.60),.069,"bulkhead")
    box("Traffic control bridge", (0,.31,.25), (.49,.22,.46), "bulkhead", .048)
    box("Dark control glazing", (0,.35,.012), (.39,.081,.035), "window", .010)
    beam("Signal mast", (.17,.41,.25), (.17,.60,.25), .034, "bulkhead")
    box("Restricted airspace beacon", (.17,.60,.25), (.025,.026,.025), "warm", 0)


def research():
    dock(-.69,.47,.32)
    cylinder("Ribbed research tunnel", (0,-.045,-.53),(0,-.045,.57),.232,"panel",12)
    for z in [-.40,-.18,.09,.38]:
        cylinder("Sealed laboratory collar",(0,-.045,z-.022),(0,-.045,z+.022),.251,"bulkhead",12)
    for x in [-.16,.16]:
        beam("Underdeck equipment rail",(x,-.22,-.46),(x,-.22,.57),.052,"alloy")
    for s in [-1,1]:
        beam("Array boom", (s*.23,.01,.18),(s*1.03,.01,.18),.048,"alloy")
        solar(.015,s*.42,s*1.10,.20,.34)
    cylinder("Laboratory spine", (0,.10,.18),(0,.10,.85),.23,"habitat",12)
    # Nested segmented reflector profile and a feed mast, not a luminous disk.
    for i in range(12):
        a,b=i*pi/6,(i+1)*pi/6
        p=(.34*cos(a),.53,.34*sin(a)+.24)
        q=(.34*cos(b),.53,.34*sin(b)+.24)
        surface = [p,q,(.112*cos(b),.34,.112*sin(b)+.24),
                       (.112*cos(a),.34,.112*sin(a)+.24)]
        create("Survey reflector segment", surface + [(x,y-.018,z) for x,y,z in surface],
               [(0,1,2,3),(7,6,5,4),(1,0,4,5),(2,1,5,6),(3,2,6,7),(0,3,7,4)],
               "panel", 0)
        beam("Reflector edge",p,q,.026,"alloy")
    cylinder("Reflector feed", (0,.27,.24),(0,.68,.24),.035,"copper")
    box("Survey sensor", (0,.68,.24),(.104,.093,.094),"bulkhead",.016)


def outpost():
    dock(-.64,.44,.28)
    cylinder("Outpost pressure tube",(0,-.04,-.46),(0,-.04,.59),.22,"panel",10)
    for z in [-.34,-.06,.25,.51]:
        cylinder("Field replacement brace",(0,-.04,z-.024),(0,-.04,z+.024),.249,"bulkhead",10)
    box("Air intake service bank",(0,.16,.03),(.29,.094,.33),"alloy",.028)
    cylinder("Habitation drum", (-.25,.04,.22),(-.62,.04,.22),.26,"habitat",10)
    deck(.37,-.12,.11,.46,.31,.25,"bulkhead")
    for q in [-.30,.18]:
        beam("Outpost lower chassis",(-.58,-.22,q),(.61,-.22,q),.055,"bulkhead")
    for x,y in [(-.35,.52),(.32,.31)]:
        beam("Search-and-rescue antennas",(x,.08,.28),(x,y,.28),.029,"alloy")
        box("Position light",(x,y,.28),(.032,.032,.032),"warm",0)


def mining():
    dock(-.71,.49,.31)
    deck(0,.01,.09,1.02,.56,.36,"bulkhead")
    for s in [-1,1]:
        x=s*.62
        beam("Ore conveyor support",(0,-.12,.25),(x,-.12,.25),.092,"bulkhead")
        deck(x,-.10,.28,.70,.39,.29,"panel")
        for z in [.06,.28,.50]:
            box("Replaceable ore hopper", (x,.12,z),(.31,.24,.18),"copper",.039)
            box("Warning strip", (x,.151,z-.092),(.21,.024,.010),"caution",0)
    beam("High unloading boom",(0,.14,.43),(0,.70,.43),.082,"bulkhead")
    beam("Bucket crane I-beam",(0,.70,.46),(0,.70,-.34),.072,"alloy")
    beam("Crane diagonal",(0,.42,.43),(0,.70,-.02),.045,"copper")
    beam("Handling cable",(0,.69,-.27),(0,.30,-.27),.017,"shadow")


def refinery():
    dock(-.73,.45,.31)
    deck(0,-.02,.10,1.09,.52,.40,"bulkhead")
    for s in [-1,1]:
        x=s*.44
        cylinder("Process vessel",(x,-.11,-.33),(x,-.11,.68),.195,"panel",10)
        for z in [-.28,.08,.54]:
            cylinder("Vessel weld collar",(x,-.11,z-.02),(x,-.11,z+.02),.207,"bulkhead",10)
        cylinder("Thermal return line",(x,.14,-.26),(x,.14,.59),.036,"copper",8)
        for z in [0,.40]:
            beam("Fuel manifold",(s*.15,.12,z),(x,.12,z),.046,"copper")
    for z in [-.17,.17,.52]:
        cylinder("Heat-exchange stack",(0,.18,z),(0,.59,z),.095,"bulkhead",8)
        box("Stack status lamp",(0,.57,z-.09),(.055,.042,.013),"warm",0)


def shipyard():
    dock(-.78,.43,.30)
    box("Service airlock housing",(0,-.09,-.42),(.53,.28,.39),"panel",.047)
    for s in [-1,1]:
        beam("Separated keel track",(s*.28,-.23,-.40),(s*.28,-.23,.77),.086,"bulkhead")
    for z in [-.18,.46,.73]:
        beam("Open slipway floor bridge",(-.60,-.22,z),(.60,-.22,z),.061,"panel")
    for s in [-1,1]:
        x=s*.62
        deck(x,-.11,.26,.97,.27,.32,"bulkhead")
        for z in [-.53,-.02,.54]:
            beam("Slipway tower",(x,-.18,z),(x,.38,z),.063,"alloy")
            beam("Maintenance bridge",(s*.25,.36,z),(x,.36,z),.054,"bulkhead")
        for a,b in [(-.53,-.02),(-.02,.54)]:
            beam("Open slip frame diagonal",(x,.32,a),(x,-.12,b),.042,"panel")
        beam("Crane runway",(x,.38,-.53),(x,.38,.61),.060,"alloy")
    beam("Travelling lift",( -.62,.39,.54),(.62,.39,.54),.073,"alloy")
    box("Lift trolley",(.16,.35,.54),(.18,.122,.14),"copper",.013)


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
