//! Client-side walking camera. Positions are ship-local scene units (10 per
//! metre), never transmitted as the pilot's flight position.
use yorunge_core::{math::{Basis, Vec3}, PilotState};
use yorunge_core::flight::AutopilotStage;

#[derive(Clone, Copy)]
pub struct Layout {
    pub mesh: &'static str,
    pub half_width: f64,
    pub half_length: f64,
    pub bays: usize,
    pub accent: [f32; 3],
}
impl Layout {
    pub fn for_ship(id: &str) -> Self {
        let (mesh, half_width, half_length, bays, accent) = match id {
            "yuk_gemisi" => ("deck_kervan", 26., 46., 4, [0.89, 0.61, 0.32]),
            "madenci" => ("deck_kazici", 25., 40., 3, [0.94, 0.68, 0.24]),
            "poyraz" => ("deck_poyraz", 23., 36., 3, [0.94, 0.39, 0.16]),
            "siper" => ("deck_siper", 30., 50., 4, [0.21, 0.81, 0.70]),
            "atlas" => ("deck_atlas", 37., 65., 5, [0.86, 0.52, 0.30]),
            "kesif" => ("deck_ufuk", 40., 59., 5, [0.39, 0.73, 1.]),
            _ => ("deck_kirlangic", 20., 29., 2, [0.27, 0.77, 0.93]),
        };
        Self { mesh, half_width, half_length, bays, accent }
    }
}

#[derive(Clone)]
pub struct DeckWalk {
    pub layout: Layout,
    pub pos: Vec3,
    // A walk belongs to the state in which it began; docking/undocking or
    // changing ship returns the player to the controls before switching scenes.
    berth: Option<String>,
    yaw: f64,
    pitch: f64,
    last: Option<(f64, f64)>,
    dragging: bool,
    pub touch_forward: f64,
    pub touch_right: f64,
}
impl DeckWalk {
    pub fn available(pilot: &PilotState) -> bool {
        !pilot.autopilot.as_ref().is_some_and(|ap| ap.stage == AutopilotStage::Docking)
    }
    pub fn valid_for(&self, pilot: &PilotState) -> bool {
        Self::available(pilot)
            && self.berth == pilot.docked_station_id
            && self.layout.mesh == Layout::for_ship(pilot.ship.spec().id).mesh
    }
    pub fn new(pilot: &PilotState) -> Self {
        let layout = Layout::for_ship(pilot.ship.spec().id);
        Self { layout, pos: Vec3::new(0., 16.5, layout.half_length - 12.),
            berth: pilot.docked_station_id.clone(), yaw: std::f64::consts::PI, pitch: 0., last: None, dragging: false,
            touch_forward: 0., touch_right: 0. }
    }
    pub fn button(&mut self, down: bool) {
        self.dragging = down;
        self.last = None;
    }
    pub fn touch_start(&mut self, x: f64, y: f64) {
        self.last = Some((x, y));
        self.dragging = true;
    }
    pub fn look(&mut self, x: f64, y: f64) {
        if let Some((px, py)) = self.last.replace((x, y)) {
            if self.dragging {
                self.yaw = (self.yaw + (x - px) * 0.006).rem_euclid(std::f64::consts::TAU);
                self.pitch = (self.pitch - (y - py) * 0.006).clamp(-1.35, 1.35);
            }
        }
    }
    pub fn step(&mut self, forward: f64, right: f64, dt: f64) {
        let f = (forward + self.touch_forward).clamp(-1., 1.);
        let r = (right + self.touch_right).clamp(-1., 1.);
        let (sy, cy) = self.yaw.sin_cos();
        let movement = Vec3::new(sy*f + cy*r, 0., cy*f - sy*r);
        let delta = movement.scale(23. * dt.clamp(0., 0.05) / movement.len().max(1.));
        self.pos = self.pos.add(delta);
        // Central walkable area. Side consoles, bulkheads and seat stay outside
        // the player capsule; normal walking cannot cross the hull.
        self.pos.x = self.pos.x.clamp(-self.layout.half_width + 9., self.layout.half_width - 9.);
        self.pos.z = self.pos.z.clamp(-self.layout.half_length + 7., self.layout.half_length - 10.);
        if self.pos.x.abs() < 4.8 {
            self.pos.z = self.pos.z.min(self.layout.half_length - 12.0);
        }
    }
    pub fn camera(&self, pilot: &PilotState) -> (Vec3, Basis) {
        self.camera_in(pilot.pos, pilot.basis, 1.)
    }
    /// Same walking controls, transformed into a render-only berth scene.
    /// Only position scales; camera axes remain normalized.
    pub fn camera_in(&self, origin: Vec3, b: Basis, scale: f64) -> (Vec3, Basis) {
        let local = |v: Vec3| b.right.scale(v.x).add(b.up.scale(v.y)).add(b.forward.scale(v.z));
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let basis = Basis {
            right: local(Vec3::new(cy, 0., -sy)),
            up: local(Vec3::new(-sy*sp, cp, -cy*sp)),
            forward: local(Vec3::new(sy*cp, sp, cy*cp)),
        };
        (origin.add(local(self.pos).scale(scale)), basis)
    }
}

struct Geometry { vertices: Vec<[f32; 10]>, indices: Vec<u16> }
impl Geometry {
    fn cuboid(&mut self, center: [f32; 3], half: [f32; 3], color: [f32; 4]) {
        for (axis, u, v) in [(0,1,2),(1,2,0),(2,0,1)] {
            for sign in [-1.,1.] {
                let base = self.vertices.len() as u16;
                for (a,b) in [(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)] {
                    let mut pos = center;
                    pos[axis] += sign*half[axis];
                    pos[u] += a*half[u]; pos[v] += b*half[v];
                    let mut n = [0.;3]; n[axis] = sign;
                    self.vertices.push([pos[0],pos[1],pos[2],n[0],n[1],n[2],color[0],color[1],color[2],color[3]]);
                }
                if sign > 0. { self.indices.extend([base,base+1,base+2,base,base+2,base+3]); }
                else { self.indices.extend([base,base+2,base+1,base,base+3,base+2]); }
            }
        }
    }
    fn facet(&mut self, points: &[[f32;3]], color: [f32;4]) {
        let a = Vec3::new((points[1][0]-points[0][0]) as f64, (points[1][1]-points[0][1]) as f64, (points[1][2]-points[0][2]) as f64);
        let b = Vec3::new((points[2][0]-points[0][0]) as f64, (points[2][1]-points[0][1]) as f64, (points[2][2]-points[0][2]) as f64);
        let n = a.cross(b).norm();
        let base = self.vertices.len() as u16;
        for p in points {
            self.vertices.push([p[0],p[1],p[2],n.x as f32,n.y as f32,n.z as f32,
                color[0],color[1],color[2],color[3]]);
        }
        for i in 1..points.len()-1 { self.indices.extend([base,base+i as u16,base+i as u16+1]); }
    }
    // Chamfered industrial panel: 6 broad faces, 12 bevels, 8 corner cuts.
    fn chamfer(&mut self, center: [f32;3], half: [f32;3], bevel: f32, color: [f32;4]) {
        let e = bevel.min(half.iter().copied().fold(f32::INFINITY,f32::min)*0.80);
        let inner = [half[0]-e,half[1]-e,half[2]-e];
        let mut face = |mut pts: Vec<[f32;3]>, outward: [f32;3]| {
            let a = pts[1]; let b=pts[0]; let c=pts[2];
            let ab=Vec3::new((a[0]-b[0]) as f64,(a[1]-b[1]) as f64,(a[2]-b[2]) as f64);
            let cb=Vec3::new((c[0]-b[0]) as f64,(c[1]-b[1]) as f64,(c[2]-b[2]) as f64);
            if ab.cross(cb).dot(Vec3::new(outward[0] as f64,outward[1] as f64,outward[2] as f64))<0. { pts.reverse(); }
            for p in &mut pts { for j in 0..3 { p[j]+=center[j]; } }
            self.facet(&pts,color);
        };
        for (axis,u,v) in [(0,1,2),(1,2,0),(2,0,1)] {
            for sign in [-1.,1.] {
                let mut normal=[0.;3];normal[axis]=sign;
                let pts=[(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)].map(|(a,b)| {
                    let mut p=[0.;3];p[axis]=sign*half[axis];p[u]=a*inner[u];p[v]=b*inner[v];p
                });
                face(pts.to_vec(),normal);
            }
            for su in [-1.,1.] { for sv in [-1.,1.] {
                let mut normal=[0.;3];normal[u]=su;normal[v]=sv;
                let pts=[(-1.,0),(1.,0),(1.,1),(-1.,1)].map(|(a,edge)| {
                    let mut p=[0.;3];p[axis]=a*inner[axis];
                    p[u]=su*if edge==0 {half[u]} else {inner[u]};
                    p[v]=sv*if edge==0 {inner[v]} else {half[v]};p
                });
                face(pts.to_vec(),normal);
            } }
        }
        for sx in [-1.,1.] { for sy in [-1.,1.] { for sz in [-1.,1.] {
            face(vec![[sx*half[0],sy*inner[1],sz*inner[2]],
                      [sx*inner[0],sy*half[1],sz*inner[2]],
                      [sx*inner[0],sy*inner[1],sz*half[2]]],[sx,sy,sz]);
        } } }
    }
    // Roll a chamfered beam around its centre, with normals transformed too.
    fn beam(&mut self, a: [f32;3], b: [f32;3], thickness: f32, depth: f32, color: [f32;4]) {
        let dx=b[0]-a[0];let dy=b[1]-a[1];
        let center=[(a[0]+b[0])*0.5,(a[1]+b[1])*0.5,a[2]];
        let angle=(-dx).atan2(dy);let (sn,cs)=angle.sin_cos();
        let first=self.vertices.len();
        self.chamfer([0.,0.,0.],[thickness,(dx*dx+dy*dy).sqrt()*0.5,depth],0.45,color);
        for v in &mut self.vertices[first..] {
            let (x,y)=(v[0],v[1]);v[0]=center[0]+x*cs-y*sn;v[1]=center[1]+x*sn+y*cs;v[2]+=center[2];
            let (x,y)=(v[3],v[4]);v[3]=x*cs-y*sn;v[4]=x*sn+y*cs;
        }
    }
    fn slope(&mut self, center: [f32;3], half: [f32;3], angle: f32, color: [f32;4]) {
        let first=self.vertices.len();
        let (sn,cs)=angle.sin_cos();
        self.chamfer([0.,0.,0.],half,0.17,color);
        for v in &mut self.vertices[first..] {
            let (y,z)=(v[1],v[2]);v[0]+=center[0];v[1]=center[1]+y*cs-z*sn;v[2]=center[2]+y*sn+z*cs;
            let (y,z)=(v[4],v[5]);v[4]=y*cs-z*sn;v[5]=y*sn+z*cs;
        }
    }
    // Rotate around two axes to form inward-canted instrument wings.
    fn angled(&mut self, center:[f32;3], half:[f32;3], pitch:f32,yaw:f32,color:[f32;4]) {
        let first=self.vertices.len();
        self.slope([0.,0.,0.],half,pitch,color);
        let (sn,cs)=yaw.sin_cos();
        for v in &mut self.vertices[first..] {
            let (x,z)=(v[0],v[2]);v[0]=center[0]+x*cs+z*sn;v[1]+=center[1];v[2]=center[2]-x*sn+z*cs;
            let (x,z)=(v[3],v[5]);v[3]=x*cs+z*sn;v[5]=-x*sn+z*cs;
        }
    }
    // Actual two-dimensional surface for instrument graphics. Per-vertex RG
    // carry screen UV, separate from the surrounding panel material.
    fn display(&mut self, center:[f32;3],half:[f32;2],pitch:f32,yaw:f32,kind:f32) {
        let (sp,cp)=pitch.sin_cos();let (sy,cy)=yaw.sin_cos();
        let n=[sp*sy,cp,sp*cy];
        let base=self.vertices.len() as u16;
        for (u,v) in [(0.,0.),(1.,0.),(1.,1.),(0.,1.)] {
            let x=(2.*u-1.)*half[0];let z=(2.*v-1.)*half[1];
            self.vertices.push([center[0]+x*cy+z*cp*sy+n[0]*0.23,center[1]-z*sp+n[1]*0.23,
                center[2]-x*sy+z*cp*cy+n[2]*0.23,n[0],n[1],n[2],u,v,0.,kind]);
        }
        self.indices.extend([base,base+2,base+1,base,base+3,base+2]);
    }
    // Transform an assembly constructed on one flat panel into the actual
    // instrument plane. Every key, fastener and glass face follows the same
    // orientation, so no floating buttons appear around the screen.
    fn panel_transform(&mut self, first:usize, center:[f32;3], pitch:f32, yaw:f32) {
        let (sp,cp)=pitch.sin_cos(); let (sy,cy)=yaw.sin_cos();
        for v in &mut self.vertices[first..] {
            let (x,y,z)=(v[0],v[1],v[2]);
            let zz=y*sp+z*cp;
            v[0]=center[0]+x*cy+zz*sy;
            v[1]=center[1]+y*cp-z*sp;
            v[2]=center[2]-x*sy+zz*cy;
            let (x,y,z)=(v[3],v[4],v[5]); let zz=y*sp+z*cp;
            v[3]=x*cy+zz*sy; v[4]=y*cp-z*sp; v[5]=-x*sy+zz*cy;
        }
    }
    fn screw_head(&mut self,x:f32,z:f32,y:f32,r:f32) {
        self.cuboid([x,y,z],[r+0.045,0.04,r+0.045],[0.045,0.048,0.047,0.36]);
        let mut points=Vec::with_capacity(8);
        for i in 0..8 {
            let a=i as f32*std::f32::consts::TAU/8.;
            let b=(i+1) as f32*std::f32::consts::TAU/8.;
            self.facet(&[[x+r*a.cos(),y+0.025,z+r*a.sin()],[x+r*a.cos(),y+0.09,z+r*a.sin()],
                [x+r*b.cos(),y+0.09,z+r*b.sin()],[x+r*b.cos(),y+0.025,z+r*b.sin()]],[0.43,0.42,0.37,0.31]);
        }
        for i in (0..8).rev() {
            let theta=i as f32*std::f32::consts::TAU/8.;
            points.push([x+r*theta.cos(),y+0.09,z+r*theta.sin()]);
        }
        self.facet(&points,[0.32,0.32,0.29,0.31]);
        self.cuboid([x,y+0.095,z],[r*0.70,0.008,0.027],[0.04,0.043,0.041,0.36]);
    }
    fn fit_control(&mut self, first: usize, center: [f32;3], scale: [f32;3]) {
        for v in &mut self.vertices[first..] {
            for axis in 0..3 { v[axis]=center[axis]+(v[axis]-center[axis])*scale[axis]; }
            let n=Vec3::new((v[3]/scale[0]) as f64,(v[4]/scale[1]) as f64,(v[5]/scale[2]) as f64).norm();
            v[3]=n.x as f32;v[4]=n.y as f32;v[5]=n.z as f32;
        }
    }
    // An avionics line-replaceable unit: separate mounting plate, inner
    // gasket, recessed glass, edge keys on their own removable faceplate,
    // and flush fasteners. Controls remain read-only scenery in walk mode.
    fn avionics_unit(&mut self,center:[f32;3],half:[f32;2],pitch:f32,yaw:f32,kind:f32,keys:[u8;6]) {
        let first=self.vertices.len();
        let [w,h]=half;
        let chassis=[0.12,0.128,0.13,0.33];
        let panel=[0.104,0.115,0.125,0.355];
        let metal_edge=[0.18,0.196,0.205,0.31];
        let gasket=[0.045,0.05,0.049,0.438];
        let rim=(w*0.13).clamp(0.42,0.66);
        let gw=w-rim-0.15; let gh=h-0.25;
        self.chamfer([0.,0.,0.],[w+0.19,0.33,h+0.19],0.16,chassis);
        self.chamfer([0.,0.31,0.],[w,0.14,h],0.11,panel);
        // A black gasket seats the display against the surround.
        self.chamfer([0.,0.42,0.],[gw+0.085,0.08,gh+0.085],0.05,gasket);
        self.display([0.,0.29,0.],[gw,gh],0.,0.,kind);
        // Machined upper and lower edges are subtly brighter than the gasket,
        // not luminous outlines. Each has real edges and casts a silhouette.
        for side in [-1.,1.] {
            self.cuboid([side*(gw+0.14),0.48,0.],[0.075,0.075,gh+0.09],metal_edge);
            self.cuboid([0.,0.48,side*(gh+0.14)],[gw+0.21,0.075,0.075],metal_edge);
            let bx=side*(w-rim*0.48);
            for index in 0..3 {
                let legend=keys[if side<0. {index}else{index+3}];
                self.keycap(bx,0.435,(1.-index as f32)*h*0.35,(rim*0.48).max(0.24),0.35,legend);
            }
            self.screw_head(bx, -h+0.22,0.47,0.105);
            self.screw_head(bx,  h-0.22,0.47,0.105);
        }
        // A shallow overhang protects the screen from overhead lamps.
        self.chamfer([0.,0.31,h+0.18],[w+0.06,0.34,0.36],0.21,[0.115,0.125,0.125,0.438]);
        self.panel_transform(first,center,pitch,yaw);
    }
    // Side-deck monitoring terminal. Same physical scale as the bridge:
    // recessed glass, grouped low-profile keys, and a separate service cover.
    // A single UV quad draws actual pilot telemetry without a texture atlas.
    fn monitor_terminal(&mut self,center:[f32;3],side:f32) {
        let first=self.vertices.len();
        let chassis=[0.126,0.145,0.155,0.33];
        let bezel=[0.066,0.077,0.085,0.36];
        let gasket=[0.023,0.031,0.036,0.438];
        self.chamfer([0.,0.,0.],[3.93,0.20,2.38],0.18,chassis);
        self.chamfer([0.,0.21,0.38],[3.64,0.11,1.78],0.12,bezel);
        self.cuboid([0.,0.34,0.38],[3.42,0.065,1.60],gasket);
        self.display([0.,0.195,0.38],[3.27,1.47],0.,0.,0.50);
        for x in [-3.53,3.53] {for z in [-1.23,1.99] {
            self.cuboid([x,0.345,z],[0.075,0.025,0.075],[0.31,0.33,0.32,0.31]);
        }}
        // Six small, flush actuator caps, spaced as two groups of three.
        for (i,label) in [1,4,9,5,6,2].into_iter().enumerate(){
            let x=(i%3) as f32*0.46 + if i<3 {-2.52}else{1.60};
            self.keycap(x,0.22,-1.83,0.26,0.29,label);
        }
        // Narrow, engraved accent line divides the glass from its keys.
        self.cuboid([0.,0.32,-1.43],[3.48,0.012,0.014],[0.30,0.23,0.15,0.31]);
        self.panel_transform(first,center,-0.21,side*std::f32::consts::FRAC_PI_2);
    }
    // Real recessed switch pocket, rubber actuator and etched key legend.
    // Label vertices carry UV and a compact legend selector, independently
    // from the physical cap and its mounting hardware.
    fn keycap(&mut self,x:f32,y:f32,z:f32,w:f32,d:f32,legend:u8) {
        let first=self.vertices.len();
        let pocket=[0.055,0.065,0.072,0.36];
        let rubber=[0.12,0.135,0.145,0.438];
        // A tapered injection-moulded actuator needs four broad side
        // facets and one top face, not a high-poly chamfer on every key.
        // This also preserves the existing compact 16-bit cabin mesh.
        self.cuboid([x,y,z],[w+0.10,0.11,d+0.09],pocket);
        let corners=[(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)];
        for i in 0..4 {
            let (a,b)=corners[i]; let (c,e)=corners[(i+1)%4];
            self.facet(&[[x+a*w,y+0.11,z+b*d],
                [x+a*(w-0.07),y+0.335,z+b*(d-0.06)],
                [x+c*(w-0.07),y+0.335,z+e*(d-0.06)],
                [x+c*w,y+0.11,z+e*d]],rubber);
        }
        self.facet(&[[x-w+0.07,y+0.335,z-d+0.06],[x-w+0.07,y+0.335,z+d-0.06],
            [x+w-0.07,y+0.335,z+d-0.06],[x+w-0.07,y+0.335,z-d+0.06]],rubber);
        let base=self.vertices.len() as u16;
        for (u,v) in [(0.,0.),(1.,0.),(1.,1.),(0.,1.)] {
            self.vertices.push([x+(u*2.-1.)*(w-0.09),y+0.339,z+(v*2.-1.)*(d-0.08),
                0.,1.,0.,u,v,legend as f32/32.,0.545]);
        }
        self.indices.extend([base,base+2,base+1,base,base+3,base+2]);
        self.fit_control(first,[x,y,z],[0.58,0.42,0.58]);
    }
    fn toggle(&mut self,x:f32,z:f32,y:f32,guarded:bool) {
        let first=self.vertices.len();
        let socket=[0.07,0.08,0.09,0.36];let metal=[0.46,0.47,0.47,0.31];
        let black=[0.12,0.13,0.14,0.438];
        self.chamfer([x,y,z],[0.43,0.09,0.33],0.08,socket);
        self.round_y(x,z,y+0.08,y+0.19,0.24,metal);
        self.slope([x,y+0.34,z-0.09],[0.115,0.28,0.105],0.43,metal);
        self.slope([x,y+0.58,z-0.17],[0.14,0.12,0.13],0.43,black);
        if guarded {
            let guard=[0.40,0.18,0.12,0.31];
            for d in [-1.,1.] { self.chamfer([x+d*0.34,y+0.29,z],[0.075,0.31,0.38],0.06,guard); }
        }
        self.fit_control(first,[x,y,z],[0.61,0.55,0.61]);
    }
    fn encoder(&mut self,x:f32,z:f32,y:f32,r:f32) {
        let first=self.vertices.len();
        let socket=[0.08,0.095,0.105,0.36];
        let metal=[0.37,0.39,0.40,0.31];
        let grip=[0.15,0.165,0.18,0.438];
        self.round_y(x,z,y,y+0.10,r+0.11,socket);
        self.round_y(x,z,y+0.10,y+0.21,r,metal);
        // Fluted one-piece encoder rim: its alternating ridge/root
        // radii create actual grip grooves without sixteen separate boxes.
        let point=|k:usize,yy:f32| {
            let a=k as f32*std::f32::consts::TAU/32.;
            let r=r-if k%2==0 {0.038}else{0.105};
            [x+r*a.cos(),yy,z+r*a.sin()]
        };
        let mut top=Vec::with_capacity(32);
        for k in 0..32 {
            self.facet(&[point(k,y+0.21),point(k,y+0.58),point(k+1,y+0.58),point(k+1,y+0.21)],
                if k%2==0 {grip}else{metal});
        }
        for k in (0..32).rev() { top.push(point(k,y+0.58)); }
        self.facet(&top,grip);
        self.cuboid([x,y+0.60,z+(r-0.11)*0.45],[0.055,0.025,(r-0.09)*0.43],[0.77,0.78,0.70,0.12]);
        self.fit_control(first,[x,y,z],[0.62,0.46,0.62]);
    }
    fn round_y(&mut self, x:f32,z:f32,ymin:f32,ymax:f32,r:f32,color:[f32;4]) {
        for i in 0..16 {
            let a=i as f32*std::f32::consts::TAU/16.;let b=(i+1) as f32*std::f32::consts::TAU/16.;
            let (sa,ca)=a.sin_cos();let (sb,cb)=b.sin_cos();
            self.facet(&[[x+r*ca,ymin,z+r*sa],[x+r*ca,ymax,z+r*sa],
                [x+r*cb,ymax,z+r*sb],[x+r*cb,ymin,z+r*sb]],color);
        }
    }
    fn cushion(&mut self,c:[f32;3],r:[f32;3],color:[f32;4]) {
        const S:usize=24; const R:usize=12;
        let base=self.vertices.len() as u16;
        for j in 0..=R {
            let th=-std::f32::consts::FRAC_PI_2 + j as f32/R as f32*std::f32::consts::PI;
            let (st,ct)=th.sin_cos();
            for i in 0..=S {
                let ph=i as f32/S as f32*std::f32::consts::TAU;
                let (sp,cp)=ph.sin_cos();
                let d=[ct*cp,st,ct*sp];
                // Squared-off rounded cushion shape, softer than a chamfer.
                let shape=d.map(|v| v.signum()*v.abs().powf(0.64));
                let n=Vec3::new((d[0]/r[0]) as f64,(d[1]/r[1]) as f64,(d[2]/r[2]) as f64).norm();
                self.vertices.push([c[0]+r[0]*shape[0],c[1]+r[1]*shape[1],c[2]+r[2]*shape[2],
                  n.x as f32,n.y as f32,n.z as f32,color[0],color[1],color[2],color[3]]);
            }
        }
        for j in 0..R {for i in 0..S {
            let a=base+(j*(S+1)+i) as u16;let b=a+(S+1) as u16;
            self.indices.extend([a,b,a+1,a+1,b,b+1]);
        }}
    }
    fn tube_z(&mut self, cx:f32, cy:f32, zmin:f32,zmax:f32,r:f32,color:[f32;4]) {
        for i in 0..16 {
            let a=i as f32*std::f32::consts::TAU/16.;let b=(i+1) as f32*std::f32::consts::TAU/16.;
            let (sa,ca)=a.sin_cos();let (sb,cb)=b.sin_cos();
            self.facet(&[[cx+r*ca,cy+r*sa,zmin],[cx+r*cb,cy+r*sb,zmin],
                [cx+r*cb,cy+r*sb,zmax],[cx+r*ca,cy+r*sa,zmax]],color);
        }
    }
    fn bytes(self) -> Vec<u8> {
        let mut out = (self.vertices.len() as u32).to_le_bytes().to_vec();
        for vertex in self.vertices { for f in vertex { out.extend(f.to_le_bytes()); } }
        for i in self.indices { out.extend(i.to_le_bytes()); }
        out
    }
}
pub fn mesh(layout: Layout) -> Vec<u8> {
    let mut g = Geometry { vertices: Vec::new(), indices: Vec::new() };
    let w = layout.half_width as f32;
    let l = layout.half_length as f32;
    // Neutral titanium and gunmetal, with small functional status lights.
    let wall = [0.49,0.50,0.47,0.12];
    let panel = [0.43,0.45,0.43,0.12];
    let trim = [0.36,0.38,0.39,0.31];
    let dark = [0.17,0.19,0.21,0.42];
    let floor = [0.27,0.29,0.29,0.21];
    let console = [0.28,0.30,0.32,0.31];
    let accent = [layout.accent[0]*0.60,layout.accent[1]*0.60,layout.accent[2]*0.60,0.60];
    let led_accent = [layout.accent[0],layout.accent[1],layout.accent[2],0.60];
    let white = [0.70,0.72,0.74,0.70];
    let hazard = [0.42,0.33,0.18,0.80];
    // Interlocking deck panels, enclosed overhead, aft bulkhead.
    g.cuboid([0.,-1.,0.],[w,1.,l],floor);
    g.cuboid([0.,31.,0.],[w,1.,l],wall);
    g.cuboid([0.,15.,-l],[w,15.,1.],wall);
    g.cuboid([0.,5.,l],[w,5.,1.],wall);
    let forward_trim=[0.16,0.183,0.20,0.33];
    g.cuboid([0.,28.4,l],[w,2.6,1.],forward_trim);
    // A continuous dark load-bearing windscreen frame rather than paired
    // decorative floating bars. Cabin ribs remain intact behind the bridge.
    g.chamfer([0.,25.55,l-1.03],[w-1.1,0.39,0.63],0.19,forward_trim);
    g.chamfer([0.,10.4,l-1.10],[w-1.2,0.43,0.63],0.22,forward_trim);
    // Clear central sight line; the windshield load is carried by the side frames.
    let spacing=2.*l/layout.bays as f32;
    for side in [-1.,1.] {
        g.cuboid([side*w,6.,0.],[1.,6.,l],wall);
        g.cuboid([side*w,27.,0.],[1.,4.,l],wall);
        g.chamfer([side*(w-1.7),11.2,0.],[0.8,0.85,l-0.8],0.35,trim);
        g.chamfer([side*(w-1.7),23.1,0.],[0.8,0.85,l-0.8],0.35,trim);
        g.cuboid([side*(w-2.4),6.7,0.],[0.25,0.45,l-1.],dark);
        for (y,x,r) in [(27.5,w-5.3,0.40),(26.45,w-4.8,0.24),(25.6,w-4.4,0.19)] {
            g.tube_z(side*x,y,-l+1.,l-1.,r,trim);
        }
        for i in 0..=layout.bays {
            let z=-l+spacing*i as f32;
            let rib=if i==layout.bays {forward_trim}else{trim};
            // Structural skeleton with a bevelled bend into overhead ribs.
            g.beam([side*(w-2.3),0.5,z],[side*(w-2.3),22.5,z],1.35,1.6,rib);
            g.beam([side*(w-2.3),22.5,z],[side*(w-8.0),29.2,z],1.35,1.6,rib);
            g.beam([side*(w-8.),29.2,z],[0.,29.2,z],0.95,1.6,rib);
            g.chamfer([side*(w-4.0),1.0,z],[2.5,1.0,1.65],0.35,trim);
            g.chamfer([side*(w-5.),26.7,z],[1.25,1.62,0.40],0.23,console);
        }
        for i in 0..layout.bays {
            let z=-l+spacing*(i as f32+0.5);
            // Recessed window trim and separately modelled lower wall hatches.
            let length=(spacing*0.5-2.1).max(2.);
            g.chamfer([side*(w-1.45),5.8,z],[0.45,4.4,length],0.28,panel);
            for dz in [-1.,1.] {
                g.chamfer([side*(w-1.5),17.4,z+dz*(length-0.4)],[0.6,5.25,1.0],0.4,dark);
            }
            g.chamfer([side*(w-1.5),12.35,z],[0.58,0.45,length],0.31,dark);
            g.chamfer([side*(w-1.5),22.45,z],[0.58,0.45,length],0.31,dark);
            g.chamfer([side*(w-1.95),5.6,z],[0.18,2.6,length-1.0],0.15,dark);
            for n in [-1.,1.] {
                g.cuboid([side*(w-2.12),8.6,z+n*(length-0.7)],[0.12,0.15,0.15],trim);
                g.cuboid([side*(w-2.12),2.3,z+n*(length-0.7)],[0.12,0.15,0.15],trim);
            }
            if matches!(layout.mesh,"deck_atlas"|"deck_kervan"|"deck_kazici") && i<layout.bays/2 {
                // Secured cargo/maintenance locker racks differ from avionics.
                g.chamfer([side*(w-3.7),7.1,z],[3.1,7.1,5.8],0.48,trim);
                for n in 0..3 {
                    let yy=2.7+n as f32*4.6;
                    g.chamfer([side*(w-4.2),yy,z],[2.8,2.0,5.1],0.35,if n%2==0 {panel}else{console});
                    for dz in [-3.5,3.5] {
                        g.cuboid([side*(w-7.05),yy,z+dz],[0.12,1.35,0.48],dark);
                    }
                    g.chamfer([side*(w-7.09),yy,z],[0.15,0.4,1.2],0.10,trim);
                }
            } else if layout.mesh=="deck_ufuk" && side>0. && i==1 {
                // Padded observation bench leaves the panoramic glass clear.
                g.chamfer([side*(w-3.4),3.1,z],[2.75,3.1,5.6],0.45,console);
                g.chamfer([side*(w-3.4),6.6,z],[2.8,0.70,5.4],0.35,dark);
                g.chamfer([side*(w-1.35),8.6,z],[0.6,2.0,5.4],0.30,dark);
            } else {
            g.chamfer([side*(w-3.1),5.2,z],[2.65,4.7,5.1],0.62,console);
            // Cant the glass toward the aisle and tuck it inside the window
            // sill rather than hiding its top row under the structural rail.
            g.chamfer([side*(w-3.7),9.5,z],[3.55,0.54,5.35],0.33,[0.18,0.20,0.21,0.33]);
            g.monitor_terminal([side*(w-4.5),10.42,z],side);
            // Flush service cover with a fine intake grille, not six big blocks.
            g.chamfer([side*(w-5.91),6.3,z],[0.12,2.65,3.65],0.10,[0.23,0.25,0.26,0.33]);
            g.cuboid([side*(w-6.04),7.27,z],[0.035,0.26,2.71],[0.078,0.085,0.09,0.36]);
            for n in 0..18 {
                let zz=z-2.55+n as f32*0.30;
                g.cuboid([side*(w-6.06),7.27,zz],[0.038,0.18,0.045],dark);
            }
            for zz in [-3.3,3.3] { for yy in [4.0,8.57] {
                g.cuboid([side*(w-6.06),yy,z+zz],[0.04,0.07,0.07],[0.34,0.35,0.35,0.31]);
            }}
            // Subtle under-console indirect kick-strip accent
            g.cuboid([side*(w-5.75),0.22,z],[0.04,0.04,4.4],led_accent);
            }
            // Floor maintenance trench with repeated dark grating, flush
            // with the deck so it does not create invisible obstacles.
            g.cuboid([side*(w-9.4),0.045,z],[1.0,0.045,length],dark);
            for n in 0..((length*2.)/0.62) as usize {
                g.cuboid([side*(w-9.4),0.095,z-length+n as f32*0.62],[0.93,0.055,0.14],trim);
            }
            // Flush floor-aisle guide LED strip beside the floor maintenance trench
            g.cuboid([side*(w-8.32),0.016,z],[0.035,0.016,(length-0.25).max(1.0)],led_accent);
            // Recessed light panel, no large luminous rail.
            g.chamfer([side*5.5,29.6,z],[1.1,0.38,(spacing*0.27).min(6.)],0.2,dark);
            g.chamfer([side*5.5,29.13,z],[0.72,0.08,(spacing*0.24).min(5.7)],0.05,white);
            g.cuboid([side*6.3,0.03,z],[0.31,0.03,length],trim);
        }
        // Wide front windshield, with a deep sill, angled braces and
        // lowered pillars rather than a huge central obstruction.
        g.beam([side*(w-1.9),10.4,l-1.55],[side*(w-5.0),25.55,l-1.55],0.58,0.66,forward_trim);
        g.beam([side*(w-1.9),10.4,l-2.15],[side*(w-5.0),25.55,l-2.15],0.12,0.08,dark);
        g.chamfer([side*(w-1.45),17.8,l-1.2],[0.49,7.4,0.7],0.23,dark);
    }
    // Flight deck: a real curved console assembly and clear central footwell.
    let wing = (w*0.30).min(10.0);
    let cockpit_shell=[0.145,0.167,0.179,0.33];
    let cockpit_bezel=[0.061,0.073,0.084,0.36];
    let brushed=[0.33,0.36,0.38,0.31];
    let cushion=[0.14,0.165,0.18,0.44];
    let seat_shell=[0.20,0.22,0.245,0.33];
    let screen_half = (wing*0.91).min(7.1);
    let central_z=l-3.80;
    g.chamfer([0.,9.8,central_z],[4.5,1.45,2.9],0.63,cockpit_shell);
    g.avionics_unit([0.,11.9,central_z],[4.23,2.65],-0.91,0.,0.52,[1,4,3,7,8,2]);
    // Separate flight-mode annunciator and dimmer panel. No decorative
    // warning lamps: only the autopilot indicator is illuminated here.
    g.chamfer([0.,13.9,l-2.1],[3.85,0.21,0.68],0.15,cockpit_bezel);
    g.cuboid([0.,13.9,l-2.81],[0.72,0.09,0.035],[0.24,0.52,0.35,0.60]);
    for side in [-1.,1.] {
        g.cuboid([side*2.45,13.9,l-2.81],[0.66,0.09,0.035],[0.11,0.115,0.11,0.36]);
    }
    // Both pilot consoles have their avionics on a continuous cast panel,
    // in front of the tactile control shelf, and a serviceable lower cabinet.
    for side in [-1.,1.] {
        let x=side*(wing+4.1);
        let z=l-4.9;
        let yaw=-side*0.24;
        g.chamfer([x,4.4,l-3.3],[wing*0.77,4.3,2.0],0.84,cockpit_shell);
        g.chamfer([x,4.3,l-5.32],[wing*0.61,3.1,0.13],0.12,trim);
        // Two access plates with small screw heads and grouped lower vents.
        for side2 in [-1.,1.] {
            g.chamfer([x+side2*wing*0.32,6.06,l-5.48],[wing*0.26,0.72,0.09],0.07,cockpit_bezel);
            for k in 0..5 {
                g.cuboid([x+side2*wing*0.32+(k as f32-2.)*wing*0.085,4.0,l-5.49],[0.075,0.72,0.04],cockpit_bezel);
            }
        }
        g.angled([x,9.35,z],[wing,1.07,3.82],-0.29,yaw,cockpit_shell);
        // A replaceable lower front equipment plate and rubber edging break
        // up the empty bulk of the main cabinet below the control shelf.
        g.cuboid([x,8.22,z-3.98],[wing*0.82,0.37,0.055],[0.105,0.113,0.103,0.36]);
        g.cuboid([x,8.55,z-4.06],[wing*0.82,0.025,0.03],[0.38,0.39,0.35,0.31]);
        for si in [-1.,1.] {
            g.cuboid([x+si*wing*0.76,8.22,z-4.07],[0.09,0.11,0.035],brushed);
        }
        // Taller, inset displays like aircraft LCD modules. All legends
        // and keys are oriented with the screen, unlike surface stickers.
        g.avionics_unit([x,11.98,z+1.12],[screen_half,2.67],-0.91,yaw,
            if side<0.{0.51}else{0.53},
            if side<0.{[9,4,3,1,7,8]}else{[5,6,2,7,8,3]});
        // Dedicated lower flight/systems control bank. Its slightly sloped
        // mounting plate gives genuine depth and a knuckle-clearance zone.
        let first=g.vertices.len();
        let strip=wing*0.86;
        g.chamfer([0.,0.,0.],[strip,0.23,1.06],0.15,[0.085,0.091,0.087,0.36]);
        g.chamfer([0.,0.22,0.],[strip-0.12,0.06,0.93],0.045,[0.075,0.087,0.096,0.33]);
        // Deliberately different controls for different jobs: large ribbed
        // rotary knobs, recessed pushkeys, and guarded mechanical toggles.
        for direction in [-1.,1.] {
            g.encoder(direction*strip*0.82,0.,0.27,0.48);
            g.screw_head(direction*strip*0.93,0.78,0.29,0.09);
        }
        let cap_width=(strip*0.10).clamp(0.34,0.50);
        let labels=if side<0.{[4,3,1,9,7,8]}else{[5,6,2,1,7,8]};
        // Compact paired rows of finger-sized buttons with actual separation;
        // extra empty panel space is intentional, not a row of oversized pads.
        for (index,legend) in labels.into_iter().enumerate() {
            let col=(index%3) as f32;
            let row=(index/3) as f32;
            g.keycap(-strip*0.40+col*strip*0.19,0.28,-0.30+row*0.58,cap_width,0.38,legend);
        }
        g.toggle(strip*0.34,-0.24,0.28,false);
        g.toggle(strip*0.49,0.30,0.28,side>0.);
        g.cuboid([0.,0.29,-0.88],[strip-0.26,0.018,0.018],[0.34,0.23,0.12,0.31]);
        g.panel_transform(first,[x,9.77,z-2.30],-0.15,yaw);
        // Compact side switch bank, separated from the main LCD assemblies.
        // The former duplicate secondary displays intersected the front rack.
        let xx=side*(w-3.9);
        g.chamfer([xx,9.1,l-12.6],[1.38,0.26,1.48],0.19,cockpit_bezel);
        for i in 0..3 {
            g.toggle(xx+(i as f32-1.)*0.71,l-12.6,9.4,i==2&&side>0.);
            g.keycap(xx+(i as f32-1.)*0.71,9.4,l-13.55,0.28,0.29,if side<0.{[1,3,4][i]}else{[5,6,2][i]});
        }
        g.beam([side*(w-2.6),8.6,l-1.8],[side*(w-1.95),14.1,l-1.8],0.55,0.55,cockpit_shell);
    }
    let overhead_width=(w*0.27).min(6.9);
    g.chamfer([0.,25.95,l-2.77],[overhead_width,0.68,1.0],0.41,cockpit_shell);
    // Flat near-vertical recessed panel facing back to the pilot.
    g.angled([0.,25.45,l-3.81],[overhead_width-0.36,0.16,0.53],-1.35,0.,cockpit_bezel);
    g.display([0.,25.48,l-4.01],[overhead_width-0.64,0.43],-1.35,0.,0.54);
    for side in [-1.,1.] {
        g.chamfer([side*4.8,29.45,l-5.1],[0.86,0.39,1.67],0.25,cockpit_bezel);
        g.chamfer([side*4.8,28.98,l-5.1],[0.55,0.085,1.35],0.06,white);
    }
    // Recessed central pedestal, pedal plates and instrument cross beam.
    g.chamfer([0.,1.0,l-1.8],[3.9,0.8,2.3],0.38,trim);
    g.chamfer([0.,6.3,l-1.5],[2.1,4.4,1.4],0.45,console);
    for side in [-1.,1.] {
        g.slope([side*1.85,1.45,l-2.9],[1.12,0.22,1.5],0.53,trim);
        for n in 0..4 {g.cuboid([side*1.85,1.96,l-3.45+n as f32*0.38],[0.90,0.10,0.09],dark);}
    }
    // Contoured crash seat: rails, frame, padded segmented cushions, rear
    // structural shell, articulated armrests, HOTAS-style flight controls.
    let sz=l-7.2;
    for side in [-1.,1.] {
        g.chamfer([side*2.15,0.46,sz],[0.55,0.45,3.65],0.24,trim);
        g.chamfer([side*1.8,2.1,sz],[0.65,1.42,2.55],0.36,console);
    }
    g.chamfer([0.,3.3,sz],[3.0,1.0,2.35],0.55,console);
    g.cushion([0.,4.3,sz],[2.62,0.77,2.0],cushion);
    // Seat angled back from the pilot, with fabric cushion and shell layers.
    g.slope([0.,8.0,sz-2.1],[2.85,3.75,0.72],0.19,seat_shell);
    g.slope([0.,8.0,sz-2.43],[2.45,3.42,0.32],0.19,seat_shell);
    g.cushion([0.,8.0,sz-1.72],[2.21,3.05,0.65],cushion);
    g.cushion([0.,12.3,sz-3.05],[1.64,1.24,0.82],seat_shell);
    g.cushion([0.,12.3,sz-2.28],[1.39,1.03,0.52],cushion);
    for side in [-1.,1.] {
        g.cushion([side*2.47,7.8,sz-1.73],[0.53,2.6,0.67],cushion);
        g.cushion([side*2.7,5.0,sz],[0.73,0.58,2.04],cushion);
        g.chamfer([side*3.35,4.9,sz-0.80],[0.5,1.65,0.67],0.32,trim);
        g.chamfer([side*3.45,6.6,sz+0.10],[0.83,0.49,2.1],0.32,console);
        g.chamfer([side*3.45,7.03,sz-0.10],[0.73,0.20,1.73],0.17,dark);
        let controller_x=side*3.45;
        g.round_y(controller_x,sz+1.40,7.2,8.5,0.36,trim);
        if side>0. {
            g.angled([controller_x,8.5,sz+1.42],[0.44,0.92,0.39],-0.15,0.12,dark);
            g.chamfer([controller_x,9.36,sz+1.40],[0.48,0.34,0.45],0.24,console);
            g.cuboid([controller_x,9.70,sz+1.40],[0.17,0.09,0.17],accent);
        } else {
            g.chamfer([controller_x,8.40,sz+1.42],[0.83,0.46,0.49],0.24,dark);
            g.cuboid([controller_x-0.52,8.88,sz+1.42],[0.13,0.06,0.15],accent);
        }
        // Visible rear seat strut and fasteners.
        g.slope([side*1.90,8.0,sz-2.85],[0.18,2.9,0.13],0.19,trim);
        for y in [6.,9.8] {
            g.chamfer([side*1.90,y,sz-3.05],[0.19,0.18,0.10],0.05,brushed);
        }
        for j in 0..5 {
            g.cuboid([side*1.39,7.1+j as f32*0.47,sz-2.93],[0.07,0.14,0.045],cockpit_bezel);
        }
    }
    g.chamfer([0.,8.7,sz-2.94],[0.61,0.25,0.13],0.10,console);
    g.cuboid([0.,8.72,sz-3.10],[0.17,0.09,0.08],accent);
    // Bulkhead hatch: recessed double sliding doors with central seam,
    // warning tread, metallic seals, controls and recessed status indicator.
    g.chamfer([0.,13.,-l+1.1],[7.5,13.,0.8],0.85,trim);
    for side in [-1.,1.] {
        g.chamfer([side*3.05,12.4,-l+2.0],[2.95,11.65,0.44],0.48,console);
        g.chamfer([side*3.05,11.5,-l+2.5],[2.45,8.95,0.13],0.09,panel);
        g.cuboid([side*6.5,2.5,-l+2.5],[0.33,2.1,0.12],hazard);
    }
    for side in [-1.,1.] {
        let x=side*(w+9.)*0.5;
        let span=((w-10.)*0.40).max(2.);
        g.chamfer([x,14.5,-l+1.3],[span,10.6,0.45],0.42,trim);
        g.chamfer([x,14.5,-l+1.85],[span-0.55,9.95,0.18],0.14,panel);
        g.chamfer([x,21.5,-l+2.1],[span-0.8,2.0,0.24],0.23,dark);
        for i in 0..6 { g.cuboid([x,20.2+i as f32*0.49,-l+2.4],[span-1.0,0.12,0.12],trim); }
        for i in 0..3 {
            g.chamfer([x,6.5+i as f32*3.4,-l+2.13],[span-0.85,1.42,0.22],0.19,console);
            g.cuboid([x+side*(span-1.4),6.5+i as f32*3.4,-l+2.39],[0.23,0.48,0.07],trim);
        }
    }
    g.chamfer([0.,27.,-l+2.0],[3.5,0.55,0.32],0.22,dark);
    g.cuboid([0.,27.,-l+2.35],[1.55,0.18,0.10],accent);
    // Equipment stencil DECK 01, physically embedded rather than floating UI.
    let glyphs=[[30,17,17,17,17,17,30],[31,16,16,30,16,16,31],
        [15,16,16,16,16,16,15],[17,18,20,24,20,18,17],
        [0,0,0,0,0,0,0],[14,17,19,21,25,17,14],[4,12,4,4,4,4,14]];
    g.chamfer([0.,23.1,-l+2.7],[3.0,0.7,0.15],0.08,dark);
    for (i, glyph) in glyphs.iter().enumerate() {
        for (row,bits) in glyph.iter().enumerate() {
            for col in 0..5 {
                if (bits & (1 << (4-col)))!=0 {
                    g.cuboid([2.6-i as f32*0.78-col as f32*0.12,23.49-row as f32*0.12,-l+2.88],
                        [0.051,0.051,0.015],[0.83,0.82,0.74,0.12]);
                }
            }
        }
    }
    g.chamfer([9.1,12.5,-l+1.6],[1.4,2.3,0.55],0.35,console);
    g.chamfer([9.1,13.1,-l+2.19],[1.03,0.94,0.10],0.05,[0.055,0.064,0.069,0.36]);
    g.display([9.1,13.1,-l+2.13],[0.89,0.78],-std::f32::consts::FRAC_PI_2,std::f32::consts::PI,0.50);
    g.cuboid([0.,0.11,-l+5.],[7.5,0.11,0.55],hazard);
    g.bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walking_does_not_interrupt_autopilot_and_ends_at_docking() {
        let mut s = yorunge_core::Simulation::new();
        assert!(DeckWalk::available(&s.pilot));
        s.start_autopilot("merkez", Some("yorunge_pazari"), None).unwrap();
        let mut walk = DeckWalk::new(&s.pilot);
        assert!(DeckWalk::available(&s.pilot));
        let origin = s.pilot.pos;
        for _ in 0..300 {
            s.set_input(0.,0.,0.,0.,0.);
            s.step(0.05);
            if !DeckWalk::available(&s.pilot) { break; }
            walk.step(1.,0.,0.05);
        }
        assert!(s.pilot.pos.dist(origin) > 100., "autopilot moves the actual ship");
        if let Some(ap) = &mut s.pilot.autopilot { ap.stage = AutopilotStage::Docking; }
        assert!(!DeckWalk::available(&s.pilot));
        s.pilot.autopilot = None;
        assert!(DeckWalk::available(&s.pilot));
        s.pilot.docked_station_id=Some("merkez_limani".into());
        assert!(DeckWalk::available(&s.pilot));
        assert!(!walk.valid_for(&s.pilot), "arriving flight walk must end");
        let mut docked = DeckWalk::new(&s.pilot);
        assert!(docked.valid_for(&s.pilot));
        let pose = s.pilot.pos;
        let fuel = s.pilot.fuel;
        let local = docked.pos;
        for _ in 0..40 { docked.step(1.,0.,0.05); s.set_input(0.,0.,0.,0.,0.); s.step(0.05); }
        assert!(docked.pos.dist(local) > 10.);
        assert_eq!(s.pilot.pos, pose);
        assert_eq!(s.pilot.fuel, fuel);
        s.pilot.docked_station_id = None;
        assert!(!docked.valid_for(&s.pilot), "departing docked walk must end");
    }
    #[test]
    fn manual_flight_walk_has_no_autopilot_or_thrust_side_effect() {
        let mut s=yorunge_core::Simulation::new();
        assert!(DeckWalk::available(&s.pilot));
        assert!(s.pilot.autopilot.is_none());
        let mut walk=DeckWalk::new(&s.pilot);
        let origin=s.pilot.pos;
        let walk_origin=walk.pos;
        let fuel=s.pilot.fuel;
        for _ in 0..40 {
            walk.step(1.,0.,0.05);
            s.set_input(0.,0.,0.,0.,0.);
            s.step(0.05);
        }
        assert!(walk.pos.dist(walk_origin)>10.);
        assert_eq!(s.pilot.pos,origin);
        assert_eq!(s.pilot.fuel,fuel);
        assert!(s.pilot.autopilot.is_none());
    }

    #[test]
    fn each_ship_has_bounded_deck_and_independent_walk_camera() {
        let mut sim = yorunge_core::Simulation::new();
        for class in yorunge_core::ships::ShipClass::all() {
            sim.pilot.ship.class = *class;
            let mut walk = DeckWalk::new(&sim.pilot);
            let bytes = mesh(walk.layout);
            let vertices = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            assert!(vertices > 100 && vertices < 65535, "{} cabin vertices: {vertices}", class.spec().id);
            assert_eq!((bytes.len() - 4 - vertices*40) % 6, 0);
            let origin = sim.pilot.pos;
            let before = walk.pos;
            for _ in 0..30 { walk.step(1.,0.,0.05); }
            assert!(walk.pos.dist(before) > 15.);
            for _ in 0..300 { walk.step(1.,1.,0.05); }
            assert!(walk.pos.x.abs() <= walk.layout.half_width - 9.);
            assert!(walk.pos.z >= -walk.layout.half_length + 7.);
            assert_eq!(sim.pilot.pos, origin);
            let (_, cam) = walk.camera(&sim.pilot);
            assert!((cam.forward.len()-1.).abs() < 1e-9);
        }
    }
}
