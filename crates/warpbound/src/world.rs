use std::collections::HashMap;
use wgpu::{util::DeviceExt, *};
use yorunge_core::{
    math::Vec3,
    universe::{BodyKind, Sky, StationKind},
    Simulation,
};
const SLOT: u64 = 256;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
struct Mesh {
    vertices: Buffer,
    indices: Buffer,
    count: u32,
}
impl Mesh {
    fn new(d: &Device, bytes: &[u8]) -> Self {
        let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let (v, i) = bytes[4..].split_at(n * 40);
        let upload = |contents, usage| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
        };
        Self {
            vertices: upload(v, BufferUsages::VERTEX),
            indices: upload(i, BufferUsages::INDEX),
            count: (i.len() / 2) as u32,
        }
    }
}
pub struct World {
    pub bay_progress: f64,
    pub bay_camera: Option<(f64, f64)>,
    pub bay_look: (f64, f64),
    pub orbit: Option<crate::orbit::Orbit>,
    meshes: HashMap<&'static str, Mesh>,
    pipelines: [RenderPipeline; 7],
    layout: BindGroupLayout,
    texture: TextureView,
    panorama: TextureView,
    sampler: Sampler,
    buffer: Buffer,
    bindings: BindGroup,
    depth: TextureView,
    commands: Vec<(usize, &'static str)>,
    bytes: Vec<u8>,
}
fn depth(d: &Device, c: &SurfaceConfiguration) -> TextureView {
    d.create_texture(&TextureDescriptor {
        label: Some("World depth"),
        size: Extent3d {
            width: c.width,
            height: c.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: DEPTH,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
    .create_view(&Default::default())
}
fn bindings(
    d: &Device,
    layout: &BindGroupLayout,
    texture: &TextureView,
    panorama: &TextureView,
    sampler: &Sampler,
    count: u64,
) -> (Buffer, BindGroup) {
    let buffer = d.create_buffer(&BufferDescriptor {
        label: Some("Object transforms"),
        size: count * SLOT,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: BufferSize::new(SLOT),
                }),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(texture),
            },
            BindGroupEntry {
                binding: 3,
                resource: BindingResource::TextureView(panorama),
            },
            BindGroupEntry {
                binding: 2,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    });
    (buffer, group)
}
impl World {
    pub fn new(d: &Device, q: &Queue, c: &SurfaceConfiguration, target: TextureFormat) -> Self {
        macro_rules! models {($($name:literal),*)=>{HashMap::from([$(( $name, Mesh::new(d,include_bytes!(concat!("../assets/",$name,".mesh")))),)*])}}
        let meshes = models!(
            "sphere",
            "bay",
            "shuttlebay",
            "crew_idle",
            "crew_walk_a",
            "crew_walk_b",
            "hatch",
            "crust",
            "oceanic",
            "giant",
            "ring",
            "hub",
            "refinery",
            "mining",
            "outpost",
            "research",
            "shipyard",
            "mekik",
            "yuk_gemisi",
            "kesif",
            "madenci",
            "kragor",
            "rock0",
            "rock1",
            "rock2"
        );
        let mut img =
            image::load_from_memory(include_bytes!("../../../web/assets/ship-hull-tex.jpg"))
                .unwrap()
                .to_rgba8();
        // Match the web hull's trilinear filtering on distant ships and ports.
        let (width, height) = img.dimensions();
        let levels = width.max(height).ilog2() + 1;
        let mut pixels = Vec::with_capacity(img.len() * 4 / 3 + 4);
        pixels.extend_from_slice(&img);
        for level in 1..levels {
            img =
                image::imageops::thumbnail(&img, (width >> level).max(1), (height >> level).max(1));
            pixels.extend_from_slice(&img);
        }
        let texture = d
            .create_texture_with_data(
                q,
                &TextureDescriptor {
                    label: Some("Hull"),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    mip_level_count: levels,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                util::TextureDataOrder::LayerMajor,
                &pixels,
            )
            .create_view(&Default::default());
        let mut art =
            image::load_from_memory(include_bytes!("../../../web/assets/station-hangar.jpg"))
                .unwrap()
                .to_rgba8();
        let visibility = image::load_from_memory(include_bytes!("../assets/bay-depth.png"))
            .unwrap()
            .to_luma8();
        assert_eq!(visibility.dimensions(), art.dimensions());
        for (pixel, depth) in art.pixels_mut().zip(visibility.pixels()) {
            pixel[3] = depth[0];
        }
        let panorama = d
            .create_texture_with_data(
                q,
                &TextureDescriptor {
                    label: Some("Shuttlebay 01"),
                    size: Extent3d {
                        width: art.width(),
                        height: art.height(),
                        depth_or_array_layers: 1,
                    },
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    mip_level_count: 1,
                    sample_count: 1,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                util::TextureDataOrder::LayerMajor,
                &art,
            )
            .create_view(&Default::default());
        let sampler = d.create_sampler(&SamplerDescriptor {
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: BufferSize::new(SLOT),
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 3,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let (buffer, bindings) = bindings(d, &layout, &texture, &panorama, &sampler, 64);
        let pipeline_layout = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |name: &str, vs: &'static str, fs: &'static str| {
            let shader = |shader: &'static str, stage| {
                d.create_shader_module(ShaderModuleDescriptor {
                    label: Some(name),
                    source: ShaderSource::Glsl {
                        shader: shader.into(),
                        stage,
                        defines: Default::default(),
                    },
                })
            };
            let transparent = matches!(name, "RING" | "CORONA" | "SKY");
            d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: VertexState {
                    module: &shader(vs, naga::ShaderStage::Vertex),
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    buffers: &[VertexBufferLayout {
                        array_stride: 40,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4],
                    }],
                },
                fragment: Some(FragmentState {
                    module: &shader(fs, naga::ShaderStage::Fragment),
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: target,
                        blend: if matches!(name, "CORONA" | "SKY") {
                            Some(BlendState {
                                color: BlendComponent {
                                    src_factor: BlendFactor::One,
                                    dst_factor: BlendFactor::One,
                                    operation: BlendOperation::Add,
                                },
                                alpha: BlendComponent::OVER,
                            })
                        } else {
                            transparent.then_some(BlendState::ALPHA_BLENDING)
                        },
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: !transparent,
                    depth_compare: CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        macro_rules! program {
            ($name:literal) => {
                pipeline(
                    $name,
                    include_str!(concat!("../assets/", $name, ".VS")),
                    include_str!(concat!("../assets/", $name, ".FS")),
                )
            };
        }
        let pipelines = [
            program!("PLANET"),
            program!("STATION"),
            program!("SHIP"),
            program!("RING"),
            pipeline(
                "CORONA",
                include_str!("../assets/PLANET.VS"),
                include_str!("../assets/PLANET.FS"),
            ),
            program!("SKY"),
            pipeline(
                "BAY",
                include_str!("../assets/SHIP.VS"),
                include_str!("../assets/BAY.FS"),
            ),
        ];
        Self {
            bay_progress: 1.,
            bay_camera: None,
            bay_look: (0., 0.),
            orbit: None,
            meshes,
            pipelines,
            layout,
            texture,
            panorama,
            sampler,
            buffer,
            bindings,
            depth: depth(d, c),
            commands: vec![],
            bytes: vec![],
        }
    }
    pub fn resize(&mut self, d: &Device, c: &SurfaceConfiguration) {
        self.depth = depth(d, c);
    }
    pub fn bay_basis(&self) -> yorunge_core::math::Basis {
        let (yaw, pitch) = self.bay_look;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        yorunge_core::math::Basis {
            right: Vec3::new(cy, 0., -sy),
            up: Vec3::new(-sy * sp, cp, -cy * sp),
            forward: Vec3::new(sy * cp, sp, cy * cp),
        }
    }
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
        sim: &Simulation,
        aspect: f64,
    ) {
        self.prepare(sim, aspect);
        if self.buffer.size() < self.bytes.len() as u64 {
            (self.buffer, self.bindings) = bindings(
                d,
                &self.layout,
                &self.texture,
                &self.panorama,
                &self.sampler,
                self.commands.len().next_power_of_two() as u64,
            );
        }
        q.write_buffer(&self.buffer, 0, &self.bytes);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("World"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let mut current = None;
        for (i, &(p, id)) in self.commands.iter().enumerate() {
            if current != Some(p) {
                pass.set_pipeline(&self.pipelines[p]);
                current = Some(p);
            }
            let m = &self.meshes[id];
            pass.set_bind_group(0, &self.bindings, &[(i as u64 * SLOT) as u32]);
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_index_buffer(m.indices.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(0..m.count, 0, 0..1);
        }
    }
    fn prepare(&mut self, sim: &Simulation, aspect: f64) {
        self.bytes.clear();
        self.commands.clear();
        let pilot = &sim.pilot;
        let Some(sys) = sim
            .universe
            .systems
            .iter()
            .find(|s| s.id == pilot.system_id)
        else {
            return;
        };
        let berth = pilot
            .docked_station_id
            .as_deref()
            .and_then(|id| sys.stations.iter().find(|st| st.id == id));
        let (eye, cam) = self
            .orbit
            .as_ref()
            .map_or((pilot.pos, pilot.basis), |o| o.camera(pilot));
        let (eye, cam) = if berth.is_some() {
            (Vec3::ZERO, self.bay_basis())
        } else {
            (eye, cam)
        };
        let time = sim.time_sec;
        let star = sys.bodies.iter().find(|b| b.kind == BodyKind::Star);
        let zero = Vec3::ZERO;
        let x = Vec3::new(1., 0., 0.);
        let y = Vec3::new(0., 1., 0.);
        let z = Vec3::new(0., 0., 1.);
        let identity = [x, y, z];
        // Column-major projection with WebGL's focal length and wgpu's [0,1] depth.
        let far = 280000.;
        let near = 2.5;
        let k = far / (far - near);
        let mut add = |pipeline,
                       id: &'static str,
                       pos: Vec3,
                       radius: f64,
                       spin: f64,
                       kind: f64,
                       light: Vec3,
                       tint: Vec3,
                       axes: [Vec3; 3]| {
            let rel = pos.sub(eye);
            if berth.is_none() && rel.dot(cam.forward) + radius * 3. < near {
                return;
            }
            self.commands.push((pipeline, id));
            let start = self.bytes.len();
            let row = |v: Vec3, w| [v.x, v.y, v.z, w];
            for block in [
                [1.66 / aspect, 0., 0., 0.],
                [0., 1.66, 0., 0.],
                [0., 0., k, 1.],
                [0., 0., -near * k, 0.],
                row(cam.right, time),
                row(cam.up, spin),
                row(cam.forward, kind),
                row(rel, radius),
                row(light, 0.),
                row(tint, 0.),
                row(axes[0], 0.),
                row(axes[1], 0.),
                row(axes[2], 0.),
            ] {
                for f in block {
                    self.bytes.extend_from_slice(&(f as f32).to_le_bytes());
                }
            }
            self.bytes.resize(start + SLOT as usize, 0);
        };
        // Keep the live 3D nebula skybox centered on the eye — both in space AND visible through the open hangar front!
        let seed = sys.id.bytes().fold(2166136261u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(16777619)
        });
        let palettes = [
            (
                Vec3::new(0.09, 0.35, 0.57),
                Vec3::new(0.56, 0.28, 0.68),
                0.38,
            ),
            (
                Vec3::new(0.68, 0.25, 0.09),
                Vec3::new(0.95, 0.63, 0.29),
                -0.54,
            ),
            (
                Vec3::new(0.13, 0.27, 0.75),
                Vec3::new(0.18, 0.85, 0.88),
                0.65,
            ),
            (
                Vec3::new(0.34, 0.11, 0.52),
                Vec3::new(0.81, 0.19, 0.36),
                -0.24,
            ),
        ];
        let (gas, core, tilt) = palettes[match sys.id.as_str() {
            "merkez" => 0,
            "kusak" => 1,
            "sinir" => 2,
            "karanlik_kusak" => 3,
            _ => seed as usize % palettes.len(),
        }];
        let (comet_dir, away) = if sys.sky == Sky::Comet {
            let angle = time * 0.014 + 0.24 + 0.12 * (seed as f64).sin();
            let radial = Vec3::new(angle.sin(), 0.12, angle.cos()).norm();
            let primary = star.map_or(Vec3::ZERO, |s| s.pos);
            let nucleus = primary.add(radial.scale(68000.));
            (nucleus.sub(eye).norm(), radial)
        } else {
            (y, z)
        };
        add(
            5,
            "sphere",
            eye,
            1000.,
            tilt,
            f64::from(seed % 4096),
            gas,
            core,
            [x.scale(sys.sky as u8 as f64), comet_dir, away],
        );
        if let Some(st) = berth {
            use StationKind::*;
            let accent = match st.kind {
                TradeHub => Vec3::new(0.24, 0.91, 0.98),
                Outpost => Vec3::new(0.28, 0.98, 0.66),
                Research => Vec3::new(0.56, 0.49, 1.),
                Refinery => Vec3::new(1., 0.42, 0.17),
                MiningPost => Vec3::new(1., 0.69, 0.07),
                Shipyard => Vec3::new(0.22, 0.69, 1.),
            };
            let smooth = |u: f64| {
                let v = u.clamp(0., 1.);
                v * v * (3. - 2. * v)
            };
            let t = self.bay_progress;
            let travel = smooth(t);
            let gate = smooth((t - 0.05) / 0.36);
            let origin = Vec3::new(
                0.,
                -4. * (1. - smooth((t - 0.58) / 0.4)),
                87. * (1. - travel),
            );
            let bay_origin = if let Some((horizontal, vertical)) = self.bay_camera {
                Vec3::new(
                    -horizontal * 5.0 - (time * 0.46).sin() * 1.1,
                    vertical * 1.8 - 0.5,
                    -2.2 - 1.2 * (time * 0.29).sin(),
                )
            } else {
                origin
            };
            if self.bay_camera.is_none() && bay_origin.z > 10. {
                add(6, "bay", bay_origin, 1., 0., 0., zero, accent, identity);
            }
            add(6, "shuttlebay", bay_origin, 1., 0., 1., zero, accent, identity);
            // Render real high-detail 3D WARPBOUND ships parked on the illuminated hangar pads!
            let bay_light = Vec3::new(0.14, 0.96, -0.24).norm();
            let parked_ships: [(&str, Vec3, f64, Vec3); 6] = [
                ("mekik", Vec3::new(-11.5, -6.55, 21.0), 2.35, Vec3::new(0.65, 0., 0.76)),
                ("kesif", Vec3::new(-10.5, -6.45, 36.5), 2.55, Vec3::new(0.55, 0., 0.84)),
                ("madenci", Vec3::new(-10.0, -6.40, 47.0), 2.25, Vec3::new(0.42, 0., 0.91)),
                ("yuk_gemisi", Vec3::new(11.5, -6.30, 21.0), 2.55, Vec3::new(-0.65, 0., 0.76)),
                ("mekik", Vec3::new(10.5, -6.55, 36.5), 2.30, Vec3::new(-0.55, 0., 0.84)),
                ("kesif", Vec3::new(10.0, -6.45, 47.0), 2.45, Vec3::new(-0.42, 0., 0.91)),
            ];
            for (mesh_id, pos, scale, dir) in parked_ships {
                let fwd = dir.norm();
                let side = y.cross(fwd).norm();
                let up = fwd.cross(side).norm();
                add(
                    2,
                    mesh_id,
                    bay_origin.add(pos),
                    scale,
                    0.,
                    0.,
                    bay_light,
                    zero,
                    [side, up, fwd],
                );
            }
            // Animated 3D hangar personnel patrolling the flight deck, ship pads, and upper catwalks!
            let crew_routes: [(Vec3, Vec3, f64, f64, f64); 8] = [
                // Left flight-deck marshaller walking along the runway edge
                (Vec3::new(-6.4, -7.98, 17.5), Vec3::new(-6.4, -7.98, 34.0), 1.55, 0.0, 2.4),
                // Right flight-deck marshaller walking along the runway edge
                (Vec3::new(6.4, -7.98, 39.0), Vec3::new(6.4, -7.98, 21.0), 1.45, 3.1, 2.2),
                // Left maintenance technician inspecting parked ships
                (Vec3::new(-8.2, -7.98, 25.5), Vec3::new(-14.2, -7.98, 28.5), 1.25, 1.4, 3.0),
                // Right maintenance technician walking between ships and support carts
                (Vec3::new(14.0, -7.98, 23.0), Vec3::new(8.0, -7.98, 30.0), 1.30, 5.2, 2.6),
                // Far-left cargo deck tech near outer pad
                (Vec3::new(-7.4, -7.98, 41.0), Vec3::new(-12.6, -7.98, 42.5), 1.20, 2.3, 2.8),
                // Far-right deck tech near outer pad
                (Vec3::new(7.4, -7.98, 43.0), Vec3::new(12.6, -7.98, 41.5), 1.18, 6.7, 2.5),
                // Upper-left Operations Deck catwalk officer
                (Vec3::new(-16.8, 3.80, 14.0), Vec3::new(-16.8, 3.80, 38.0), 1.35, 0.8, 3.2),
                // Upper-right Operations Deck catwalk officer
                (Vec3::new(16.8, 3.80, 40.0), Vec3::new(16.8, 3.80, 16.0), 1.40, 4.5, 3.0),
            ];
            for (p0, p1, speed, phase, pause_s) in crew_routes {
                let seg = p1.sub(p0);
                let dist = seg.len().max(0.1);
                let walk_s = dist / speed;
                let half_cycle = walk_s + pause_s;
                let full_cycle = half_cycle * 2.0;
                let t_c = (time + phase).rem_euclid(full_cycle);
                let (pos, fwd, walking) = if t_c < walk_s {
                    let f = t_c / walk_s;
                    (p0.add(seg.scale(f)), seg.norm(), true)
                } else if t_c < half_cycle {
                    // Pause at p1 facing toward the runway center
                    let look_in = Vec3::new(-p1.x, 0., 0.).norm();
                    (p1, look_in, false)
                } else if t_c < half_cycle + walk_s {
                    let f = (t_c - half_cycle) / walk_s;
                    (p1.sub(seg.scale(f)), seg.scale(-1.0).norm(), true)
                } else {
                    let look_in = Vec3::new(-p0.x, 0., 0.).norm();
                    (p0, look_in, false)
                };
                let stride_phase = (time + phase) * speed * 2.1;
                let (mesh_id, bob) = if !walking {
                    ("crew_idle", 0.0)
                } else {
                    let step_a = stride_phase.sin() >= 0.0;
                    (
                        if step_a { "crew_walk_a" } else { "crew_walk_b" },
                        stride_phase.sin().abs() * 0.055,
                    )
                };
                let side = y.cross(fwd).norm();
                let up = fwd.cross(side).norm();
                add(
                    6,
                    mesh_id,
                    bay_origin.add(pos.add(Vec3::new(0., bob, 0.))),
                    1.,
                    0.,
                    1.,
                    zero,
                    accent,
                    [side, up, fwd],
                );
            }
            if self.bay_camera.is_none() {
                for side in [-1., 1.] {
                    if gate < 1. {
                        add(
                            6,
                            "hatch",
                            bay_origin.add(Vec3::new(side * gate * 16., 0., -44.)),
                            1.,
                            0.,
                            0.,
                            zero,
                            accent,
                            [x.scale(side), y, z],
                        );
                    }
                }
            }
            return;
        }
        let mut stars = Vec::new();
        for b in &sys.bodies {
            if !matches!(b.kind, BodyKind::Planet | BodyKind::Moon | BodyKind::Star) {
                continue;
            }
            let sun = b.kind == BodyKind::Star;
            let kind = if sun {
                20
            } else {
                include_str!("../assets/types.txt")
                    .lines()
                    .position(|t| t == b.planet_type)
                    .unwrap_or(19)
            };
            let light = star
                .filter(|_| !sun)
                .map_or(sys.sun_dir, |s| s.pos.sub(b.pos).norm());
            let rgb = u32::from_str_radix(b.color.trim_start_matches('#'), 16).unwrap_or(0xffdca8);
            let channel = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
            let color = Vec3::new(channel(16), channel(8), channel(0));
            if sun {
                stars.push((b, color));
            }
            // Airless rocks and moons never acquire an atmospheric effect.
            let effect = match (sys.sky, kind) {
                (Sky::Aurora, 4..=6 | 8 | 9 | 11..=16) if b.kind == BodyKind::Planet => 2.,
                (Sky::MeteorShower, 3..=16 | 18) if b.kind == BodyKind::Planet => 4.,
                _ => 0.,
            };
            add(
                0,
                match kind {
                    20 => "sphere",
                    4 | 13..=16 => "giant",
                    0..=2 | 7 | 10 | 17 | 19 => "crust",
                    _ => "oceanic",
                },
                b.pos,
                b.radius,
                time * if sun { 0.02 } else { 0.045 },
                kind as f64,
                light,
                color,
                [x.scale(effect), y, z],
            );
            if effect == 4. && eye.dist(b.pos) < b.radius * 4. {
                // Unlit by combustion: reflected sunlight only. The approaching
                // stream is cosmetic and has no collision or mining targets.
                for i in 0..32 {
                    let j = i as f64;
                    let phase = (j * 0.618034 + time * 0.014).fract();
                    let dir =
                        Vec3::new((j * 2.4).sin(), 0.42 * (j * 11.).cos(), (j * 2.4).cos()).norm();
                    let pos = b
                        .pos
                        .add(dir.scale(b.radius * (1.04 + 0.65 * (1. - phase))));
                    let size = (0.38 + 0.11 * (j * 7.).sin()) * (phase * 12.).min(1.);
                    if pos.dist(eye) < 1500. && size > 0.01 {
                        let (sn, cs) = (j + time * 0.52).sin_cos();
                        add(
                            2,
                            ["rock0", "rock1", "rock2"][i % 3],
                            pos,
                            size,
                            0.,
                            0.,
                            light,
                            zero,
                            [Vec3::new(cs, 0., sn), y, Vec3::new(-sn, 0., cs)],
                        );
                    }
                }
            }
        }
        for st in &sys.stations {
            use StationKind::*;
            let (name, rate) = match st.kind {
                TradeHub => ("hub", 0.1),
                Research => ("research", 0.1),
                Outpost => ("outpost", 0.1),
                MiningPost => ("mining", 0.04),
                Refinery => ("refinery", 0.1),
                Shipyard => ("shipyard", 0.),
            };
            add(
                1,
                name,
                st.pos,
                st.radius * 1.18,
                time * rate,
                0.,
                sys.sun_dir,
                zero,
                identity,
            );
        }
        if let Some(orbit) = &self.orbit {
            let id = pilot.ship.spec().id;
            let scale = match id {
                "yuk_gemisi" => 16.,
                "kesif" => 15.5,
                "madenci" => 14.5,
                _ => 12.5,
            };
            let b = pilot.basis;
            let (s, c) = orbit.bank.sin_cos();
            let right = b.right.scale(c).add(b.up.scale(s));
            let up = b.up.scale(c).sub(b.right.scale(s));
            let pos = pilot.pos.add(up.scale((time * 2.2).sin() * 0.28));
            add(
                2,
                id,
                pos,
                scale,
                0.,
                0.,
                sys.sun_dir,
                zero,
                [right, up, b.forward],
            );
        }
        let mut ship = |id, pos, scale, dir: Vec3| {
            let f = if dir.len() < 0.001 {
                z.scale(-1.)
            } else {
                dir.norm()
            };
            let r = if f.y.abs() > 0.95 { x } else { y }.cross(f).norm();
            add(
                2,
                id,
                pos,
                scale,
                0.,
                0.,
                sys.sun_dir,
                zero,
                [r, f.cross(r), f],
            );
        };
        for n in sim.economy.npcs.iter().filter(|n| n.system_id == sys.id) {
            let (mesh_id, scale) = match n.ship_id.as_str() {
                "madenci" => ("madenci", 18.),
                "kesif" => ("kesif", 19.5),
                "mekik" => ("mekik", 16.5),
                _ => ("yuk_gemisi", 20.),
            };
            ship(mesh_id, n.pos, scale, n.target_pos.sub(n.pos));
        }
        for r in sim
            .raiders
            .iter()
            .filter(|r| r.system_id == sys.id && r.respawn_timer <= 0.)
        {
            ship("kragor", r.pos, 26., r.dir);
        }
        for p in sim
            .remote_players
            .iter()
            .filter(|p| p.system_id == sys.id && p.docked_station_id.is_none())
        {
            let name = p.ship_name.to_lowercase();
            let (id, scale) = if ["kervan", "caravan", "yük", "yuk", "freighter"]
                .iter()
                .any(|s| name.contains(s))
            {
                ("yuk_gemisi", 20.)
            } else if ["kazıcı", "driller", "madenci", "mining"]
                .iter()
                .any(|s| name.contains(s))
            {
                ("madenci", 17.5)
            } else if ["ufuk", "horizon", "keşif", "kesif", "explorer"]
                .iter()
                .any(|s| name.contains(s))
            {
                ("kesif", 19.)
            } else {
                ("mekik", 16.)
            };
            ship(id, p.pos, scale, p.dir);
        }
        for (i, a) in sys
            .asteroids
            .iter()
            .filter(|a| a.pos.dist(pilot.pos) <= 15000.)
            .enumerate()
        {
            let (s, c) = (a.rot_phase + time * 0.14).sin_cos();
            let (st, ct) = (((i % 5) as f64 - 2.) * 0.28).sin_cos();
            add(
                2,
                ["rock0", "rock1", "rock2"][i % 3],
                a.pos,
                a.radius,
                0.,
                0.,
                sys.sun_dir,
                zero,
                [
                    Vec3::new(c, 0., -s),
                    Vec3::new(s * st, ct, c * st),
                    Vec3::new(s * ct, -st, c * ct),
                ],
            );
        }
        for b in sys.bodies.iter().filter(|b| b.has_rings) {
            let light = star.map_or(sys.sun_dir, |s| s.pos.sub(b.pos).norm());
            let rgb = u32::from_str_radix(b.color.trim_start_matches('#'), 16).unwrap_or(0xd8e2ec);
            let ch = |n: u32| ((rgb >> n) & 255) as f64 / 255.;
            let tint = if b.id == "mavi_dev" {
                Vec3::new(0.68, 0.84, 0.98)
            } else {
                Vec3::new(
                    0.52 + ch(16) * 0.42,
                    0.54 + ch(8) * 0.40,
                    0.56 + ch(0) * 0.38,
                )
            };
            add(3, "ring", b.pos, b.radius, 0., 0., light, tint, identity);
        }
        // Draw after opaque bodies so foreground planets eclipse the corona.
        for (b, color) in stars {
            add(
                4,
                "sphere",
                b.pos,
                b.radius * 1.65,
                time * 0.02,
                21.,
                zero,
                color,
                identity,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yorunge_core::math::Basis;

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn render_world() {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (d, q) = pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let config = SurfaceConfiguration {
            width: 1280,
            height: 720,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            present_mode: PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        let mut world = World::new(&d, &q, &config, config.format.add_srgb_suffix());
        let size = Extent3d {
            width: 1280,
            height: 720,
            depth_or_array_layers: 1,
        };
        let target = d.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: config.format,
            usage: config.usage,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let read = d.create_buffer(&BufferDescriptor {
            label: None,
            size: 1280 * 720 * 4,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut sim = Simulation::new();
        let mut render = |sim: &Simulation, name: &str| {
            world.bay_camera = (name == "inspect_bay").then_some((0.34, 0.15));
            world.orbit = name.starts_with("external").then(Default::default);
            if name.starts_with("external_") {
                let camera = world.orbit.as_mut().unwrap();
                camera.button(true);
                camera.moved(0., 0.);
                camera.moved(38., 75.);
                camera.button(false);
            }
            let mut enc = d.create_command_encoder(&Default::default());
            enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if matches!(
                name,
                "opening"
                    | "entry"
                    | "landing"
                    | "hangar"
                    | "inspect_bay"
                    | "bay_reference"
                    | "bay_approach"
                    | "services"
                    | "trade"
                    | "ships"
                    | "missions"
            ) {
                let mut docked = Simulation::new();
                docked.pilot.docked_station_id = Some("merkez_limani".into());
                world.bay_progress = match name {
                    "opening" => 0.21,
                    "entry" => 0.43,
                    "landing" => 0.76,
                    "bay_approach" => 0.85,
                    _ => 1.,
                };
                world.draw(&d, &q, &mut enc, &view, &docked, 1280. / 720.);
            } else if name != "transit" {
                world.draw(&d, &q, &mut enc, &view, sim, 1280. / 720.);
            }
            if matches!(
                name,
                "cockpit"
                    | "navigation"
                    | "missions"
                    | "ships"
                    | "trade"
                    | "services"
                    | "stars"
                    | "account"
                    | "comms"
                    | "discovery"
                    | "opening"
                    | "entry"
                    | "landing"
                    | "hangar"
                    | "inspect_bay"
                    | "unlocked"
                    | "combat"
                    | "transit"
                    | "boost"
                    | "offscreen"
                    | "charging"
                    | "arrival"
            ) {
                crate::cockpit::render_test(&d, &q, &mut enc, &view, name);
            }
            enc.copy_texture_to_buffer(
                target.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &read,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(1280 * 4),
                        rows_per_image: None,
                    },
                },
                size,
            );
            q.submit([enc.finish()]);
            read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            d.poll(Maintain::Wait);
            let rgb: Vec<u8> = read
                .slice(..)
                .get_mapped_range()
                .chunks_exact(4)
                .flat_map(|p| p[..3].iter().copied())
                .collect();
            read.unmap();
            assert!(rgb.iter().filter(|&&v| v > 15).count() > 1000, "{name}");
            if name == "inspect_bay" {
                assert_eq!(world.commands, vec![(6, "shuttlebay")]);
            }
            if name == "hangar" {
                // The hall surrounds the camera even after its origin passes behind it.
                assert!(world.commands.iter().any(|(_, mesh)| *mesh == "shuttlebay"));
                assert!(!world.commands.iter().any(|(_, mesh)| *mesh == "hatch"));
                assert!(
                    rgb.chunks_exact(3)
                        .filter(|p| p[2] > 80 && p[0] < 60)
                        .count()
                        > 5000
                );
            }
            if let Ok(dir) = std::env::var("WARPBOUND_FRAMES") {
                let mut ppm = b"P6\n1280 720\n255\n".to_vec();
                ppm.extend_from_slice(&rgb);
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ppm")), ppm)
                    .unwrap();
            }
            rgb
        };
        // Compare station silhouettes at the same distance and sun angle.
        let mut preview = Simulation::new();
        let sys = &mut preview.universe.systems[0];
        preview.pilot.system_id = sys.id.clone();
        preview.pilot.basis = Basis::identity();
        preview.pilot.pos = Vec3::ZERO;
        sys.sun_dir = Vec3::new(-0.45, 0.78, -0.52).norm();
        sys.bodies.clear();
        sys.asteroids.clear();
        sys.stations.truncate(1);
        sys.stations[0].pos = Vec3::new(0., 0., 1100.);
        sys.stations[0].radius = 260.;
        use StationKind::*;
        for (kind, name) in [
            (TradeHub, "station_hub"),
            (Research, "station_research"),
            (Outpost, "station_outpost"),
            (MiningPost, "station_mining"),
            (Refinery, "station_refinery"),
            (Shipyard, "station_shipyard"),
        ] {
            preview.universe.systems[0].stations[0].kind = kind;
            render(&preview, name);
        }
        preview.universe.systems[0].stations.clear();
        preview.universe.systems[0].sky = yorunge_core::universe::Sky::Comet;
        preview.pilot.pos = Vec3::new(13000., 0., 24000.);
        let comet = render(&preview, "sky_comet");
        preview.time_sec += 6.;
        assert!(comet != render(&preview, "sky_comet_later"));
        let reference = render(&sim, "bay_reference");
        let approach = render(&sim, "bay_approach");
        let changed = reference
            .iter()
            .zip(&approach)
            .filter(|(a, b)| a.abs_diff(**b) > 10)
            .count();
        assert!(
            changed > reference.len() / 8,
            "docking must reveal parallax"
        );
        render(&sim, "hub");
        render(&sim, "cockpit");
        render(&sim, "navigation");
        for n in [
            "missions",
            "ships",
            "trade",
            "services",
            "stars",
            "account",
            "comms",
            "discovery",
            "opening",
            "entry",
            "landing",
            "hangar",
            "inspect_bay",
            "unlocked",
        ] {
            render(&sim, n);
        }
        for name in [
            "combat",
            "transit",
            "boost",
            "offscreen",
            "charging",
            "arrival",
        ] {
            render(&sim, name);
        }
        render(&sim, "external");
        let original = sim.pilot.ship.class;
        for &class in yorunge_core::ships::ShipClass::all() {
            sim.pilot.ship.class = class;
            render(&sim, &format!("external_{}", class.spec().id));
        }
        sim.pilot.ship.class = original;
        for system in sim.universe.systems.clone() {
            sim.pilot.system_id = system.id.clone();
            sim.pilot.pos = Vec3::new(0., 0., 80000.);
            sim.pilot.basis = Basis::identity();
            render(&sim, &format!("sky_{}", system.id));
            let mut stars = system.bodies.iter().filter(|b| b.kind == BodyKind::Star);
            if let (Some(a), Some(b)) = (stars.next(), stars.next()) {
                let midpoint = a.pos.add(b.pos).scale(0.5);
                let distance = a.pos.dist(b.pos).max(6. * a.radius.max(b.radius));
                sim.pilot.pos = midpoint.sub(Vec3::new(0., 0., distance));
                sim.pilot.basis = Basis::identity();
                let first = render(&sim, "binary");
                sim.time_sec += 2.;
                assert!(first != render(&sim, "binary_later"));
                sim.time_sec -= 2.;
            }
            for body in system
                .bodies
                .iter()
                .filter(|b| matches!(b.kind, BodyKind::Planet | BodyKind::Star | BodyKind::Moon))
            {
                sim.pilot.pos = body.pos.sub(Vec3::new(0., 0., body.radius * 5.));
                sim.pilot.basis = Basis::identity();
                render(&sim, &body.id);
                if body.id == "mavi_dev" {
                    let forward = Vec3::new(0., -0.65, -0.76).norm();
                    let right = Vec3::new(-1., 0., 0.);
                    sim.pilot.pos = body.pos.sub(forward.scale(body.radius * 3.3));
                    sim.pilot.basis = Basis {
                        forward,
                        right,
                        up: forward.cross(right),
                    };
                    let polar = render(&sim, "polar_night");
                    let sector = sim
                        .universe
                        .systems
                        .iter()
                        .position(|s| s.id == system.id)
                        .unwrap();
                    sim.universe.systems[sector].sky = Sky::Clear;
                    assert!(polar != render(&sim, "polar_clear"));
                    sim.universe.systems[sector].sky = system.sky;
                }
            }
        }
        // A station behind an opaque star must not change any pixels.
        let sys = &mut sim.universe.systems[0];
        sim.pilot.system_id = sys.id.clone();
        sys.bodies.truncate(1);
        sys.stations.truncate(1);
        sys.stations[0].pos = sys.bodies[0].pos.add(Vec3::new(0., 0., 10000.));
        sim.pilot.pos = sys.bodies[0].pos.sub(Vec3::new(0., 0., 18000.));
        let hidden = render(&sim, "occluded");
        sim.universe.systems[0].stations.clear();
        assert!(hidden == render(&sim, "clear"));
    }
}
