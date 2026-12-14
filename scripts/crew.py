"""blender -b --factory-startup -P scripts/crew.py
Generate a segmented pressure suit in its bind pose. Blender Y faces forward.
The integer part of color.a selects a joint in CREW.VS; tenths select the finish.
"""
import bpy
from math import tau, sin, cos
from pathlib import Path
from struct import pack

root = Path(__file__).resolve().parents[1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.context.preferences.filepaths.save_version = 0
scene = bpy.context.scene
data, indices = {}, []
palette = {}

def paint(name, rgb, finish=0):
    c = tuple(v/255 for v in bytes.fromhex(rgb))
    m = bpy.data.materials.new(name)
    m.diffuse_color = (*[v**2.2 for v in c], 1)
    palette[m] = (*c, finish/10)
    return m

suit = paint("Indigo twill", "3f5470")
rubber = paint("Flex seals", "172134")
plate = paint("Porcelain", "e0e8ed")
steel = paint("Alloy", "8799af")
rescue = paint("Duty colour", "ff851a", 1)
tape = paint("Reflector", "fff5cc", 2)
glass = paint("Face shield", "102439", 3)
glow = paint("Telemetry", "50faff", 4)

def joint(index, name):
    global group, bone
    bone = index
    group = bpy.data.collections.new(name)
    scene.collection.children.link(group)

def loft(m, x, rings, sides=12, square=False):
    # Each cross-section is (height, half-width, half-depth, forward offset).
    vertices, faces = [], []
    for i,(h,w,d,z) in enumerate(rings):
        for k in range(sides):
            a = tau*(k+.5)/sides
            dx,dz = cos(a),sin(a)
            r = max(abs(dx),abs(dz)) if square else 1
            vertices.append((x+w*dx/r,z+d*dz/r,h))
            if i:
                u = (i-1)*sides+k
                v = (i-1)*sides+(k+1)%sides
                faces.append((u,v,v+sides,u+sides))
    faces += [list(reversed(range(sides))), list(range(len(vertices)-sides,len(vertices)))]
    mesh = bpy.data.meshes.new(m.name)
    mesh.from_pydata(vertices,[],faces)
    mesh.update()
    obj = bpy.data.objects.new(m.name,mesh)
    mesh.materials.append(m)
    group.objects.link(obj)
    for tri in mesh.loop_triangles:
        nx,ny,nz = tri.normal
        for idx in reversed(tri.vertices):
            px,py,pz = mesh.vertices[idx].co
            cr,cg,cb,finish = palette[m]
            key = (px,pz,py,nx,nz,ny,cr,cg,cb,bone+finish)
            indices.append(data.setdefault(key,len(data)))

def band(m,x,h,z,w,d,height):
    loft(m,x,[(h-height/2,w,d,z),(h+height/2,w,d,z)],8,True)

joint(0,"01 | Harness and suit")
loft(suit,0,[(.845,.126,.085,0),(.92,.178,.125,-.01),(1.055,.146,.102,0),
             (1.32,.196,.135,.01),(1.422,.201,.105,.01),(1.485,.097,.079,.01)])
loft(rescue,0,[(1.046,.164,.124,0),(1.29,.207,.145,.013),(1.398,.215,.13,.01),(1.464,.136,.099,0)])
loft(tape,0,[(1.119,.183,.139,0),(1.16,.188,.141,0)])
band(rubber,0,1.277,.15,.012,.009,.343)
band(rubber,0,1.014,0,.161,.119,.071)
band(steel,0,1.015,.125,.044,.008,.046)
band(rubber,0,1.286,-.157,.123,.052,.29)
band(steel,0,1.29,-.206,.105,.016,.24)
band(glow,0,1.34,-.224,.073,.006,.017)
for s in (-1,1):
    band(tape,s*.109,1.325,.132,.021,.009,.197)
    band(rubber,s*.164,1.006,0,.037,.078,.104)
band(rubber,.064,1.294,.155,.038,.012,.054)
band(glow,.064,1.298,.169,.026,.005,.013)
joint(1,"02 | Helmet")
loft(rubber,0,[(1.434,.109,.097,0),(1.561,.083,.09,0)])
loft(steel,0,[(1.472,.125,.108,0),(1.502,.112,.105,0)])
loft(plate,0,[(1.509,.081,.098,.023),(1.557,.123,.126,.019),(1.681,.135,.137,.012),
              (1.739,.116,.12,.01),(1.782,.069,.072,.01),(1.79,.029,.037,.012)],16)
loft(glass,0,[(1.556,.071,.056,.107),(1.601,.113,.082,.088),(1.684,.12,.078,.084),
              (1.703,.108,.07,.079)],16)
for s in (-1,1):
    band(rubber,s*.128,1.614,0,.022,.055,.111)
    band(rescue,s*.15,1.616,0,.011,.046,.074)
    band(glow,s*.158,1.632,.02,.005,.015,.024)
    x = s*.101
    b = 2 if s<0 else 7
    label = "L" if s<0 else "R"
    joint(b,label+" thigh")
    loft(suit,x,[(.44,.067,.074,0),(.54,.071,.084,0),(.761,.096,.109,0),(.916,.089,.097,0)])
    band(steel,x+s*.079,.697,0,.022,.063,.144)
    band(rubber,x,.611,0,.077,.09,.033)
    joint(b+1,label+" shin")
    loft(rubber,x,[(.091,.052,.058,0),(.308,.069,.085,-.014),(.468,.074,.079,0),(.521,.058,.064,0)])
    loft(suit,x,[(.167,.067,.075,0),(.35,.079,.087,-.008),(.41,.072,.081,0)])
    band(tape,x,.245,-.008,.069,.078,.034)
    loft(steel,x,[(.398,.053,.033,.066),(.466,.071,.044,.067),(.524,.055,.031,.064)],8,True)
    joint(b+2,label+" boot")
    band(rubber,x,.019,.055,.075,.138,.038)
    loft(steel,x,[(.036,.072,.134,.055),(.085,.071,.131,.052),(.126,.064,.083,.003),(.172,.063,.071,0)],8,True)
    band(rubber,x,.084,.15,.067,.041,.043)
    x = s*.239
    joint(b+3,label+" upper sleeve")
    loft(suit,x,[(1.092,.055,.061,0),(1.245,.071,.076,0),(1.395,.078,.081,0),(1.446,.051,.051,0)])
    loft(rescue,x,[(1.306,.079,.084,0),(1.406,.083,.083,0),(1.46,.039,.054,0)])
    band(tape,x,1.282,0,.071,.076,.031)
    joint(b+4,label+" gauntlet")
    loft(rubber,x,[(.799,.042,.056,0),(.94,.057,.061,0),(1.091,.063,.06,0),(1.147,.049,.057,0)])
    band(steel,x,.944,0,.054,.057,.105)
    band(rescue,x,.883,0,.052,.058,.028)
    loft(rubber,x,[(.713,.034,.047,.011),(.748,.052,.062,.013),(.847,.042,.051,0)])
    band(rubber,x-s*.043,.797,.047,.018,.024,.062)
    if s<0:
        band(rubber,x-.056,.951,0,.015,.068,.116)
        band(glow,x-.073,.954,0,.005,.046,.08)
    else:
        band(rubber,x,.784,.094,.018,.058,.021)
        band(glow,x,.784,.238,.014,.105,.014)

assert len(data)<65536
with (root/"crates/warpbound/assets/crew.mesh").open("wb") as out:
    out.write(pack("<I",len(data)))
    for vertex in data:
        out.write(pack("<10f",*vertex))
    out.write(pack("<%dH"%len(indices),*indices))
print("crew",len(data),len(indices)//3)
bpy.ops.wm.save_as_mainfile(filepath=str(root/"scripts/crew.blend"),compress=True)
