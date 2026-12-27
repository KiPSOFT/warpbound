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
    yaw: f64,
    pitch: f64,
    last: Option<(f64, f64)>,
    dragging: bool,
    pub touch_forward: f64,
    pub touch_right: f64,
}
impl DeckWalk {
    pub fn available(pilot: &PilotState) -> bool {
        pilot.docked_station_id.is_none()
            && pilot.autopilot.as_ref().is_some_and(|ap| ap.stage != AutopilotStage::Docking)
    }
    pub fn new(pilot: &PilotState) -> Self {
        let layout = Layout::for_ship(pilot.ship.spec().id);
        Self { layout, pos: Vec3::new(0., 16.5, layout.half_length - 12.),
            yaw: std::f64::consts::PI, pitch: 0., last: None, dragging: false,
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
        let b = pilot.basis;
        let local = |v: Vec3| b.right.scale(v.x).add(b.up.scale(v.y)).add(b.forward.scale(v.z));
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let basis = Basis {
            right: local(Vec3::new(cy, 0., -sy)),
            up: local(Vec3::new(-sy*sp, cp, -cy*sp)),
            forward: local(Vec3::new(sy*cp, sp, cy*cp)),
        };
        (pilot.pos.add(local(self.pos)), basis)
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
    // Real recessed switch pocket, rubber actuator and etched key legend.
    // Label vertices carry UV and a compact legend selector, independently
    // from the physical cap and its mounting hardware.
    fn keycap(&mut self,x:f32,y:f32,z:f32,w:f32,d:f32,legend:u8) {
        let pocket=[0.055,0.065,0.072,0.36];
        let rubber=[0.12,0.135,0.145,0.438];
        self.chamfer([x,y,z],[w+0.10,0.11,d+0.09],0.075,pocket);
        self.chamfer([x,y+0.18,z],[w,0.155,d],0.10,rubber);
        let base=self.vertices.len() as u16;
        for (u,v) in [(0.,0.),(1.,0.),(1.,1.),(0.,1.)] {
            self.vertices.push([x+(u*2.-1.)*(w-0.09),y+0.339,z+(v*2.-1.)*(d-0.08),
                0.,1.,0.,u,v,legend as f32/32.,0.545]);
        }
        self.indices.extend([base,base+2,base+1,base,base+3,base+2]);
    }
    fn toggle(&mut self,x:f32,z:f32,y:f32,guarded:bool) {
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
    }
    fn encoder(&mut self,x:f32,z:f32,y:f32,r:f32) {
        let socket=[0.08,0.095,0.105,0.36];
        let metal=[0.37,0.39,0.40,0.31];
        let grip=[0.15,0.165,0.18,0.438];
        self.round_y(x,z,y,y+0.10,r+0.11,socket);
        self.round_y(x,z,y+0.10,y+0.21,r,metal);
        self.round_y(x,z,y+0.21,y+0.58,r-0.05,grip);
        let mut top=Vec::new();
        for k in (0..24).rev() {
            let a=k as f32*std::f32::consts::TAU/24.;
            let (sn,cs)=a.sin_cos();
            top.push([x+(r-0.06)*cs,y+0.58,z+(r-0.06)*sn]);
        }
        self.facet(&top,grip);
        // Knurl the grip rim with shallow, dark radial flutes.
        for k in 0..16 {
            let a=k as f32*std::f32::consts::TAU/16.;let (sn,cs)=a.sin_cos();
            self.cuboid([x+(r-0.05)*cs,y+0.39,z+(r-0.05)*sn],[0.042,0.15,0.042],metal);
        }
        self.cuboid([x,y+0.60,z+(r-0.11)*0.45],[0.055,0.025,(r-0.09)*0.43],[0.77,0.78,0.70,0.12]);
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
    let white = [0.70,0.72,0.74,0.70];
    let screen = [0.13,0.20,0.21,0.50];
    let hazard = [0.42,0.33,0.18,0.80];
    // Interlocking deck panels, enclosed overhead, aft bulkhead.
    g.cuboid([0.,-1.,0.],[w,1.,l],floor);
    g.cuboid([0.,31.,0.],[w,1.,l],wall);
    g.cuboid([0.,15.,-l],[w,15.,1.],wall);
    g.cuboid([0.,5.,l],[w,5.,1.],wall);
    g.cuboid([0.,27.,l],[w,4.,1.],wall);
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
            // Structural skeleton with a bevelled bend into overhead ribs.
            g.beam([side*(w-2.3),0.5,z],[side*(w-2.3),22.5,z],1.35,1.6,trim);
            g.beam([side*(w-2.3),22.5,z],[side*(w-8.0),29.2,z],1.35,1.6,trim);
            g.beam([side*(w-8.),29.2,z],[0.,29.2,z],0.95,1.6,trim);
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
            g.chamfer([side*(w-3.0),9.5,z],[2.85,0.75,5.35],0.42,trim);
            g.chamfer([side*(w-3.0),10.2,z],[2.25,0.22,3.6],0.16,screen);
            g.chamfer([side*(w-5.95),6.3,z],[0.15,2.65,3.65],0.1,wall);
            for n in 0..6 {
                let zz=z-2.9+n as f32;
                g.cuboid([side*(w-6.12),7.3,zz],[0.10,0.13,0.31],dark);
                g.cuboid([side*(w-5.6),10.5,zz],[0.24,0.13,0.24],if n%3==0 {accent}else{dark});
            }
            }
            // Floor maintenance trench with repeated dark grating, flush
            // with the deck so it does not create invisible obstacles.
            g.cuboid([side*(w-9.4),0.045,z],[1.0,0.045,length],dark);
            for n in 0..((length*2.)/0.62) as usize {
                g.cuboid([side*(w-9.4),0.095,z-length+n as f32*0.62],[0.93,0.055,0.14],trim);
            }
            // Recessed light panel, no large luminous rail.
            g.chamfer([side*5.5,29.6,z],[1.1,0.38,(spacing*0.27).min(6.)],0.2,dark);
            g.chamfer([side*5.5,29.13,z],[0.72,0.08,(spacing*0.24).min(5.7)],0.05,white);
            g.cuboid([side*6.3,0.03,z],[0.31,0.03,length],trim);
        }
        // Wide front windshield, with a deep sill, angled braces and
        // lowered pillars rather than a huge central obstruction.
        g.chamfer([side*(w*0.5),10.4,l-1.2],[w*0.46,0.48,0.65],0.22,trim);
        g.chamfer([side*(w*0.5),24.3,l-1.2],[w*0.46,0.48,0.65],0.22,trim);
        g.beam([side*(w-1.9),10.4,l-1.8],[side*(w-5.0),24.3,l-1.8],0.82,0.7,trim);
        g.chamfer([side*(w-1.6),17.2,l-1.2],[0.60,7.0,0.8],0.26,dark);
    }
    // Flight deck: a real curved console assembly and clear central footwell.
    let wing = (w*0.30).min(10.0);
    let cockpit_shell=[0.16,0.185,0.20,0.33];
    let cockpit_bezel=[0.065,0.078,0.085,0.36];
    let brushed=[0.44,0.46,0.47,0.31];
    let cushion=[0.14,0.165,0.18,0.44];
    let seat_shell=[0.20,0.22,0.245,0.33];
    let warm=[0.85,0.69,0.41,0.60];
    let screen_half = (wing*0.79).min(6.4);
    let central_z=l-4.1;
    g.chamfer([0.,9.25,central_z],[4.5,1.55,2.9],0.82,cockpit_shell);
    g.angled([0.,11.1,central_z],[4.4,0.35,2.95],-0.54,0.,cockpit_bezel);
    g.display([0.,11.45,central_z],[3.9,2.52],-0.54,0.,0.52);
    // Raised anti-glare brow and three inset annunciators above the MFD.
    g.chamfer([0.,13.13,l-2.05],[4.6,0.34,0.84],0.23,cockpit_bezel);
    for i in 0..3 {
        let x=-2.65+i as f32*2.65;
        g.chamfer([x,12.85,l-2.60],[1.16,0.22,0.28],0.13,dark);
        g.cuboid([x,12.92,l-2.90],[0.67,0.08,0.055],if i==1 {warm}else{accent});
    }
    // Two canted multifunction MFDs wrap around the pilot. Supports only
    // at the sides to leave a tactile footwell below the main display.
    for side in [-1.,1.] {
        let x=side*(wing+4.1);
        let z=l-4.9;
        let yaw=-side*0.20;
        g.chamfer([x,4.4,l-3.3],[wing*0.77,4.3,2.0],0.92,cockpit_shell);
        g.chamfer([x,4.4,l-5.27],[wing*0.59,3.32,0.18],0.14,trim);
        // Recessed access seams and vented electronics below the console.
        for k in 0..7 {
            g.cuboid([x-wing*0.47+k as f32*wing*0.94/6.,4.45,l-5.48],[0.12,2.08,0.065],cockpit_bezel);
        }
        g.angled([x,9.1,z],[wing,1.45,3.7],-0.35,yaw,cockpit_shell);
        g.angled([x,11.1,z+1.0],[screen_half+0.48,0.45,2.75],-0.66,yaw,cockpit_bezel);
        // The upper black glare shield stops short of the windshield.
        g.angled([x,13.72,z+3.1],[screen_half+0.50,0.27,0.65],-0.25,yaw,cockpit_bezel);
        g.display([x,11.5,z+1.0],[screen_half,2.41],-0.66,yaw,if side<0.{0.51}else{0.53});
        // Instrument screen sits inside an independent thin metal bezel. The
        // dark glass and key legends are separate surfaces. Group switches by
        // function instead of identical white squares spread over the panel.
        let key_width=wing*1.65;
        g.chamfer([x,9.91,z-2.25],[key_width*0.51,0.19,1.05],0.14,cockpit_bezel);
        let labels=if side<0. {[1,4,3,7,8,2]} else {[5,6,2,7,8,3]};
        for (k,legend) in labels.into_iter().enumerate() {
            let group=k/3;let slot=k%3;
            let xx=x+(group as f32-0.5)*key_width*0.51+(slot as f32-1.)*key_width*0.157;
            g.keycap(xx,10.11,z-2.28,(key_width*0.064).clamp(0.34,0.62),0.32,legend);
            // Individual small back-lit status apertures, not whole luminous buttons.
            if (side<0.&&legend==3)||(side>0.&&legend==2) {
                g.cuboid([xx,10.13,z-1.71],[0.21,0.047,0.065],if side<0.{accent}else{warm});
            }
        }
        for n in [-1.,1.] {
            g.encoder(x+n*wing*0.73,z-3.23,9.88,0.49);
            // Tapered mounting screws along the visible instrument bezel.
            g.round_y(x+n*(screen_half+0.25),z+0.75,10.95,11.04,0.12,brushed);
        }
        // A darker multi-function side console, switch guards and knobs.
        g.chamfer([side*(w-5.25),8.7,l-6.4],[2.1,1.05,3.8],0.47,cockpit_shell);
        g.display([side*(w-5.25),9.85,l-6.15],[1.63,2.65],-0.24,0.,if side<0.{0.52}else{0.53});
        for row in 0..3 {
            let zz=l-8.3+row as f32*0.76;
            g.encoder(side*(w-7.2),zz,9.37,0.27);
        }
        // A distinct switch strip on the lower instrument bay; protective
        // guard on one lever, realistic small bat switches elsewhere.
        let xx=side*(w-4.8);
        g.chamfer([xx,9.05,l-9.12],[1.72,0.30,0.73],0.18,cockpit_bezel);
        for i in 0..3 {g.toggle(xx+(i as f32-1.)*0.93,l-9.12,9.37,i==2&&side>0.);}
        // Armature joining the instrument console to the windshield sill.
        g.beam([side*(w-2.6),8.6,l-1.8],[side*(w-1.95),14.1,l-1.8],0.55,0.55,cockpit_shell);
    }
    let overhead_width=(w*0.47).min(11.7);
    g.chamfer([0.,25.95,l-2.65],[overhead_width,1.02,1.35],0.58,cockpit_shell);
    // Flat near-vertical recessed panel facing back to the pilot.
    g.angled([0.,25.45,l-3.81],[overhead_width-0.62,0.22,0.72],-1.35,0.,cockpit_bezel);
    g.display([0.,25.48,l-4.01],[overhead_width-0.92,0.55],-1.35,0.,0.54);
    for side in [-1.,1.] {
        let cx=side*(overhead_width+1.4);
        g.chamfer([cx,25.80,l-3.15],[1.0,0.85,1.05],0.38,cockpit_bezel);
        for i in 0..3 {
            g.cuboid([cx-0.58+i as f32*0.56,25.75,l-4.23],[0.16,0.17,0.065],if i==1{warm}else{accent});
        }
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
    g.cuboid([9.1,13.1,-l+2.2],[1.,0.92,0.10],screen);
    g.cuboid([0.,0.11,-l+5.],[7.5,0.11,0.55],hazard);
    g.bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn walking_does_not_interrupt_autopilot_and_ends_at_docking() {
        let mut s = yorunge_core::Simulation::new();
        assert!(!DeckWalk::available(&s.pilot));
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
        assert!(!DeckWalk::available(&s.pilot));
    }
    #[test]
    fn each_ship_has_bounded_deck_and_independent_walk_camera() {
        let mut sim = yorunge_core::Simulation::new();
        for class in yorunge_core::ships::ShipClass::all() {
            sim.pilot.ship.class = *class;
            let mut walk = DeckWalk::new(&sim.pilot);
            let bytes = mesh(walk.layout);
            let vertices = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            assert!(vertices > 100 && vertices < 65535);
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
