"""Author and export Warpbound's two construction meshes inside Blender.

blender --background --factory-startup --python scripts/construction_art.py
Optional: -- --blend-dir /somewhere to save the editable Blender scenes.
"""
import argparse
from array import array
from math import cos, pi, sin
from pathlib import Path
import struct
import sys

import bpy
from mathutils import Vector

ASSETS = Path(__file__).resolve().parents[1] / "crates/warpbound/assets"
V = Vector
MATS = {}


def material(name, rgb, code=0.0):
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1.0)
    mat["warpbound_color"] = [*rgb, code]
    return mat


def setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()
    for name, rgb, code in [
        ("steel", (.49, .55, .59), 0), ("graphite", (.21, .26, .30), 0),
        ("skin", (.64, .67, .67), 0), ("seam", (.30, .35, .39), 0),
        ("rail", (.34, .41, .46), 0), ("heat", (.48, .29, .20), 0),
        ("warning", (.95, .53, .12), 0), ("black", (.10, .12, .13), 0),
        ("port", (.12, .34, .40), 0), ("lamp", (1.0, .53, .11), .9),
    ]:
        MATS[name] = material(name, rgb, code)


def create(name, vertices, faces, shade, bevel):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.data.materials.append(MATS[shade])
    if bevel > 0:
        mod = obj.modifiers.new("Machined edges", "BEVEL")
        mod.width = bevel
        mod.segments = 1
        mod.affect = "EDGES"
    return obj


def box(name, center, size, shade, bevel=None):
    w, h, d = [a / 2 for a in size]
    obj = create(name, [(-w,-h,-d),(w,-h,-d),(w,h,-d),(-w,h,-d),
                        (-w,-h,d),(w,-h,d),(w,h,d),(-w,h,d)],
                 [(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),
                  (2,3,7,6),(3,0,4,7)], shade,
                 min(size) * .12 if bevel is None else bevel)
    obj.location = center
    return obj


def beam(name, start, end, width, shade, height=None):
    a, b = V(start), V(end)
    span = b - a
    part = box(name, (a + b) / 2, (width, height or width, span.length), shade)
    part.rotation_euler = span.to_track_quat("Z", "Y").to_euler()
    return part


def cylinder(name, start, end, radius, shade, sides=10, bevel=None):
    a, b = V(start), V(end)
    h = (b-a).length / 2
    pts = [(radius*cos(i*2*pi/sides), radius*sin(i*2*pi/sides), z)
           for z in (-h, h) for i in range(sides)]
    fs = [tuple(reversed(range(sides))), tuple(range(sides, 2*sides))]
    for i in range(sides):
        j = (i+1)%sides
        fs.append((i, j, j+sides, i+sides))
    part = create(name, pts, fs, shade, radius * .11 if bevel is None else bevel)
    part.location = (a + b) / 2
    part.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
    return part


def hatch(center, size, orientation="x"):
    x, y, z = center
    width, height, depth = size
    box("Recessed hatch flange", center, size, "graphite")
    inset = (x, y, z - depth*.49) if orientation == "z" else (x, y+height*.49, z)
    box("Bolted access plate", inset, (width*.77, height*.71, depth*.72), "seam")


def collar(z, corners, end):
    for i, (x, y) in enumerate(corners):
        nx, ny = corners[(i+1)%len(corners)]
        beam("Octagonal dock frame", (x,y,z), (nx,ny,z), .066, "steel")
        box("Reinforced node", (x,y,z), (.10,.10,.10), "graphite")
        if end and i % 2 == 0:
            box("Worksite beacon", (x*1.044,y*1.06,z), (.09,.054,.070), "lamp")


def station():
    # Rotating outer scaffold around a habitable pressure module. Only on the
    # starboard-forward arc do replacement hull sections cover the skeleton.
    corners = [(.92,-.10),(.80,.24),(.50,.43),(-.50,.43),(-.80,.24),
               (-.92,-.10),(-.67,-.41),(.67,-.41)]
    collars = [-.91, -.51, .30, .79]
    for index, z in enumerate(collars):
        if index == 3:
            continue  # an end ring has not yet been closed
        collar(z, corners, index == 0)
    for i, (x, y) in enumerate(corners):
        nx, ny = corners[(i+1)%len(corners)]
        if i not in (2, 3):
            beam("Primary longitudinal spine", (x,y,-.94), (x,y,.79), .064, "steel")
        for k, (a, b) in enumerate(zip(collars, collars[1:])):
            if (k == 2 and i in (2,3,4)) or (k == 1 and i in (0,7)):
                continue
            beam("Diagonal temporary brace", (x,y,a), (nx,ny,b),
                 .036, "warning" if i in (1,4,5,6) else "rail")
            if k == 0 and i in (1,4,5,7):
                beam("Counter-brace", (nx,ny,a), (x,y,b), .029, "seam")
    for i in [0,1,6,7]:
        x, y = corners[i]
        nx, ny = corners[(i+1)%len(corners)]
        beam("Partially fitted end ring", (x,y,.79), (nx,ny,.79), .065, "steel")
        box("New work light", (x*1.05,y*1.07,.81), (.073,.050,.071), "lamp")
    cylinder("Pressure module", (-.07,-.10,-.67), (-.07,-.10,.47), .335, "skin", 12)
    cylinder("Aft utility sleeve", (-.07,-.10,.36), (-.07,-.10,.70), .27, "seam", 12)
    for z in [-.70, -.40, .05, .44]:
        cylinder("Module clamp band", (-.07,-.10,z-.04), (-.07,-.10,z+.04),
                 .356, "graphite", 12)
    for side in [-1,1]:
        x = side*.40
        cylinder("Life support plumbing", (x,-.24,-.66), (x,-.24,.18), .045, "heat")
        cylinder("Supply line", (x,-.13,-.66), (x,-.13,.26), .027, "rail")
        for z in [-.58,-.29,.05,.16]:
            box("Pipe clamp", (x,-.18,z), (.103,.16,.046), "graphite")
    # Pressurised aperture remains clear inside a striped terminal ring.
    for i in range(10):
        angle = i*2*pi/10
        x, y = cos(angle)*.255-.07, sin(angle)*.255-.10
        c = box("Airlock hazard marks", (x,y,-.753), (.11,.052,.032),
                "warning" if i % 2 else "black")
        c.rotation_euler.z = angle+pi/2
    cylinder("Dark airlock recess", (-.07,-.1,-.724), (-.07,-.1,-.713), .202, "black", 14)
    for x in [-.42,.28]:
        box("Airlock guidance light", (x,-.13,-.725), (.065,.060,.05), "lamp")
    # Installed panels are irregular by design; the broad open trusses remain.
    for z, depth in [(-.26,.42),(.10,.24),(.38,.20)]:
        panel = box("Partial upper hull skin", (.64,.338,z), (.32,.048,depth), "skin")
        panel.rotation_euler.z = -.50
        stripe = box("Seamed hull panel", (.69,.362,z), (.12,.020,depth*.72), "seam")
        stripe.rotation_euler.z = -.50
    for z in [-.41,-.10,.23]:
        box("Loaded utility pod", (.68,-.31,z), (.24,.185,.25), "graphite")
        box("Utility pod face", (.685,-.24,z), (.22,.071,.25), "seam")
        for x in [.62,.76]:
            box("Utility pod warning clasp", (x,-.195,z), (.032,.040,.20), "warning")
    # A free-standing gantry is holding a plate still waiting to be mounted.
    beam("Assembly crane mast", (-.86,.05,.18), (-.86,.80,.18), .067, "warning")
    beam("Assembly crane arm", (-.92,.80,.18), (.31,.80,.18), .057, "warning")
    beam("Gantry support", (-.88,.37,.18), (-.54,.80,.18), .049, "seam")
    box("Crane trolley", (.20,.80,.18), (.14,.105,.10), "graphite")
    for z in [.14,.22]:
        beam("Hoist cable", (.20,.76,z), (.29,.53,z), .013, "black")
    panel = box("Slung replacement deck plate", (.29,.52,.18), (.43,.056,.28), "skin")
    panel.rotation_euler.z = .18


def work_pallet(x, z, height, shade="graphite"):
    box("Twin skid pallet", (x,-7.72,z), (4.8,.62,4.6), "rail")
    for dx in [-1.65,1.65]:
        box("Recessed pallet foot", (x+dx,-8.03,z), (.63,.35,4.5), "black")
    box("Staged load", (x,-7.35+height/2,z), (4.16,height,3.83), shade)
    box("Beveled transport case lid", (x,-7.35+height,z), (4.30,.24,3.99), "seam")
    for dx in [-1.37,1.37]:
        box("Tension strap over top", (x+dx,-7.18+height,z), (.24,.11,4.03), "warning")
        for dz in [-1.99,1.99]:
            box("Tension strap face", (x+dx,-7.33+height/2,z+dz),
                (.24,height+.09,.11), "warning")
    box("Case service indicator", (x,-6.75,z-1.965), (.58,.22,.09), "lamp")


def hangar():
    # Inbound central landing lane; one side has newly attached pressure-resisting
    # wall cassettes, the other is still open to space beneath the service crane.
    for i in range(-7, 9):
        z = i*6.
        box("Central deck segment", (0,-8.26,z), (15.35,.76,5.86), "graphite")
        for x in [-.25,.25]:
            box("Temporary lines on deck", (x,-7.865,z), (.065,.035,1.75), "seam", 0)
        for side in [-1,1]:
            x = side*7.73
            box("Safety rail base", (x,-7.95,z), (.55,.22,5.94), "black")
            for j in range(5):
                box("Warning stripe insert", (x,-7.81,z-2.46+j*1.20),
                    (.39,.095,.65), "warning", .012)
            box("Exposed cross-floor frame", (side*13,-8.52,z), (11.1,.74,.66), "rail")
    for side in [-1,1]:
        box("Floor main I-beam", (side*17.7,-8.54,3.), (1.02,1.08,94.), "graphite")
        box("Bottom structural seam", (side*17.7,-8.05,3.), (1.22,.24,94.), "steel")
        box("Upper crane rail", (side*16.8,9.2,3.), (.76,.92,94.), "graphite")
        for z in [-39.,-23.,-7.,9.,25.,41.,52.]:
            beam("Tapered hangar rib", (side*17.7,-8.4,z),
                 (side*17.15,7.8,z), 1.10, "steel", .78)
            beam("Roof's unfinished bevel frame", (side*17.15,7.8,z),
                 (side*11.2,11.8,z), .82, "seam")
            box("Fastener rib collar", (side*17.45,-5.8,z),
                (1.55,.68,1.41), "warning")
            box("Caged work lamp", (side*11.3,11.35,z),
                (1.30,.30,.54), "lamp")
        for z in [-37.,-21.,-5.,11.,27.]:
            beam("Exposed diagonal bay brace", (side*17.75,-7.3,z),
                 (side*17.18,7.4,z+12.5), .39, "rail")
    for z in [-39.,-23.,-7.,9.,25.,41.,52.]:
        box("Roof cross member", (0,11.8,z), (22.9,.72,.84), "steel")
        for x in [-5.4,5.4]:
            box("Work light rail housing", (x,11.21,z), (2.25,.58,.57), "black")
            box("Amber luminaire", (x,10.87,z), (1.94,.17,.46), "lamp")
    # Asymmetric stages of completion leave the hangar unmistakably unfinished.
    for z, width in [(7.,11.4),(21.,12.7),(34.,8.6)]:
        box("Pressure wall segment", (-17.15,-4.1,z), (.44,7.1,width), "skin")
        box("Wall outer reinforcement", (-16.78,-4.4,z), (.45,1.4,width*.84), "seam")
        for db in [-.29,.29]:
            box("Unsealed wall frame strip", (-16.9,-4.1,z+db*width),
                (.30,6.5,.32), "steel")
    for z in [21.,33.]:
        plate = box("Short ceiling cassette", (-8.3,11.24,z),
                    (7.1,.33,9.5), "skin")
        plate.rotation_euler.y = .064
    for dx in [-2.,-.5,.7]:
        cylinder("Exposed roof conduit", (-10.4+dx,10.63,-9.),
                 (-10.4+dx,10.63,37.), .12, "heat", 8)
    for x,z,h,shade in [(-12.,12.,1.8,"seam"),(-11.8,22.,2.6,"graphite"),
                        (12.4,17.,2.3,"rail"),(13.1,31.,3.1,"seam"),
                        (12.1,45.,1.8,"graphite")]:
        work_pallet(x,z,h,shade)
    for x in [12.,13.05,14.1]:
        cylinder("Replacement beam shipment", (x,-7.35,34.), (x,-7.35,41.4),
                 .32, "rail", 8)
    # Off-axis hoist never blocks the approach corridor or pilot navigation.
    beam("Temporary travelling crane beam", (7.8,9.25,28.), (17.3,9.25,28.),
         .59, "warning", .75)
    box("Crane motor", (10.9,8.99,28.), (1.86,.94,1.46), "graphite")
    for dz in [-.76,.76]:
        beam("Lifting cable", (10.9,8.50,28.+dz), (11.55,3.7,28.+dz),
             .050, "steel")
    cage = box("Suspended replacement airlock plate", (11.55,3.65,28.),
               (5.15,.30,3.20), "skin")
    cage.rotation_euler.z = .12
    for x in [-13.,-7.,7.,13.]:
        box("Unsealed structural wall post", (x,0.,52.), (1.0,16.4,1.), "steel")
        beam("Back wall bracing", (x,-7.6,52.), (x*.58,7.5,52.), .39, "rail")
    box("Deck-end hazard rail", (0,-2.8,51.5), (35.,.64,1.), "warning")
    for i in range(-8,9):
        box("Rail marker", (i*2.0,-2.8,50.94), (.92,.60,.16), "black", .032)


def export(path):
    dg = bpy.context.evaluated_depsgraph_get()
    vertices = []
    indices = array("H")
    lookup = {}
    for obj in sorted(bpy.context.scene.objects, key=lambda o: o.name):
        evaluated = obj.evaluated_get(dg)
        mesh = evaluated.to_mesh()
        mesh.calc_loop_triangles()
        transform = evaluated.matrix_world
        normals = transform.to_3x3().inverted().transposed()
        shade = tuple(obj.data.materials[0]["warpbound_color"])
        for tri in mesh.loop_triangles:
            n = tuple((normals @ mesh.polygons[tri.polygon_index].normal).normalized())
            for idx in tri.vertices:
                xyz = tuple(transform @ mesh.vertices[idx].co)
                data = (*xyz, *n, *shade)
                key = tuple(round(f, 6) for f in data)
                if key not in lookup:
                    lookup[key] = len(vertices)
                    vertices.append(data)
                indices.append(lookup[key])
        evaluated.to_mesh_clear()
    assert 0 < len(vertices) < 65536 and len(indices) % 3 == 0
    if sys.byteorder != "little":
        indices.byteswap()
    with path.open("wb") as out:
        out.write(struct.pack("<I", len(vertices)))
        out.write(b"".join(struct.pack("<10f", *v) for v in vertices))
        out.write(indices.tobytes())
    print(f"{path}: {len(vertices)} vertices, {len(indices)//3} triangles")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--blend-dir", type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    for name, build in [("construction_station", station), ("construction_hangar", hangar)]:
        setup()
        build()
        export(ASSETS / (name+".mesh"))
        if args.blend_dir:
            args.blend_dir.mkdir(parents=True, exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=str(args.blend_dir / (name+".blend")))


if __name__ == "__main__":
    main()
