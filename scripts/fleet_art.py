"""Build the Poyraz, Siper, Atlas and Ufuk scenes and actual 3D renders with Blender.

blender --background --factory-startup --python scripts/fleet_art.py
Optional: -- --blend-dir /path --ship atlas --no-render
Forward axis +Z; Warpbound uses rear socket locations documented in nozzles below.
"""
import argparse
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector as V

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from construction_art import ASSETS, MATS, beam, box, create, cylinder, export, material

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "web/assets"
SHAPE = [(-.68,-1),(.68,-1),(1,-.57),(1,.57),(.68,1),(-.68,1),(-1,.57),(-1,-.57)]


def pbr(name, rgb, code, metal, roughness, clearcoat=0.0, emission=0.0):
    mat = material(name, rgb, code)
    mat.use_nodes = True
    node = mat.node_tree.nodes.get("Principled BSDF")
    linear = tuple(x**2.2 for x in rgb)
    node.inputs["Base Color"].default_value = (*linear, 1.)
    node.inputs["Metallic"].default_value = metal
    node.inputs["Roughness"].default_value = roughness
    node.inputs["Coat Weight"].default_value = clearcoat
    node.inputs["Coat Roughness"].default_value = .25
    if emission:
        node.inputs["Emission Color"].default_value = (*linear, 1.)
        node.inputs["Emission Strength"].default_value = emission
    if code in (1.10, 1.20, 1.30):
        tex = mat.node_tree.nodes.new("ShaderNodeTexNoise")
        tex.inputs["Scale"].default_value = 870. if code == 1.20 else 1080.
        tex.inputs["Detail"].default_value = 1.1
        remap = mat.node_tree.nodes.new("ShaderNodeMapRange")
        remap.inputs["To Min"].default_value = max(.05, roughness - .05)
        remap.inputs["To Max"].default_value = roughness + .07
        mat.node_tree.links.new(tex.outputs["Fac"], remap.inputs["Value"])
        mat.node_tree.links.new(remap.outputs["Result"], node.inputs["Roughness"])
    MATS[name] = mat


def palette(kind):
    # High material codes are exclusive to these models; existing ships retain
    # the older shader ranges. RGB values are shared with Warpbound's exporter.
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()
    pbr("pearl", (.83,.88,.94), 1.10, .44, .31, .31)
    pbr("horizon_blue", (.21,.33,.48), 1.30, .50, .31, .23)
    pbr("champagne", (.90,.72,.42), 1.30, .58, .29, .27)
    pbr("carbon", (.28,.33,.38), 1.10, .40, .38, .26)
    pbr("sand", (.70,.69,.64), 1.10, .38, .37, .25)
    pbr("titanium", (.55,.64,.71), 1.20, .74, .31, .18)
    pbr("frame", (.33,.40,.46), 1.20, .69, .40, .1)
    pbr("seam", (.10,.14,.18), 1.20, .75, .34, .15)
    pbr("gold", (.97,.53,.14), 1.30, .34, .34, .23)
    pbr("teal", (.19,.60,.55), 1.30, .40, .32, .32)
    pbr("copper", (.90,.43,.26), 1.30, .48, .37, .23)
    pbr("glass", (.15,.31,.40), 1.42, .58, .16, .8)
    pbr("plasma", (.26,.88,1.0) if kind != "siper" else (.30,1.,.80), 1.54,
        .2,.21,.2, 2.30)
    pbr("lamp", (.74,.97,1.), 1.65, .1,.24,.20, 1.1)
    pbr("rednav", (1.,.23,.11), 1.65, .1,.32,.20, .8)
    pbr("greennav", (.19,.88,.54), 1.65, .1,.32,.20, .8)


def loft(name, levels, shade, bevel=.024, section=SHAPE):
    """Beveled hull loft along Warpbound's flight axis."""
    k = len(section)
    verts = [(x+ix*w, y+iy*h, z)
             for z,x,y,w,h in levels for ix,iy in section]
    fs = [tuple(reversed(range(k))), tuple(range(len(verts)-k,len(verts)))]
    for ring in range(len(levels)-1):
        for i in range(k):
            j=(i+1)%k
            fs.append((ring*k+i,ring*k+j,(ring+1)*k+j,(ring+1)*k+i))
    obj = create(name, verts, fs, shade, bevel)
    return obj


def plate(name, outline, y, thickness, shade, bevel=.014):
    # In the XZ plane, clockwise winds toward up (+Y).
    area = sum(x*outline[(i+1)%len(outline)][1] - z*outline[(i+1)%len(outline)][0]
               for i,(x,z) in enumerate(outline))
    if area>0:
        outline = outline[::-1]
    n = len(outline)
    verts = [(x,y+d,z) for d in (-thickness/2,thickness/2) for x,z in outline]
    fs = [tuple(reversed(range(n))), tuple(range(n,2*n))]
    fs += [(i,(i+1)%n,(i+1)%n+n,i+n) for i in range(n)]
    return create(name, verts, fs, shade, bevel)


def stripe(name, x, y, z, length, width, shade, yaw=0):
    o=box(name,(x,y,z),(width,.019,length),shade, .004)
    o.rotation_euler.y=yaw
    return o


def nozzles(sockets, radius, front=.21):
    for x,y,z in sockets:
        # Recess the glow a few mm from the visible rear lip and align the
        # lip's outer plane with world.rs ship_engines() for exhaust effects.
        cylinder("Machined engine bell", (x,y,z+.014), (x,y,z+front),
                 radius, "frame", 16, .012)
        cylinder("Insulating ceramic thermal collar", (x,y,z+.042),
                 (x,y,z+.104), radius*1.07, "seam", 16, .009)
        cylinder("Nozzle lip aperture", (x,y,z+.001), (x,y,z+.022),
                 radius*.83, "seam", 16, .005)
        cylinder("Active plasma throat", (x,y,z-.005), (x,y,z+.015),
                 radius*.62, "plasma", 12, .005)
        for d in [-1,1]:
            box("Engine service bolt", (x+radius*.90*d,y,z+.064),
                (.030,.055,.060), "titanium", .006)


def poyraz():
    loft("Carbon flight spine", [(-1.1,0,0,.31,.135),(-.72,0,0,.39,.166),
         (-.2,0,.00,.38,.167),(.59,0,.018,.25,.12),(1.46,0,-.038,.055,.050)],
         "carbon")
    loft("Pearl aero upper cowling", [(-.92,0,.123,.28,.075),(-.51,0,.15,.38,.085),
         (.35,0,.162,.27,.072),(.82,0,.09,.17,.06),(1.49,0,-.023,.025,.022)], "pearl", .025)
    loft("Aerodynamic canopy coaming", [(-.55,0,.171,.21,.09),(-.09,0,.227,.225,.116),
         (.33,0,.201,.178,.101),(.81,0,.105,.085,.032)], "seam", .015)
    loft("One-piece smoked cockpit canopy", [(-.47,0,.230,.174,.056),(-.08,0,.279,.183,.085),
         (.33,0,.249,.145,.071),(.73,0,.148,.049,.025)], "glass", .022)
    for side in [-1,1]:
        def mirrored(points):
            return [(side*x,z) for x,z in points]
        plate("Swept wing in ceramic composite",mirrored([(.24,.62),(.36,.55),
              (1.08,-.57),(1.13,-.81),(.71,-.97),(.29,-.60)]),
              .014,.121,"pearl",.029)
        plate("Orange wingtip contrast",mirrored([(.80,-.30),(1.08,-.57),
              (1.13,-.81),(.91,-.89),(.79,-.70)]),.071,.040,"gold",.008)
        plate("Aileron slot",mirrored([(.46,-.61),(.79,-.75),(.90,-.72),
              (.70,-.60),(.48,-.54)]),.080,.022,"seam",.005)
        stripe("Wing separation accent",side*.57,.085,-.16,.59,.035,"titanium",side*-.65)
        loft("Recessed nacelle", [(-1.13,side*.31,.035,.13,.111),(-.86,side*.31,.035,.15,.155),
             (-.38,side*.33,.065,.139,.121),(.03,side*.28,.048,.075,.078)],"titanium",.020)
        box("Vent strake", (side*.415,.111,-.54), (.035,.078,.48),"carbon",.008)
        for z in [-.68,-.56,-.44]:
            box("Waste heat vent slots",(side*.426,.172,z),(.045,.015,.048),"seam", .002)
        plate("Leading-edge intake", mirrored([(.23,.35),(.32,.17),(.39,-.09),(.28,-.16)]),
              .144,.085,"seam",.007)
        box("Navigation emitter",(side*1.035,.089,-.687),
            (.075,.025,.063),"rednav" if side<0 else "greennav", .007)
        stripe("Sport livery along canopy",side*.19,.200,.49,.343,.021,"gold",side*-.37)
    stripe("Pointer nose stripe",0,.126,.91,.37,.042,"gold")
    nozzles([(-.31,.035,-1.17),(.31,.035,-1.17)],.123)


def siper():
    loft("Deep-keel carbon pressure body", [(-1.11,0,-.03,.47,.26),(-.68,0,-.025,.60,.32),
         (0.44,0,.02,.54,.30),(.88,0,.00,.40,.24),(1.25,0,-.037,.26,.137)],
         "carbon",.041)
    loft("Titanium faceted crew cabin", [(-.91,0,.16,.33,.12),(-.56,0,.218,.43,.157),
         (.31,0,.23,.35,.14),(.75,0,.17,.28,.12),(1.18,0,.02,.205,.076)],
         "titanium",.031)
    loft("Front observation ribbon", [(.51,0,.243,.305,.079),(.79,0,.211,.29,.105),
         (1.02,0,.129,.238,.065),(1.21,0,.056,.19,.035)], "glass",.021)
    loft("Raised central landing collar", [(-.59,0,.308,.22,.096),(-.45,0,.365,.30,.107),
         (.23,0,.374,.290,.092),(.41,0,.317,.19,.064)],"teal",.024)
    box("Dorsal utility gasket",(0,.470,-.055),(.36,.054,.49),"seam",.010)
    box("Dorsal titanium access panel",(0,.501,-.055),(.288,.028,.39),"titanium",.010)
    for side in [-1,1]:
        sx=side*.61
        loft("Frontier armored service outrigger", [(-1.11,sx,-.025,.205,.192),
             (-.82,side*.66,-.013,.266,.244),(.50,side*.68,-.017,.257,.22),
             (.95,sx,-.04,.179,.135)],"teal",.035)
        loft("Outer expendable graphite rail", [(-1.02,side*.784,-.04,.11,.169),
             (-.64,side*.872,-.02,.124,.206),(.48,side*.89,-.01,.125,.18),
             (.88,side*.759,-.044,.097,.13)],"carbon",.022)
        loft("Ceramic stepped outrigger shell", [(-.91,side*.64,.12,.18,.091),
             (-.65,side*.70,.203,.219,.078),(.25,side*.70,.193,.23,.076),
             (.69,side*.652,.118,.16,.054)],"pearl",.025)
        for a,z in enumerate([-.64,-.35,-.06,.23]):
            box("External panel seam",(side*.708,.275-a*.009,z),
                 (.345,.022,.027),"seam",.005)
        for z in [-.49,.40]:
            stripe("Service lug yellow highlight",side*.86,.232,z,.12,.057,"gold")
        cylinder("Mooring bumpers",(side*.972,-.091,-.73),(side*.972,-.091,.41),
                 .032,"titanium",10,.005)
        for z in [-.57,.23]:
            box("Docking foot fairing",(side*.62,-.236,z),(.26,.137,.19),"frame",.020)
            box("Folded graphite foot",(side*.62,-.319,z),(.21,.064,.162),"seam",.014)
        box("Assignment status row",(side*.787,.163,.624),
            (.133,.027,.055),"rednav" if side<0 else "greennav",.005)
        for z in [-.56,-.30,-.04,.22]:
            box("Three-quarter thrust cooling strip",(side*.986,.054,z),(.035,.074,.104),
                "plasma",.006)
    nozzles([(-.61,-.035,-1.16),(.61,-.035,-1.16)],.167,.25)


def atlas():
    loft("Heavy-cargo structural keel", [(-1.36,0,-.086,.58,.234),(-1.09,0,-.15,.81,.36),
         (.53,0,-.16,.78,.34),(1.15,0,-.146,.51,.24),(1.37,0,-.066,.33,.181)],
         "carbon",.051)
    loft("Pressurized forward command deck", [(.19,0,.145,.44,.238),(.53,0,.204,.44,.257),
         (1.12,0,.191,.40,.230),(1.43,0,.105,.28,.111)],"sand",.039)
    loft("Raised broad modular bridge canopy", [(.43,0,.351,.385,.093),(.68,0,.381,.39,.109),
         (1.09,0,.342,.336,.103),(1.39,0,.224,.238,.063)],"glass",.020)
    for cx in [-.69,0,.69]:
        # Three independent rectangular cargo channels over the main spine.
        y=.078 if cx else .10
        box("Precision slide cargo pallet",(cx,y-.31,-.48),(.622,.26,1.48),"frame",.036)
        for z in [-1.01,-.61,-.19]:
            loft("Ribbed modular sealed container",
                 [(z-.172,cx,y,.283,.32),(z-.137,cx,y,.303,.337),
                  (z+.113,cx,y,.303,.337),(z+.155,cx,y,.270,.315)],
                 "copper" if cx else "carbon",.020)
            box("Raised longitudinal lash panel",(cx,y+.333,z),
                (.364,.033,.245),"titanium" if cx else "sand",.007)
            for offset in [-.241,.241]:
                box("Exposed attachment dog",(cx+offset,y+.315,z),(.079,.068,.117),
                    "seam",.009)
        for z in [-1.16,.066]:
            box("Graphite end-guard cowl",(cx,y,z),(.634,.775,.183),"carbon",.049)
        loft("Rear engine case", [(-1.385,cx,.02,.18,.172),(-1.24,cx,.02,.223,.203),
             (-1.02,cx,.02,.244,.220),(-.79,cx,-.06,.202,.177)],"titanium",.022)
    for side in [-1,1]:
        loft("Load-protecting outer folding beam", [(-1.13,side*.973,-.142,.132,.133),
             (-.88,side*1.040,-.137,.110,.209),(.36,side*1.055,-.143,.099,.184),
             (.60,side*.943,-.12,.099,.118)],"titanium",.021)
        for z in [-.74,-.30,.15]:
            box("Reflective whip-mark plates",(side*1.126,-.116,z),
                (.028,.115,.146),"gold",.005)
        cylinder("Hydraulics for cargo rail",(side*.940,.111,-1.11),
                 (side*.940,.111,.34),.034,"seam",8,.008)
        box("Secondary range-finding panel",(side*.36,.208,1.26),(.13,.087,.105),
            "lamp",.013)
        for z in [.61,.84]:
            box("Sealed side viewport separation",(side*.385,.303,z),(.079,.122,.034),
                "titanium",.012)
    box("Forward registration stripe",(0,.258,1.36),(.16,.021,.090),"copper",.008)
    nozzles([(-.69,.02,-1.42),(0,.02,-1.42),(.69,.02,-1.42)],.159,.25)



def kesif():
    """Ufuk K-7: layered survey saucer, split aft nacelles and sensor pod."""
    from math import cos, sin, tau

    def ellipse(levels, name, shade, segments=40):
        verts = [(rx*cos(tau*i/segments), y, z+rz*sin(tau*i/segments))
                 for y,z,rx,rz in levels for i in range(segments)]
        n = segments
        faces = [tuple(range(n)), tuple(reversed(range(len(verts)-n,len(verts))))]
        for level in range(len(levels)-1):
            j = level*n
            faces.extend((j+i, j+n+i, j+n+(i+1)%n, j+(i+1)%n) for i in range(n))
        return create(name, verts, faces, shade, 0.)

    def arc(name, start, end, inner, outer, y, thickness, shade):
        steps = 10
        outline = []
        for a,b,scale in [(start,end,outer),(end,start,inner)]:
            outline.extend((scale*.91*cos(a+(b-a)*i/steps),
                            .44+scale*.81*sin(a+(b-a)*i/steps))
                           for i in range(steps+1))
        return plate(name, outline, y, thickness, shade, .003)

    # Two offset faceted shells create a premium silhouette without changing
    # the ship's envelope or the existing exhaust transforms.
    ellipse([(-.067,.44,.37,.34),(-.045,.44,.63,.57),(.012,.44,.83,.73),
             (.056,.44,.90,.80),(.094,.44,.91,.81),(.111,.44,.878,.77)],
            "Lower pearl ceramic pressure shell", "pearl")
    ellipse([(.094,.44,.878,.77),(.106,.44,.912,.811),(.134,.44,.909,.808),
             (.154,.44,.86,.77)],
            "Titanium sensor belt", "frame")
    ellipse([(.148,.44,.859,.763),(.171,.44,.825,.731),(.208,.44,.728,.642),
             (.238,.44,.543,.507),(.255,.45,.392,.381)],
            "Dorsal layered pearl hull", "pearl")
    ellipse([(.242,.46,.314,.305),(.270,.46,.281,.272),(.305,.46,.222,.219),
             (.322,.46,.190,.202)], "Brush-polished bridge collar", "titanium", 28)
    ellipse([(.313,.48,.173,.174),(.343,.50,.151,.156),(.370,.51,.101,.111),
             (.375,.51,.076,.088)], "Smoked panoramic survey bridge", "glass", 28)
    ellipse([(.369,.49,.074,.066),(.387,.49,.071,.063),(.394,.49,.051,.039)],
            "Dorsal navigation transponder", "frame", 20)

    # Curved service panels and narrow metallic rails emphasize the separate
    # hull sections; outboard LEDs sit on the belt, not over the glass.
    for i in range(12):
        a = i*tau/12
        arc("Segmented spectral instrument shield", a+.07, a+.44, .74, .88,
            .187, .040, "titanium" if i%3 else "horizon_blue")
        if i%2==0:
            arc("Champagne alignment marking", a+.12, a+.23, .80, .866,
                .211, .008, "champagne")
        arc("Belt service lighting", a+.13, a+.29, .994, 1.008,
            .120, .012, "lamp")
    for side in [-1,1]:
        box("Flush rim position light", (side*.904,.125,.48), (.022,.032,.094),
            "rednav" if side<0 else "greennav", .008)
        stripe("Dorsal mission paint", side*.25,.251,.54,.246,.028,"horizon_blue",side*.27)

    # Long-range instrument pod under the saucer and swept engine pylons.
    loft("Ventral survey engineering hull", [(-.98,0,-.277,.104,.096),
         (-.74,0,-.289,.205,.132),(-.37,0,-.290,.246,.151),
         (.19,0,-.267,.218,.126),(.61,0,-.219,.146,.082)], "pearl", .022)
    beam("Offset dorsal-to-ventral structural spar", (0,-.27,-.32), (0,.059,.27),
         .125,"frame",.186)
    cylinder("Ventral forward instrument collar", (0,-.215,.53), (0,-.208,.638),
             .113,"titanium",28,.012)
    cylinder("Deep-space scanner aperture", (0,-.208,.632), (0,-.204,.656),
             .078,"glass",28,.008)
    for x in [-.038,0.,.038]:
        box("Scanner status emitter", (x,-.17,.653), (.018,.012,.015),"lamp",.003)

    for side in [-1,1]:
        beam("Swept bilateral propulsion pylon", (side*.162,-.24,-.57),
             (side*.657,.324,-.83), .105,"titanium",.138)
        beam("Layered pylon trailing stiffener", (side*.192,-.25,-.66),
             (side*.648,.302,-.925), .069,"carbon",.102)
        loft("Oval long-range warp nacelle", [(-1.261,side*.680,.362,.107,.091),
             (-1.13,side*.681,.365,.142,.090),(-.91,side*.685,.371,.149,.096),
             (-.47,side*.689,.363,.136,.092),(-.24,side*.696,.361,.103,.072),
             (-.18,side*.692,.361,.075,.057)],"pearl",.018)
        loft("Inset nacelle service panel", [(-1.17,side*.690,.418,.085,.049),
             (-1.02,side*.693,.435,.109,.036),(-.50,side*.701,.431,.099,.039),
             (-.265,side*.696,.422,.064,.026)],"horizon_blue",.014)
        box("Recessed warp channel",
            (side*.817,.370,-.77),(.023,.049,.710),"seam",.009)
        for j in range(8):
            box("Visible segmented propulsion channel",
                (side*.833,.373,-1.05+j*.079),(.018,.024,.058),"plasma",.005)
        stripe("Nacelle identifier stripe",side*.704,.472,-.44,.18,.025,"champagne")
        box("Tail running lamp",(side*.698,.435,-1.195),(.055,.026,.079),"lamp",.007)
    nozzles([(-.680,.362,-1.280),(.680,.362,-1.280)],.102,.16)


def area(name, pos, energy, size, color):
    light=bpy.data.lights.new(name,"AREA")
    light.energy=energy
    light.shape="DISK"
    light.size=size
    light.color=color
    obj=bpy.data.objects.new(name, light)
    bpy.context.scene.collection.objects.link(obj)
    obj.location=pos
    obj.rotation_euler=(-V(pos)).to_track_quat("-Z","Y").to_euler()


def studio(ship):
    scene=bpy.context.scene
    scene.render.engine="CYCLES"
    scene.cycles.device="CPU"
    scene.cycles.samples=24
    scene.cycles.seed=817
    scene.cycles.use_denoising=True
    scene.render.film_transparent=True
    scene.render.resolution_x=512
    scene.render.resolution_y=512
    scene.render.resolution_percentage=100
    scene.render.image_settings.file_format="PNG"
    scene.render.image_settings.color_mode="RGBA"
    scene.render.image_settings.color_depth="8"
    scene.view_settings.view_transform="AgX"
    scene.world=bpy.data.worlds.new("Deep-space bounce lighting")
    scene.world.use_nodes=True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value=(.18,.26,.37,1)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value=.31
    area("Large neutral softbox",(-3.5,5.,4.),530,4.2,(.92,.97,1.))
    area("Warm forward plate key",(2.,3.1,4.8),390,3.7,(1.,.88,.77))
    area("Cyan engine rim",(2.,3.2,-4.4),660,3.5,(.52,.79,1.))
    area("Soft floor bounce",(.7,-2.8,1.2),105,3.5,(.61,.72,.86))
    data=bpy.data.cameras.new("Shipyard orthographic camera")
    cam=bpy.data.objects.new("Shipyard orthographic camera",data)
    scene.collection.objects.link(cam)
    cam.location=V((6.4,4.7,6.8)) if ship=="kesif" else (V((6.7,4.3,4.9)) if ship!="atlas" else V((7.3,4.1,5.1)))
    # Keep the game-space +Y vertical (Blender's default track helper uses a
    # Z-up reference, which makes a +Z-forward ship unhelpfully vertical).
    sight=(-cam.location).normalized()
    right=sight.cross(V((0,1,0))).normalized()
    up=right.cross(sight)
    cam.rotation_euler=Matrix((right,up,-sight)).transposed().to_euler()
    data.type="ORTHO"
    data.ortho_scale=3.42 if ship!="atlas" else 3.70
    scene.camera=cam
    return scene


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--blend-dir", type=Path)
    parser.add_argument("--ship", choices=("poyraz","siper","atlas","kesif"))
    parser.add_argument("--no-render", action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    for ship, generate in [("poyraz",poyraz),("siper",siper),("atlas",atlas),("kesif",kesif)]:
        if args.ship and args.ship!=ship:
            continue
        palette(ship)
        generate()
        export(ASSETS/(ship+".mesh"))
        scene=studio(ship)
        scene.render.filepath=str(ICONS/("ship-"+ship+".png"))
        if args.blend_dir:
            args.blend_dir.mkdir(parents=True,exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=str(args.blend_dir/(ship+".blend")))
        if not args.no_render:
            bpy.ops.render.render(write_still=True)


if __name__=="__main__":
    main()
