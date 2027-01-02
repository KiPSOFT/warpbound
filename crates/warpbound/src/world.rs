mod crew;
mod explosion;
mod landing;
use std::collections::{HashMap, VecDeque};
use wgpu::{util::DeviceExt, *};
use yorunge_core::{
    math::{Basis, Vec3},
    universe::{BodyKind, Sky, StationKind},
    Simulation,
};

fn planet_axes(ringed: bool) -> Basis {
    if !ringed {
        return Basis::identity();
    }
    // The existing axial tilt belongs to the world, not to the camera.
    // Both the planet's equator and the annulus use the same frame.
    let (sx, cx) = 0.38_f64.sin_cos();
    let (sz, cz) = (-0.24_f64).sin_cos();
    Basis {
        right: Vec3::new(cz, sz, 0.),
        up: Vec3::new(-sz * cx, cz * cx, sx),
        forward: Vec3::new(sz * sx, -cz * sx, cx),
    }
}

const SLOT: u64 = 256;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
struct Mesh {
    vertices: Buffer,
    indices: Buffer,
    count: u32,
    ship_bounds: Option<landing::Bounds>,
}
impl Mesh {
    fn new(d: &Device, bytes: &[u8], id: &str) -> Self {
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
            ship_bounds: yorunge_core::ships::ShipClass::all().iter()
                .any(|class| class.spec().id == id)
                .then(|| landing::Bounds::from_vertices(v)),
        }
    }
    fn quad(d: &Device) -> Self {
        let verts: [[f32; 10]; 4] = [
            [-1., -1., 0., 0., 0., 1., 1., 1., 1., 1.],
            [1., -1., 0., 0., 0., 1., 1., 1., 1., 1.],
            [1., 1., 0., 0., 0., 1., 1., 1., 1., 1.],
            [-1., 1., 0., 0., 0., 1., 1., 1., 1., 1.],
        ];
        let mut v = Vec::with_capacity(4 * 40);
        for vert in verts {
            for f in vert {
                v.extend_from_slice(&f.to_le_bytes());
            }
        }
        let mut i = Vec::with_capacity(6 * 2);
        for idx in [0u16, 1, 2, 0, 2, 3] {
            i.extend_from_slice(&idx.to_le_bytes());
        }
        let upload = |contents: &[u8], usage| {
            d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
        };
        Self {
            vertices: upload(&v, BufferUsages::VERTEX),
            indices: upload(&i, BufferUsages::INDEX),
            count: 6,
            ship_bounds: None,
        }
    }
}
fn ship_engines(mesh_id: &str) -> (&'static [(f64, f64, f64)], Vec3) {
    match mesh_id {
        "yuk_gemisi" => (
            &[
                (-0.61, 0.0, -1.29),
                (-0.20, 0.0, -1.29),
                (0.20, 0.0, -1.29),
                (0.61, 0.0, -1.29),
            ],
            Vec3::new(0.32, 0.85, 1.0),
        ),
        "madenci" => (
            &[(-0.206, 0.0, -1.16), (0.206, 0.0, -1.16)],
            Vec3::new(0.29, 0.84, 1.0),
        ),
        "kesif" => (
            &[(-0.680, 0.362, -1.280), (0.680, 0.362, -1.280)],
            Vec3::new(0.40, 0.92, 1.0),
        ),
        "poyraz" => (
            &[(-0.31, 0.035, -1.17), (0.31, 0.035, -1.17)],
            Vec3::new(0.36, 0.85, 1.0),
        ),
        "siper" => (
            &[(-0.61, -0.035, -1.16), (0.61, -0.035, -1.16)],
            Vec3::new(0.39, 1.0, 0.79),
        ),
        "atlas" => (
            &[(-0.69, 0.02, -1.42), (0.0, 0.02, -1.42), (0.69, 0.02, -1.42)],
            Vec3::new(0.36, 0.85, 1.0),
        ),
        "kragor" => (
            &[(-0.266, 0.0, -0.99), (0.266, 0.0, -0.99)],
            Vec3::new(1.0, 0.24, 0.18),
        ),
        _ => (
            &[(-0.165, 0.0, -1.03), (0.165, 0.0, -1.03)],
            Vec3::new(0.25, 0.89, 1.0),
        ),
    }
}
fn ship_wingtips(mesh_id: &str) -> &'static [(f64, f64, f64)] {
    match mesh_id {
        "poyraz" => &[(-1.128, 0.059, -0.802), (1.128, 0.059, -0.802)],
        "siper" => &[(-1.003, 0.023, -0.606), (1.003, 0.023, -0.606)],
        "atlas" => &[(-1.150, -0.256, -0.880), (1.150, -0.256, -0.880)],
        "kesif" => &[(-0.842, 0.366, -1.074), (0.842, 0.366, -1.074)],
        "madenci" => &[(-0.866, -0.066, -0.697), (0.866, -0.066, -0.697)],
        "yuk_gemisi" => &[(-0.881, -0.068, -0.888), (0.881, -0.068, -0.888)],
        "kragor" => &[(-1.697, 0.150, -0.550), (1.697, 0.150, -0.550)],
        _ => &[(-0.840, 0.038, -0.840), (0.840, 0.038, -0.840)],
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum TrailOwner {
    Player,
    Npc(String),
    Raider(String),
    Remote(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum TrailSlot {
    Engine(usize),
    Wing(usize),
}

struct TrailSample {
    pos: Vec3,
    time: f64,
    width: f64,
    color: Vec3,
    alpha: f64,
}

struct Trail {
    samples: VecDeque<TrailSample>,
    max_age: f64,
    jump_limit: f64,
    min_step: f64,
}

const RIBBON_STRIDE: u64 = 36;

fn player_ship_scale(id: &str) -> f64 {
    match id {
        "atlas" => 19.,
        "siper" => 16.,
        "poyraz" => 12.8,
        "yuk_gemisi" => 16.,
        "kesif" => 15.5,
        "madenci" => 14.5,
        _ => 12.5,
    }
}

fn remote_ship_mesh(ship_name: &str) -> (&'static str, f64) {
    let name = ship_name.to_lowercase();
    let includes = |tokens: &[&str]| tokens.iter().any(|s| name.contains(s));
    if includes(&["poyraz", "gale p-2"]) {
        ("poyraz", 16.5)
    } else if includes(&["siper", "bastion s-6"]) {
        ("siper", 20.)
    } else if includes(&["atlas a-9"]) {
        ("atlas", 23.)
    } else if includes(&["kervan", "caravan", "yük", "yuk", "freighter"]) {
        ("yuk_gemisi", 20.)
    } else if includes(&["kazıcı", "driller", "madenci", "mining"]) {
        ("madenci", 17.5)
    } else if includes(&["ufuk", "horizon", "keşif", "kesif", "explorer"]) {
        ("kesif", 19.)
    } else {
        ("mekik", 16.)
    }
}

// Retain every original pad, walkway and ship model. Only real occupied
// pilot berths get a parked hull; the other pads remain visibly empty.
fn parked_hangar_ships(sim: &Simulation, station_id: &str, building:bool, own_slot:Option<usize>, meshes:&HashMap<&'static str,Mesh>) -> Vec<(&'static str,Vec3,f64,Vec3)> {
    let mut pilots: Vec<_> = sim.remote_players.iter()
        .filter(|p|p.docked_station_id.as_deref()==Some(station_id) && sim.time_sec-p.last_sync_sec<45.).collect();
    pilots.sort_by(|a,b|a.pilot_name.cmp(&b.pilot_name));
    let pads = (0..if building {2}else{6}).filter(|i|Some(*i)!=own_slot);
    pilots.into_iter().zip(pads).map(|(pilot,slot)| {
        let (mesh,_)=remote_ship_mesh(&pilot.ship_name);
        let bounds=meshes[mesh].ship_bounds.expect("remote hull bounds");
        let (pos,basis,scale)=landing::parked_pose(bounds,player_ship_scale(mesh),building,slot);
        (mesh,pos,scale,basis.forward)
    }).collect()
}

pub struct World {
    pub bay_progress: f64,
    pub park_slot: Option<usize>,
    pub parking_motion: Option<(f64,bool)>,
    pub bay_camera: Option<(f64, f64)>,
    pub bay_look: (f64, f64),
    pub orbit: Option<crate::orbit::Orbit>,
    pub deck_walk: Option<crate::crew_deck::DeckWalk>,
    explosions: explosion::History,
    meshes: HashMap<&'static str, Mesh>,
    pipelines: [RenderPipeline; 11],
    layout: BindGroupLayout,
    texture: TextureView,
    panorama: TextureView,
    sky_cube: TextureView,
    sky_cube_faces: [TextureView; 6],
    sky_bake_pipeline: RenderPipeline,
    sky_bake_buf: Buffer,
    sky_bake_bg: BindGroup,
    baked_sky_key: Option<[u32; 8]>,
    pending_sky: Option<([u32; 8], [f32; 4], [f32; 4], f32)>,
    sampler: Sampler,
    buffer: Buffer,
    bindings: BindGroup,
    depth: TextureView,
    depth_size: (u32, u32),
    commands: Vec<(usize, &'static str)>,
    bytes: Vec<u8>,
    trails: HashMap<(TrailOwner, TrailSlot), Trail>,
    trail_time: f64,
    trail_system: String,
    ribbon_pipeline: RenderPipeline,
    ribbon_cam_buf: Buffer,
    ribbon_bindings: BindGroup,
    ribbon_vbuf: Buffer,
    ribbon_ibuf: Buffer,
    ribbon_cam_bytes: [u8; 112],
    ribbon_vertices: Vec<u8>,
    ribbon_indices: Vec<u32>,
    #[cfg(test)]
    hide_rings: bool,
}
fn depth_sized(d: &Device, width: u32, height: u32) -> TextureView {
    d.create_texture(&TextureDescriptor {
        label: Some("World depth"),
        size: Extent3d {
            width: width.max(1),
            height: height.max(1),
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
    sky_cube: &TextureView,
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
                binding: 4,
                resource: BindingResource::TextureView(sky_cube),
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
        macro_rules! models {($($name:literal),*)=>{HashMap::from([$(( $name, Mesh::new(d,include_bytes!(concat!("../assets/",$name,".mesh")), $name)),)*])}}
        let mut meshes = models!(
            "sphere",
            "bay",
            "shuttlebay",
            "pedestrian_gallery",
            "crew",
            "hatch",
            "crust",
            "oceanic",
            "giant",
            "ring",
            "hub",
            "refinery",
            "mining",
            "outpost",
            "construction_station",
            "construction_hangar",
            "research",
            "shipyard",
            "mekik",
            "yuk_gemisi",
            "kesif",
            "madenci",
            "poyraz",
            "siper",
            "atlas",
            "kragor",
            "capsule",
            "rock0",
            "rock1",
            "rock2",
            "asteroid0",
            "asteroid1",
            "asteroid2",
            "comet_nucleus"
        );
        meshes.insert("quad", Mesh::quad(d));
        meshes.insert("wreck_fragment", Mesh::new(d, &explosion::fragment_mesh(), "wreck_fragment"));
        for class in yorunge_core::ships::ShipClass::all() {
            let layout = crate::crew_deck::Layout::for_ship(class.spec().id);
            meshes.insert(layout.mesh, Mesh::new(d, &crate::crew_deck::mesh(layout), layout.mesh));
        }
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
                    binding: 4,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::Cube,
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
        let sky_cube_tex = d.create_texture(&TextureDescriptor {
            label: Some("Sky cube"),
            size: Extent3d {
                width: 512,
                height: 512,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: target,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let sky_cube_faces: [TextureView; 6] = std::array::from_fn(|face| {
            sky_cube_tex.create_view(&TextureViewDescriptor {
                label: Some("Sky cube face"),
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: face as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let sky_cube = sky_cube_tex.create_view(&TextureViewDescriptor {
            label: Some("Sky cube view"),
            dimension: Some(TextureViewDimension::Cube),
            base_array_layer: 0,
            array_layer_count: Some(6),
            ..Default::default()
        });
        let sky_bake_shader = d.create_shader_module(include_wgsl!("sky_bake.wgsl"));
        let sky_bake_bgl = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Sky bake layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: BufferSize::new(48),
                },
                count: None,
            }],
        });
        let sky_bake_buf = d.create_buffer(&BufferDescriptor {
            label: Some("Sky bake uniform"),
            size: 6 * SLOT,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_bake_bg = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Sky bake bindings"),
            layout: &sky_bake_bgl,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &sky_bake_buf,
                    offset: 0,
                    size: BufferSize::new(48),
                }),
            }],
        });
        let sky_bake_pl = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Sky bake pipeline layout"),
            bind_group_layouts: &[&sky_bake_bgl],
            push_constant_ranges: &[],
        });
        let sky_bake_pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Sky bake"),
            layout: Some(&sky_bake_pl),
            vertex: VertexState {
                module: &sky_bake_shader,
                entry_point: Some("vs_bake"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &sky_bake_shader,
                entry_point: Some("fs_bake"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: target,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let (buffer, bindings) = bindings(d, &layout, &texture, &panorama, &sky_cube, &sampler, 64);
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
            let transparent = matches!(name, "RING" | "CORONA" | "SKY" | "VFX_ADD" | "VFX_ALPHA");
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
                        blend: if matches!(name, "CORONA" | "SKY" | "VFX_ADD") {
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
                    depth_compare: if name == "SKY" {
                        CompareFunction::LessEqual
                    } else {
                        CompareFunction::Less
                    },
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
            program!("CREW"),
            pipeline(
                "VFX_ADD",
                include_str!("../assets/VFX.VS"),
                include_str!("../assets/VFX.FS"),
            ),
            pipeline(
                "VFX_ALPHA",
                include_str!("../assets/VFX.VS"),
                include_str!("../assets/VFX.FS"),
            ),
            pipeline("DECK", include_str!("../assets/SHIP.VS"), include_str!("../assets/DECK.FS")),
        ];
        let ribbon_shader = d.create_shader_module(include_wgsl!("ribbon.wgsl"));
        let ribbon_bgl = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Ribbon layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(112),
                },
                count: None,
            }],
        });
        let ribbon_cam_buf = d.create_buffer(&BufferDescriptor {
            label: Some("Ribbon cam"),
            size: 112,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ribbon_bindings = d.create_bind_group(&BindGroupDescriptor {
            label: Some("Ribbon bindings"),
            layout: &ribbon_bgl,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: ribbon_cam_buf.as_entire_binding(),
            }],
        });
        let ribbon_pl = d.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Ribbon pipeline layout"),
            bind_group_layouts: &[&ribbon_bgl],
            push_constant_ranges: &[],
        });
        let ribbon_pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Ribbon"),
            layout: Some(&ribbon_pl),
            vertex: VertexState {
                module: &ribbon_shader,
                entry_point: Some("vs_ribbon"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: RIBBON_STRIDE,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3, 1=>Float32x2, 2=>Float32x4],
                }],
            },
            fragment: Some(FragmentState {
                module: &ribbon_shader,
                entry_point: Some("fs_ribbon"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: target,
                    blend: Some(BlendState {
                        color: BlendComponent {
                            src_factor: BlendFactor::One,
                            dst_factor: BlendFactor::One,
                            operation: BlendOperation::Add,
                        },
                        alpha: BlendComponent::OVER,
                    }),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: false,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let ribbon_vbuf = d.create_buffer(&BufferDescriptor {
            label: Some("Ribbon vertices"),
            size: 256 * RIBBON_STRIDE,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ribbon_ibuf = d.create_buffer(&BufferDescriptor {
            label: Some("Ribbon indices"),
            size: 768 * 4,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            bay_progress: 1.,
            park_slot: None,
            parking_motion: None,
            bay_camera: None,
            bay_look: (0., 0.),
            orbit: None,
            deck_walk: None,
            explosions: explosion::History::default(),
            meshes,
            pipelines,
            layout,
            texture,
            panorama,
            sky_cube,
            sky_cube_faces,
            sky_bake_pipeline,
            sky_bake_buf,
            sky_bake_bg,
            baked_sky_key: None,
            pending_sky: None,
            sampler,
            buffer,
            bindings,
            depth: depth_sized(d, c.width, c.height),
            depth_size: (c.width.max(1), c.height.max(1)),
            commands: vec![],
            bytes: vec![],
            trails: HashMap::new(),
            trail_time: f64::NEG_INFINITY,
            trail_system: String::new(),
            ribbon_pipeline,
            ribbon_cam_buf,
            ribbon_bindings,
            ribbon_vbuf,
            ribbon_ibuf,
            ribbon_cam_bytes: [0; 112],
            ribbon_vertices: vec![],
            ribbon_indices: vec![],
            #[cfg(test)]
            hide_rings: false,
        }
    }
    pub fn resize_scene(&mut self, d: &Device, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if size == self.depth_size {
            return;
        }
        self.depth = depth_sized(d, size.0, size.1);
        self.depth_size = size;
    }
    pub fn depth_view(&self) -> &TextureView {
        &self.depth
    }
    #[allow(dead_code)]
    pub fn resize(&mut self, d: &Device, c: &SurfaceConfiguration) {
        self.resize_scene(d, c.width, c.height);
    }
    pub fn bay_basis(&self, aspect: f64) -> Basis {
        if self.bay_progress < 1. && self.bay_camera.is_none() {
            return landing::camera(self.bay_progress, aspect);
        }
        let (yaw, pitch) = self.bay_look;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        yorunge_core::math::Basis {
            right: Vec3::new(cy, 0., -sy),
            up: Vec3::new(-sy * sp, cp, -cy * sp),
            forward: Vec3::new(sy * cp, sp, cy * cp),
        }
    }
    #[allow(dead_code)]
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
        sim: &Simulation,
        aspect: f64,
    ) {
        self.draw_with_stars(d, q, encoder, view, sim, aspect, None);
    }
    pub fn draw_with_stars(
        &mut self,
        d: &Device,
        q: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
        sim: &Simulation,
        aspect: f64,
        stars: Option<(&RenderPipeline, &Buffer, u32)>,
    ) {
        self.prepare(sim, aspect);
        if self.buffer.size() < self.bytes.len() as u64 {
            (self.buffer, self.bindings) = bindings(
                d,
                &self.layout,
                &self.texture,
                &self.panorama,
                &self.sky_cube,
                &self.sampler,
                self.commands.len().next_power_of_two() as u64,
            );
        }
        q.write_buffer(&self.buffer, 0, &self.bytes);
        if !self.ribbon_indices.is_empty() {
            q.write_buffer(&self.ribbon_cam_buf, 0, &self.ribbon_cam_bytes);
            if self.ribbon_vbuf.size() < self.ribbon_vertices.len() as u64 {
                self.ribbon_vbuf = d.create_buffer(&BufferDescriptor {
                    label: Some("Ribbon vertices"),
                    size: (self.ribbon_vertices.len() as u64).next_power_of_two(),
                    usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            let idx_bytes_len = self.ribbon_indices.len() as u64 * 4;
            if self.ribbon_ibuf.size() < idx_bytes_len {
                self.ribbon_ibuf = d.create_buffer(&BufferDescriptor {
                    label: Some("Ribbon indices"),
                    size: idx_bytes_len.next_power_of_two(),
                    usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            q.write_buffer(&self.ribbon_vbuf, 0, &self.ribbon_vertices);
            let mut idx_bytes = Vec::with_capacity(idx_bytes_len as usize);
            for &idx in &self.ribbon_indices {
                idx_bytes.extend_from_slice(&idx.to_le_bytes());
            }
            q.write_buffer(&self.ribbon_ibuf, 0, &idx_bytes);
        }
        if let Some((key, gas_mode, core_tilt, seed_f)) = self.pending_sky {
            if self.baked_sky_key != Some(key) {
                let mut bake_bytes = [0u8; 6 * SLOT as usize];
                for face in 0..6usize {
                    let off = face * SLOT as usize;
                    let floats = [
                        gas_mode[0],
                        gas_mode[1],
                        gas_mode[2],
                        gas_mode[3],
                        core_tilt[0],
                        core_tilt[1],
                        core_tilt[2],
                        core_tilt[3],
                        face as f32,
                        seed_f,
                        0.0,
                        0.0,
                    ];
                    for (j, f) in floats.iter().enumerate() {
                        bake_bytes[off + j * 4..off + (j + 1) * 4]
                            .copy_from_slice(&f.to_le_bytes());
                    }
                }
                q.write_buffer(&self.sky_bake_buf, 0, &bake_bytes);
                for (face, face_view) in self.sky_cube_faces.iter().enumerate() {
                    let mut bake_pass = encoder.begin_render_pass(&RenderPassDescriptor {
                        label: Some("Sky bake"),
                        color_attachments: &[Some(RenderPassColorAttachment {
                            view: face_view,
                            resolve_target: None,
                            ops: Operations {
                                load: LoadOp::Clear(Color::BLACK),
                                store: StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    bake_pass.set_pipeline(&self.sky_bake_pipeline);
                    bake_pass.set_bind_group(
                        0,
                        &self.sky_bake_bg,
                        &[(face as u64 * SLOT) as u32],
                    );
                    bake_pass.draw(0..3, 0..1);
                }
                self.baked_sky_key = Some(key);
            }
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("World"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: Operations {
                    load: if stars.is_some() {
                        LoadOp::Clear(Color::BLACK)
                    } else {
                        LoadOp::Load
                    },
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
        let draw_cmd = |pass: &mut RenderPass<'_>,
                        current: &mut Option<usize>,
                        i: usize,
                        p: usize,
                        id: &'static str| {
            if *current != Some(p) {
                pass.set_pipeline(&self.pipelines[p]);
                *current = Some(p);
            }
            let m = &self.meshes[id];
            pass.set_bind_group(0, &self.bindings, &[(i as u64 * SLOT) as u32]);
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_index_buffer(m.indices.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(0..m.count, 0, 0..1);
        };
        for (i, &(p, id)) in self.commands.iter().enumerate() {
            if !matches!(p, 3 | 4 | 5 | 8 | 9) {
                draw_cmd(&mut pass, &mut current, i, p, id);
            }
        }
        if let Some((star_pipe, star_buf, star_count)) = stars {
            if star_count > 0 {
                pass.set_pipeline(star_pipe);
                pass.set_vertex_buffer(0, star_buf.slice(..));
                pass.draw(0..4, 0..star_count);
                current = None;
            }
        }
        for (i, &(p, id)) in self.commands.iter().enumerate() {
            if p == 5 {
                draw_cmd(&mut pass, &mut current, i, p, id);
            }
        }
        for (i, &(p, id)) in self.commands.iter().enumerate() {
            if matches!(p, 3 | 4 | 8 | 9) {
                draw_cmd(&mut pass, &mut current, i, p, id);
            }
        }
        if !self.ribbon_indices.is_empty() {
            pass.set_pipeline(&self.ribbon_pipeline);
            pass.set_bind_group(0, &self.ribbon_bindings, &[]);
            pass.set_vertex_buffer(0, self.ribbon_vbuf.slice(..));
            pass.set_index_buffer(self.ribbon_ibuf.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..self.ribbon_indices.len() as u32, 0, 0..1);
        }
    }
    /// The onboard cabin occupies the same local berth as the landed hull.
    /// Reuse the real landing transform, fitting the interior to the hull's
    /// bounds while preserving its proportions and the hangar's geometry.
    fn walk_frame(&self, sim: &Simulation, walk: &crate::crew_deck::DeckWalk) -> (Vec3, Basis, f64) {
        let pilot = &sim.pilot;
        if let Some((_, st)) = pilot.docked_station_id.as_deref().and_then(|id| sim.universe.find_station(id)) {
            let id = pilot.ship.spec().id;
            let bounds = self.meshes[id].ship_bounds.expect("player hull has bounds");
            let (ship,axes,scale)=if let Some(slot)=self.park_slot {
                landing::parked_pose(bounds,player_ship_scale(id),st.under_construction,slot)
            } else {
                let shot=landing::sample(bounds,player_ship_scale(id),1.,16./9.,st.under_construction);
                (shot.ship,shot.axes,shot.scale)
            };
            let size = bounds.max.sub(bounds.min).scale(scale);
            // Mesh reaches wall frames at +/- width, length and from -2 to 32.
            // Fit all three dimensions with a small clearance from the hull.
            let scale = (size.x / (2.*(walk.layout.half_width + 2.)))
                .min(size.z / (2.*(walk.layout.half_length + 2.)))
                .min(size.y / 36.) * 0.94;
            let center = bounds.max.add(bounds.min).scale(0.5 * size.z/(bounds.max.z-bounds.min.z));
            let origin = ship.add(axes.local_to_world(
                Vec3::new(center.x, center.y - 15.*scale, center.z)));
            (origin, axes, scale.max(0.001))
        } else {
            (pilot.pos, pilot.basis, 1.)
        }
    }
    pub fn walk_basis(&self, sim: &Simulation) -> Option<Basis> {
        let walk = self.deck_walk.as_ref().filter(|walk| walk.valid_for(&sim.pilot))?;
        if sim.pilot.docked_station_id.is_none() { return Some(walk.camera(&sim.pilot).1); }
        let (origin, basis, scale) = self.walk_frame(sim, walk);
        Some(walk.camera_in(origin, basis, scale).1)
    }
    // Ribbons contain camera-relative vertices from the preceding scene.
    // Discard both history and draw data when leaving ordinary space flight.
    pub fn clear_trails(&mut self) {
        self.trails.clear();
        self.trail_time = f64::NEG_INFINITY;
        self.trail_system.clear();
        self.ribbon_vertices.clear();
        self.ribbon_indices.clear();
    }
    fn prepare(&mut self, sim: &Simulation, aspect: f64) {
        self.bytes.clear();
        self.commands.clear();
        // Reset draw data before any early return (landing/hangar/warp).
        self.ribbon_vertices.clear();
        self.ribbon_indices.clear();
        self.pending_sky = None;
        let pilot = &sim.pilot;
        let Some(sys) = sim
            .universe
            .systems
            .iter()
            .find(|s| s.id == pilot.system_id)
        else {
            self.clear_trails();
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
        // The final external approach and the first hangar-local parking
        // shot use the same port coordinates. Ease into that shot before
        // touchdown, so removing the old black overlay does not reveal a
        // sudden zoom or a different camera direction at the seam.
        let (eye, cam) = if berth.is_none() && self.orbit.is_some() {
            pilot.autopilot.as_ref()
                .filter(|ap| ap.stage == yorunge_core::flight::AutopilotStage::Docking)
                .and_then(|ap| ap.target_station_id.as_deref())
                .and_then(|id| sys.stations.iter().find(|st| st.id == id))
                .map_or((eye, cam), |st| {
                    let id = pilot.ship.spec().id;
                    let port = st.docking_port();
                    let bounds = self.meshes[id].ship_bounds.expect("player hull has bounds");
                    let start = landing::parking_shot(bounds, player_ship_scale(id),
                        st.under_construction, 0, 0., false,
                        (port.approach.z-port.origin.z)/port.scale, port.scale, aspect);
                    let local_z = (pilot.pos.z-port.origin.z)/port.scale;
                    let t = ((local_z+12.)/32.).clamp(0.,1.);
                    let blend = t*t*(3.-2.*t);
                    let target = port.origin.add(start.eye.scale(port.scale))
                        .add(pilot.pos.sub(port.berth));
                    (eye.lerp(target, blend), Basis::from_forward(cam.forward.lerp(start.camera.forward, blend)))
                })
        } else { (eye, cam) };
        let landing = berth.and_then(|station| {
            let id=pilot.ship.spec().id;
            let bounds=self.meshes[id].ship_bounds.expect("player hull has bounds");
            if let (Some(slot),Some((t,departing)))=(self.park_slot,self.parking_motion) {
                let port=station.docking_port();
                return Some(landing::parking_shot(bounds,player_ship_scale(id),station.under_construction,slot,t,
                    departing,(port.approach.z-port.origin.z)/port.scale,port.scale,aspect));
            }
            if self.bay_progress<1. && self.bay_camera.is_none() {
                Some(landing::sample(bounds,player_ship_scale(id),self.bay_progress,aspect,station.under_construction))
            } else {None}
        });
        let deck_walk = self.deck_walk.clone().filter(|walk| walk.valid_for(pilot) && landing.is_none());
        if berth.is_some() || deck_walk.is_some()
            || pilot.flight_status() == yorunge_core::flight::FlightStatus::WarpTransit
        {
            self.clear_trails();
        } else if pilot.flight_status()==yorunge_core::flight::FlightStatus::Docking {
            self.trails.retain(|(owner,_),_| !matches!(owner,TrailOwner::Player));
        }
        let walk_frame = deck_walk.as_ref().map(|walk| self.walk_frame(sim, walk));
        let (eye, cam) = if let (Some(walk), Some((origin, basis, scale))) = (&deck_walk, walk_frame) {
            walk.camera_in(origin, basis, scale)
        } else if let Some(shot) = landing {
            (shot.eye, shot.camera)
        } else if let Some(st)=berth {
            if let Some(slot)=self.park_slot {
                let id=pilot.ship.spec().id;
                let bounds=self.meshes[id].ship_bounds.expect("player hull has bounds");
                let (ship,axes,scale)=landing::parked_pose(bounds,player_ship_scale(id),st.under_construction,slot);
                let eye=ship.add(axes.local_to_world(Vec3::new(0.,bounds.max.y*scale+0.5,bounds.max.z*scale*0.75)));
                let look=self.bay_basis(aspect);
                let cam=Basis{right:axes.local_to_world(look.right),up:axes.local_to_world(look.up),forward:axes.local_to_world(look.forward)};
                (eye,cam)
            } else { (Vec3::ZERO,self.bay_basis(aspect)) }
        } else {
            (eye, cam)
        };
        let time = sim.time_sec;
        let blast = self.explosions.update(sim, eye);
        let star = sys.bodies.iter().find(|b| b.kind == BodyKind::Star);
        let zero = Vec3::ZERO;
        let x = Vec3::new(1., 0., 0.);
        let y = Vec3::new(0., 1., 0.);
        let z = Vec3::new(0., 0., 1.);
        let identity = [x, y, z];
        // Column-major projection with WebGL's focal length and wgpu's [0,1] depth.
        let far = 280000.;
        // Keep the cabin's near clip proportional at berth scale.
        let near = 2.5 * walk_frame.map_or(1., |(_,_,scale)| scale);
        let k = far / (far - near);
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
            (
                Vec3::new(0.07, 0.44, 0.38),
                Vec3::new(0.32, 0.88, 0.62),
                0.48,
            ),
            (
                Vec3::new(0.52, 0.10, 0.22),
                Vec3::new(0.96, 0.46, 0.32),
                -0.42,
            ),
            (
                Vec3::new(0.18, 0.16, 0.62),
                Vec3::new(0.74, 0.34, 0.92),
                0.26,
            ),
            (
                Vec3::new(0.56, 0.38, 0.10),
                Vec3::new(0.24, 0.76, 0.82),
                -0.68,
            ),
        ];
        let (gas, core, tilt) = palettes[match sys.id.as_str() {
            "merkez" => 0,
            "kusak" => 1,
            "sinir" => 2,
            "karanlik_kusak" => 3,
            _ => seed as usize % palettes.len(),
        }];
        let sun_hex = star
            .map(|s| s.color.as_str())
            .unwrap_or(sys.sun_color.as_str());
        let sun_u32 = u32::from_str_radix(sun_hex.trim_start_matches('#'), 16).unwrap_or(0xffdf9e);
        let sun_rgb = Vec3::new(
            ((sun_u32 >> 16) & 255) as f64 / 255.,
            ((sun_u32 >> 8) & 255) as f64 / 255.,
            (sun_u32 & 255) as f64 / 255.,
        );
        use yorunge_core::celestial::CelestialKind;
        let celestial = sim.local_celestial_event();
        let sky = match celestial.map(|e| e.0) {
            Some(CelestialKind::CometPassage) => Sky::Comet,
            Some(CelestialKind::MeteorOutburst) => Sky::MeteorShower,
            _ => sys.sky,
        };
        let ibl_strength = if berth.is_some() {
            0.32
        } else if sky == Sky::Nebula {
            1.0
        } else {
            0.76
        };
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
            if berth.is_none() && !id.starts_with("deck_")
                && !matches!(id,"bay"|"shuttlebay"|"pedestrian_gallery"|"construction_hangar"|"hatch")
                && rel.dot(cam.forward) + radius * 3. < near {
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
                row(light, if pipeline == 10 {pilot.vel.len().min(9999.)} else {0.}),
                row(tint, if pipeline == 10 {pilot.autopilot.as_ref().map_or(-1.,|ap|ap.total_eta_sec.clamp(0.,9999.))} else {0.}),
                row(axes[0], if pipeline == 10 {pilot.basis.heading_deg()} else {0.}),
                row(axes[1], if pipeline == 10 {pilot.basis.pitch_deg()} else {0.}),
                row(axes[2], if pipeline == 10 {pilot.basis.right.y.atan2(pilot.basis.up.y)} else {0.}),
                row(gas, ibl_strength),
                row(core, tilt),
                row(sun_rgb, sky as u8 as f64),
            ] {
                for f in block {
                    self.bytes.extend_from_slice(&(f as f32).to_le_bytes());
                }
            }
            debug_assert_eq!(self.bytes.len() - start, SLOT as usize);
        };
        let timed_comet = sim.comet_observation_geometry();
        let (comet_dir, away, comet_scale) = if sky == Sky::Comet {
            let (nucleus, radial) = timed_comet.unwrap_or_else(|| {
                let angle=time*0.014+0.24+0.12*(seed as f64).sin();
                let radial=Vec3::new(angle.sin(),0.12,angle.cos()).norm();
                let primary=star.map_or(Vec3::ZERO,|s|s.pos);
                (primary.add(radial.scale(68000.)),radial)
            });
            (nucleus.sub(eye).norm(),radial,(68000./nucleus.dist(eye).max(1000.)).clamp(0.65,2.8))
        } else {
            (y,z,1.)
        };
        let seed_mod = seed % 4096;
        let is_dense = sky == Sky::Nebula;
        let sky_key = [
            seed_mod | ((is_dense as u32) << 16),
            (tilt as f32).to_bits(),
            (gas.x as f32).to_bits(),
            (gas.y as f32).to_bits(),
            (gas.z as f32).to_bits(),
            (core.x as f32).to_bits(),
            (core.y as f32).to_bits(),
            (core.z as f32).to_bits(),
        ];
        self.pending_sky = Some((
            sky_key,
            [
                gas.x as f32,
                gas.y as f32,
                gas.z as f32,
                if is_dense { 1.0 } else { 0.0 },
            ],
            [core.x as f32, core.y as f32, core.z as f32, tilt as f32],
            seed_mod as f32,
        ));
        add(
            5,
            "sphere",
            eye,
            1000.,
            tilt,
            f64::from(seed_mod),
            gas,
            core,
            [Vec3::new(sky as u8 as f64, celestial.and_then(|(k,_,t)|
                (k == CelestialKind::MeteorOutburst).then_some(t)).unwrap_or(-1.),
                if celestial.is_some_and(|e| e.0 == CelestialKind::CometPassage) { comet_scale } else { 0. }), comet_dir, away],
        );
        if let (Some(walk), Some((origin, b, scale))) = (&deck_walk, walk_frame) {
            let accent = walk.layout.accent;
            add(10, walk.layout.mesh, origin, scale,
                (pilot.fuel / pilot.ship.max_fuel().max(1.)).clamp(0.,1.),
                (pilot.hull / pilot.ship.max_hull().max(1.)).clamp(0.,1.),
                Vec3::new(walk.layout.half_width,walk.layout.half_length,walk.layout.bays as f64),
                Vec3::new(accent[0] as f64, accent[1] as f64, accent[2] as f64),
                [b.right, b.up, b.forward]);
            // The view remains inside the ship even while the warp animation
            // would otherwise replace the normal space scene.
            if pilot.flight_status() == yorunge_core::flight::FlightStatus::WarpTransit { return; }
        }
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
            let gate = if self.parking_motion.is_some() {1.} else {landing::gate_open(self.bay_progress)};
            let bay_origin = if deck_walk.is_some() { zero }
            else if let Some((horizontal, vertical)) = self.bay_camera {
                Vec3::new(
                    -horizontal * 5.0 - (time * 0.46).sin() * 1.1,
                    vertical * 1.8 - 0.5,
                    -2.2 - 1.2 * (time * 0.29).sin(),
                )
            } else {
                Vec3::ZERO
            };
            let bay_light = Vec3::new(0.14, 0.96, -0.24).norm();
            if let Some(shot) = landing {
                add(2, pilot.ship.spec().id, shot.ship, shot.scale, 0., 0., bay_light,
                    zero, [shot.axes.right, shot.axes.up, shot.axes.forward]);
            }
            if let Some(shot) = landing {
                let mouth = landing::mouth(st.under_construction);
                if shot.eye.z < mouth + 9. {
                    let mesh = if st.under_construction { "construction_station" } else {
                        match st.kind {
                            TradeHub => "hub", Research => "research", Outpost => "outpost",
                            MiningPost => "mining", Refinery => "refinery", Shipyard => "shipyard",
                        }
                    };
                    let (origin, scale, aperture) = landing::exterior(mesh);
                    add(1, mesh, origin, scale, 0.,
                        if st.under_construction { 1. } else { 0. },
                        Vec3::new(-0.48, 0.78, -0.40).norm(), aperture, [landing::PORT, y, z]);
                }
            }
            let (shadow_radius, shadow) =
                landing.map_or((0., zero), |shot| (shot.shadow_radius, shot.shadow));
            if st.under_construction {
                add(
                    6, "construction_hangar", bay_origin, 1., shadow_radius, 1., shadow,
                    Vec3::new(1., 0.47, 0.07), identity,
                );
                for (mesh_id,pos,scale,dir) in parked_hangar_ships(sim,&st.id,true,self.park_slot,&self.meshes) {
                    let fwd=dir.norm();let side=y.cross(fwd).norm();
                    add(2,mesh_id,pos,scale,0.,0.,bay_light,zero,[side,fwd.cross(side),fwd]);
                }
                return;
            }
            if landing.is_some() || deck_walk.is_some() || self.park_slot.is_some() {
                add(6, "bay", bay_origin, 1., 0., 0., zero, accent, identity);
            }
            add(6, "shuttlebay", bay_origin, 1., shadow_radius, 1., shadow, accent, identity);
            // The upper concourses have their own floor, existing staircase
            // access and guardrails. Dedicated fascias and wayfinding identify
            // the pedestrian-only level from the active flight deck below.
            add(6, "pedestrian_gallery", bay_origin, 1., 0., 1., zero, accent, identity);
            // Real pilot berths stay separate from the landing lane.
            for (mesh_id, pos, scale, dir) in parked_hangar_ships(sim,&st.id,false,self.park_slot,&self.meshes) {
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
            // Everyone remains on the raised, guarded pedestrian galleries.
            // The landing runway and all parked-ship pads are personnel-free.
            for (i, (a, b, speed, phase, pause)) in crew::gallery_routes().into_iter().enumerate() {
                let p = crew::pose(a, b, speed, phase, pause, time);
                let pos = bay_origin.add(p.pos);
                add(7, "crew", pos, 1., (i / 2) as f64, 0., p.feet[0], p.feet[1],
                    [p.forward, p.body, p.angles]);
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
        if let Some((nucleus,radial)) = timed_comet {
            let distance=nucleus.dist(eye);
            if distance<120000. {
                let elapsed=celestial.map_or(0.,|v|v.2);
                let (sn,cs)=(elapsed*0.003).sin_cos();
                let side=Vec3::new(cs,0.,sn);
                let dir=radial.scale(-1.);
                // Smooth bilobed comet with a genuine textured dirty-ice
                // material, not an angular asteroid or a resource node.
                add(0,"comet_nucleus",nucleus,145.,elapsed*0.003,22.,dir,
                    Vec3::new(0.58,0.58,0.55),[side,y,Vec3::new(-sn,0.,cs)]);
            }
        }
        let mut stars = Vec::new();
        let mut atmo_planets = Vec::new();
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
            } else if b.kind == BodyKind::Planet && !matches!(kind, 1 | 19 | 20) {
                let (atmo_col, atmo_density) = match kind {
                    0 => (Vec3::new(1.0, 0.36, 0.10), 0.78),
                    2 => (Vec3::new(0.98, 0.80, 0.24), 0.55),
                    3 => (Vec3::new(1.0, 0.82, 0.42), 1.05),
                    4 => (Vec3::new(1.0, 0.46, 0.18), 0.78),
                    5 => (Vec3::new(0.23, 0.51, 0.80), 0.70),
                    6 => (Vec3::new(0.24, 0.84, 1.0), 0.78),
                    7 => (Vec3::new(0.96, 0.76, 0.44), 0.55),
                    8 => (Vec3::new(0.32, 0.90, 0.72), 0.78),
                    9 => (Vec3::new(0.52, 0.82, 0.94), 0.78),
                    10 => (Vec3::new(0.92, 0.48, 0.28), 0.78),
                    11 => (Vec3::new(0.48, 0.52, 1.0), 0.78),
                    12 => (Vec3::new(0.58, 0.84, 1.0), 0.78),
                    13 => (Vec3::new(0.42, 0.78, 1.0), 0.78),
                    14 => (Vec3::new(0.95, 0.84, 0.58), 0.78),
                    15 => (Vec3::new(0.96, 0.62, 0.40), 0.78),
                    16 => (Vec3::new(0.32, 0.95, 0.76), 0.78),
                    17 => (Vec3::new(0.58, 0.90, 1.0), 0.78),
                    18 => (Vec3::new(0.96, 0.68, 0.32), 1.0),
                    _ => (Vec3::new(0.35, 0.72, 1.0), 0.78),
                };
                atmo_planets.push((b, light, atmo_col, atmo_density));
            }
            // Airless rocks and moons never acquire an atmospheric effect.
            let effect = match (sky, kind) {
                (Sky::Aurora, 4..=6 | 8 | 9 | 11..=16) if b.kind == BodyKind::Planet => 2.,
                (Sky::MeteorShower, 3..=16 | 18) if b.kind == BodyKind::Planet => 4.,
                _ => 0.,
            };
            let axes = planet_axes(b.has_rings);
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
                [Vec3::new(effect, if sun { celestial.and_then(|(k,phase,_)| (k==CelestialKind::SolarFlareDisplay)
                    .then_some((phase*std::f64::consts::PI).sin().max(0.))).unwrap_or(0.) } else {
                    celestial.and_then(|(k,_,elapsed)|(k==CelestialKind::MeteorOutburst).then_some(elapsed)).unwrap_or(0.)
                }, if effect==4. && celestial.is_some_and(|e|e.0==CelestialKind::MeteorOutburst){1.}else{0.}), axes.up, axes.forward],
            );
            if effect == 4. && eye.dist(b.pos) < b.radius * 4. {
                // Unlit by combustion: reflected sunlight only. The approaching
                // stream is cosmetic and has no collision or mining targets.
                for i in 0..32 {
                    let j = i as f64;
                    let event_time=celestial.and_then(|(k,_,e)|(k==CelestialKind::MeteorOutburst).then_some(e)).unwrap_or(time);
                    let phase = (j * 0.618034 + event_time * (0.009+0.008*(j*5.9).sin().abs())).fract();
                    let dir =
                        Vec3::new((j * 2.4).sin(), 0.42 * (j * 11.).cos(), (j * 2.4).cos()).norm();
                    let pos = b
                        .pos
                        .add(dir.scale(b.radius * (1.04 + 0.65 * (1. - phase))));
                    let size = (0.24 + 0.22 * (j * 7.).sin().abs()) * (phase * 12.).min(1.);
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
            let (name, accent) = if st.under_construction {
                ("construction_station", Vec3::new(1.,0.47,0.07))
            } else {
                match st.kind {
                    TradeHub => ("hub",Vec3::new(0.24,0.91,0.98)),
                    Research => ("research",Vec3::new(0.56,0.49,1.)),
                    Outpost => ("outpost",Vec3::new(0.28,0.98,0.66)),
                    MiningPost => ("mining",Vec3::new(1.,0.69,0.07)),
                    Refinery => ("refinery",Vec3::new(1.,0.42,0.17)),
                    Shipyard => ("shipyard",Vec3::new(0.22,0.69,1.)),
                }
            };
            // An authored port is fixed in world space. Use the exact same
            // mouth, cross-section and scaled runway for flight and docking.
            let port = st.docking_port();
            let offset = st.pos.sub(port.origin);
            let in_lane = pilot.autopilot.as_ref().is_some_and(|ap|
                ap.target_station_id.as_deref()==Some(st.id.as_str())
                && ap.stage==yorunge_core::flight::AutopilotStage::Docking)
                && eye.z>port.origin.z+(port.mouth+9.)*port.scale
                && (eye.x-port.origin.x).abs()<landing::PORT.x*port.scale;
            if !in_lane {
                add(1,name,st.pos,st.radius*1.18,0.,
                    if st.under_construction {1.} else {0.},sys.sun_dir,
                    Vec3::new(1.,offset.x,offset.y),[landing::PORT.scale(port.scale),y,z]);
            }
            if eye.dist(st.pos) < 4200. {
                let k = port.scale;
                if st.under_construction {
                    add(6,"construction_hangar",port.origin,k,0.,1.,zero,accent,identity);
                } else {
                    add(6,"bay",port.origin,k,0.,0.,zero,accent,identity);
                    add(6,"shuttlebay",port.origin,k,0.,1.,zero,accent,identity);
                    add(6,"pedestrian_gallery",port.origin,k,0.,1.,zero,accent,identity);
                    // Keep the physical exterior visible from every angle. A
                    // docking pilot's door slides aside before reaching it.
                    let active = pilot.autopilot.as_ref().is_some_and(|ap| ap.target_station_id.as_deref()==Some(st.id.as_str()));
                    let distance = pilot.pos.dist(port.approach);
                    let opening = if active {
                        if pilot.autopilot.as_ref().is_some_and(|ap| ap.stage==yorunge_core::flight::AutopilotStage::Docking) { 1. }
                        else { (1.-(distance-120.)/360.).clamp(0.,1.) }
                    } else { 0. };
                    for side in [-1.,1.] {
                        if opening < 1. {
                            add(6,"hatch",port.origin.add(Vec3::new(side*opening*16.,0.,-44.).scale(k)),
                                k,0.,0.,zero,accent,[x.scale(side),y,z]);
                        }
                    }
                    if eye.dist(st.pos)<1050. {
                        for (mesh,pos,size,dir) in parked_hangar_ships(sim,&st.id,false,None,&self.meshes) {
                            let fwd=dir.norm();
                            let right=y.cross(fwd).norm();
                            add(2,mesh,port.origin.add(pos.scale(k)),size*k,0.,0.,
                                Vec3::new(0.14,0.96,-0.24).norm(),zero,[right,fwd.cross(right),fwd]);
                        }
                        for (i,(a,b,speed,phase,pause)) in crew::gallery_routes().into_iter().enumerate() {
                            let p=crew::pose(a,b,speed,phase,pause,time);
                            add(7,"crew",port.origin.add(p.pos.scale(k)),k,(i/2) as f64,0.,p.feet[0],p.feet[1],
                                [p.forward,p.body,p.angles]);
                        }
                    }
                }
            }
        }
        for base in sim.kragor_bases.iter().filter(|base| base.system_id == pilot.system_id) {
            let (model, material) = if base.constructing {
                ("construction_station", 3.)
            } else {
                ("outpost", 2.)
            };
            add(1, model, base.pos, Simulation::KRAGOR_BASE_RADIUS, time * 0.028, material, sys.sun_dir, zero, identity);
        }
        if let Some(orbit) = &self.orbit {
            let id = pilot.ship.spec().id;
            let scale = player_ship_scale(id);
            let b = pilot.basis;
            let (s, c) = orbit.bank.sin_cos();
            let right = b.right.scale(c).add(b.up.scale(s));
            let up = b.up.scale(c).sub(b.right.scale(s));
            let mut pos = pilot.pos.add(up.scale((time * 2.2).sin() * 0.28));
            if let Some(st)=pilot.autopilot.as_ref()
                .filter(|ap|ap.stage==yorunge_core::flight::AutopilotStage::Docking)
                .and_then(|ap|ap.target_station_id.as_deref())
                .and_then(|sid|sys.stations.iter().find(|st|st.id==sid)) {
                let port=st.docking_port();
                let t=((pilot.pos.z-port.origin.z)/(20.*port.scale)).clamp(0.,1.);
                let settle=t*t*(3.-2.*t);
                let floor=if st.under_construction {-7.85}else{-8.};
                let hull=self.meshes[id].ship_bounds.expect("player hull bounds");
                let landed_y=port.origin.y+(floor+1.2)*port.scale-hull.min.y*scale;
                pos.y=pos.y*(1.-settle)+landed_y*settle;
            }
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
            ship(mesh_id, n.pos, scale, n.travel_dir());
        }
        for r in sim
            .raiders
            .iter()
            .filter(|r| r.system_id == sys.id && r.respawn_timer <= 0.)
        {
            ship("kragor", r.pos, 26. / r.loadout.class.speed(), r.dir);
        }
        for p in sim
            .remote_players
            .iter()
            .filter(|p| p.system_id == sys.id && p.docked_station_id.is_none())
        {
            let (id, scale) = remote_ship_mesh(&p.ship_name);
            ship(id, p.pos, scale, p.dir);
        }
        // Solid broken armor is rendered with other opaque geometry.
        for fragment in blast.fragments {
            add(2, "wreck_fragment", fragment.pos, fragment.radius, 0., 0.,
                sys.sun_dir, zero, fragment.axes);
        }
        for (i, d) in sim
            .drops
            .iter()
            .filter(|d| d.system == sys.id)
            .enumerate()
        {
            let phase = i as f64 * 1.7;
            let (s, c) = (time * 1.15 + phase).sin_cos();
            let (st, ct) = (0.42 + (time * 0.65 + phase).sin() * 0.25).sin_cos();
            add(
                2,
                "capsule",
                d.pos,
                12.,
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
        for (i, a) in sys
            .asteroids
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                // Keep a rock until its angular diameter really drops below
                // a pixel, instead of popping an entire belt at 15 km.
                a.pos.dist(eye) <= (a.radius * 750.).clamp(15000., 78000.)
            })
        {
            // Keep each asteroid's mesh and tilt stable as unrelated rocks
            // enter/leave the visibility radius during lateral motion.
            let (s, c) = (a.rot_phase + time * 0.14).sin_cos();
            let (st, ct) = (((i % 5) as f64 - 2.) * 0.28).sin_cos();
            add(
                0,
                ["asteroid0", "asteroid1", "asteroid2"][i % 3],
                a.pos,
                a.radius,
                0.,
                23.,
                star.map_or(sys.sun_dir, |s| s.pos.sub(a.pos).norm()),
                zero,
                [
                    Vec3::new(c, 0., -s),
                    Vec3::new(s * st, ct, c * st),
                    Vec3::new(s * ct, -st, c * ct),
                ],
            );
        }
        for b in sys.bodies.iter().filter(|b| b.has_rings) {
            #[cfg(test)]
            if self.hide_rings {
                break;
            }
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
            let axes = planet_axes(true);
            add(
                3, "ring", b.pos, b.radius, 0., 0., light, tint,
                [axes.right, axes.up, axes.forward],
            );
            // Close-range 3D orbiting ring ice & rock boulders
            let rel_eye = eye.sub(b.pos);
            let local_x = rel_eye.dot(axes.right);
            let local_y = rel_eye.dot(axes.up);
            let local_z = rel_eye.dot(axes.forward);
            let radial_r = (local_x * local_x + local_z * local_z).sqrt();
            if radial_r > b.radius * 1.22 && radial_r < b.radius * 2.45 && local_y.abs() < b.radius * 0.35 {
                let omega = 0.00035;
                let (so, co) = (omega * time).sin_cos();
                let rx = local_x * co + local_z * so;
                let rz = -local_x * so + local_z * co;
                let cell = 540.0;
                let cgx = (rx / cell).floor() as i64;
                let cgz = (rz / cell).floor() as i64;
                let hash_u = |a: i64, c: i64, s: u64| -> f64 {
                    let mut h = (a as u64).wrapping_mul(0x9E3779B97F4A7C15)
                        ^ (c as u64).wrapping_mul(0xBF58476D1CE4E5B9)
                        ^ s.wrapping_mul(0x94D049BB133111EB);
                    h ^= h >> 30;
                    h = h.wrapping_mul(0xBF58476D1CE4E5B9);
                    h ^= h >> 27;
                    h = h.wrapping_mul(0x94D049BB133111EB);
                    h ^= h >> 31;
                    (h & 0xFFFF_FFFF) as f64 / 4294967296.0
                };
                let mut idx = 0usize;
                for dz in -3_i64..=3 {
                    for dx in -3_i64..=3 {
                        let gx = cgx + dx;
                        let gz = cgz + dz;
                        if hash_u(gx, gz, 1) < 0.14 {
                            continue;
                        }
                        let h1 = hash_u(gx, gz, 2);
                        let h2 = hash_u(gx, gz, 3);
                        let h3 = hash_u(gx, gz, 4);
                        let h4 = hash_u(gx, gz, 5);
                        let h5 = hash_u(gx, gz, 6);
                        let h6 = hash_u(gx, gz, 7);
                        let bx = (gx as f64 + 0.15 + 0.70 * h1) * cell;
                        let bz = (gz as f64 + 0.15 + 0.70 * h2) * cell;
                        let lx = bx * co - bz * so;
                        let lz = bx * so + bz * co;
                        let br = (lx * lx + lz * lz).sqrt();
                        let t = (br / b.radius - 1.38) / (2.25 - 1.38);
                        if br < b.radius * 1.39 || br > b.radius * 2.23 || (t - 0.58).abs() < 0.05 || (t - 0.84).abs() < 0.02 {
                            continue;
                        }
                        let ly = (h3 - 0.5) * (b.radius * 0.022).clamp(24.0, 95.0);
                        let wpos = b.pos
                            .add(axes.right.scale(lx))
                            .add(axes.up.scale(ly))
                            .add(axes.forward.scale(lz));
                        let dist = wpos.dist(eye);
                        let fade = 1.0 - ((dist - 1250.0) / 550.0).clamp(0.0, 1.0);
                        if fade <= 0.01 {
                            continue;
                        }
                        let boulder_r = (9.0 + 26.0 * h4 * h4) * fade;
                        let yaw = h6 * std::f64::consts::TAU + time * (0.08 + 0.22 * h5);
                        let pitch = (h3 - 0.5) * 1.4 + time * (0.05 + 0.12 * h4);
                        let (sy, cy) = yaw.sin_cos();
                        let (sp, cp) = pitch.sin_cos();
                        let b_fwd = Vec3::new(sy * cp, sp, cy * cp).norm();
                        let ref_up = if b_fwd.y.abs() > 0.9 { x } else { y };
                        let b_right = ref_up.cross(b_fwd).norm();
                        let b_up = b_fwd.cross(b_right).norm();
                        let mesh = ["asteroid0", "asteroid1", "asteroid2", "rock0", "rock1", "rock2"][idx % 6];
                        idx += 1;
                        add(0, mesh, wpos, boulder_r, 0., 25., light, tint, [b_right, b_up, b_fwd]);
                    }
                }
            }
        }
        // Draw after opaque bodies so foreground planets eclipse the corona & atmosphere shells.
        for (b, light, atmo_col, atmo_density) in atmo_planets {
            add(
                4,
                "sphere",
                b.pos,
                b.radius * 1.052,
                0.,
                24.,
                light,
                atmo_col,
                [Vec3::new(atmo_density, 0., 0.), y, z],
            );
        }
        for (b, color) in stars {
            let flare = if let Some((CelestialKind::SolarFlareDisplay,phase,elapsed)) = celestial {
                (0.20+0.80*(std::f64::consts::PI*phase).sin().max(0.)) * (0.82+0.18*(elapsed*0.041).sin())
            } else { 0. };
            let ratio = 1.65 + 0.65*flare;
            add(
                4,
                "sphere",
                b.pos,
                b.radius * ratio,
                time * 0.02,
                21.,
                zero,
                color,
                [Vec3::new(flare,ratio,0.),y,z],
            );
            // Actual curved magnetic prominence in 3D. Footpoints remain
            // fixed to the stellar surface; foreground planets and the
            // star itself depth-occlude it naturally from any viewpoint.
            if flare>0.012 && b.pos.dist(eye)<b.radius*25. {
                let elapsed=celestial.map_or(0.,|e|e.2);
                // Separated anchored prominence groups leave a readable
                // limb silhouette from different orbital viewpoints. Keep
                // the previous segment budget: 3 × 18, not more objects.
                let roots=[Vec3::new(0.78,0.31,0.44),Vec3::new(-0.82,0.22,-0.50),Vec3::new(0.12,-0.90,0.40)];
                for (strand,root) in roots.iter().enumerate() {
                    let normal=root.norm();
                    let tangent=y.cross(normal).norm();
                    let binormal=normal.cross(tangent).norm();
                    let f=strand as f64;
                    let spread=0.22+f*0.10;
                    let height=(0.28+0.060*f)*flare;
                    let point=|u:f64| {
                        let angle=(u-0.5)*2.*spread;
                        let tilt=(f-1.)*0.044+0.024*(u*std::f64::consts::PI*2.+f).sin();
                        let arc=normal.scale(angle.cos()).add(tangent.scale(angle.sin())).add(binormal.scale(tilt)).norm();
                        let envelope=(u*std::f64::consts::PI).sin().max(0.);
                        let r=1.003+height*envelope.powf(1.08)*(1.+0.047*(u*18.+f).sin());
                        b.pos.add(arc.scale(b.radius*r))
                    };
                    const SEGMENTS:usize=18;
                    for j in 0..SEGMENTS {
                        let u=j as f64/SEGMENTS as f64;
                        let v=(j+1) as f64/SEGMENTS as f64;
                        let a=point(u);
                        let delta=point(v).sub(a);
                        let width=b.radius*(0.018+0.003*f)*flare.sqrt();
                        let intensity=flare*(1.16-0.21*f);
                        add(8,"quad",a,width,elapsed*0.15+f*2.7,5.,normal,
                            color,[delta,Vec3::new(intensity,u,1./SEGMENTS as f64),zero]);
                    }
                }
            }
        }

        // True 3D depth-tested volumetric VFX: engine plumes, damaged ship smoke, and sparks.
        let mut smoke_puffs = blast.smoke;
        let mut add_vfx = blast.light;
        let basis_from_dir = |dir: Vec3| -> (Vec3, Vec3, Vec3) {
            let f = if dir.len() < 0.001 {
                z.scale(-1.)
            } else {
                dir.norm()
            };
            let r = if f.y.abs() > 0.95 { x } else { y }.cross(f).norm();
            (r, f.cross(r), f)
        };
        let emit_engines = |out: &mut Vec<(Vec3, f64, f64, f64, Vec3, Vec3, Vec3)>,
                            mesh_id: &str,
                            pos: Vec3,
                            right: Vec3,
                            up: Vec3,
                            fwd: Vec3,
                            back_dir: Vec3,
                            scale: f64,
                            thrust: f64,
                            is_boost: bool,
                            seed: f64| {
            if thrust <= 0.03 {
                return;
            }
            let (nozzles, base_col) = ship_engines(mesh_id);
            let col = if is_boost {
                Vec3::new(0.58, 0.96, 1.0)
            } else {
                base_col
            };
            let length = scale * (1.25 + thrust * if is_boost { 5.0 } else { 3.0 });
            let nozzle_r = scale * if is_boost { 0.19 } else { 0.145 };
            let alpha = (0.38 + thrust * 0.62).min(1.0);
            let boost_f = if is_boost { 1.0 } else { 0.0 };
            for (idx, &(nx, ny, nz)) in nozzles.iter().enumerate() {
                let origin = pos
                    .add(right.scale(nx * scale))
                    .add(up.scale(ny * scale))
                    .add(fwd.scale(nz * scale));
                let phase = seed + idx as f64 * 2.13;
                // Volumetric plasma beam (kind = 0)
                out.push((
                    origin,
                    nozzle_r * 2.4,
                    phase,
                    0.,
                    col,
                    back_dir.scale(length),
                    Vec3::new(alpha, boost_f, thrust),
                ));
                // Soft radial nozzle glow (kind = 1)
                out.push((
                    origin.add(back_dir.scale(nozzle_r * 0.45)),
                    nozzle_r * 2.5,
                    phase,
                    1.,
                    col,
                    zero,
                    Vec3::new(alpha, boost_f, thrust),
                ));
            }
        };
        let emit_damage = |smoke_out: &mut Vec<(f64, Vec3, f64, f64, Vec3)>,
                           add_out: &mut Vec<(Vec3, f64, f64, f64, Vec3, Vec3, Vec3)>,
                           pos: Vec3,
                           right: Vec3,
                           up: Vec3,
                           fwd: Vec3,
                           drift: Vec3,
                           scale: f64,
                           sev: f64,
                           hit_flash: f64,
                           seed: f64| {
            let breach_offsets = [
                (0.26, 0.14, -0.18),
                (-0.30, -0.06, 0.10),
                (0.08, 0.20, -0.42),
            ];
            if sev > 0.02 {
                let smoke_count = (6. + sev * 10.).round() as usize;
                let step = 1.0 / smoke_count as f64;
                for i in 0..smoke_count {
                    let fi = i as f64;
                    let age = (time * 0.62 + seed * 0.37 + fi * step).fract();
                    let (ox, oy, oz) = breach_offsets[i % breach_offsets.len()];
                    let swirl_a = fi * 2.1 + age * 3.8 + seed;
                    let spread = scale * (0.10 + age * 0.52);
                    let world = pos
                        .add(right.scale(ox * scale + swirl_a.cos() * spread))
                        .add(up.scale(oy * scale + swirl_a.sin() * spread * 0.85))
                        .add(fwd.scale(oz * scale))
                        .add(drift.scale(age * scale * 4.6));
                    let radius = scale * (0.28 + age * 0.92) * (0.78 + sev * 0.48);
                    let fade = (age / 0.14).min(1.) * (1. - age).powf(1.35) * (0.46 + sev * 0.48);
                    let ember = if age < 0.30 && sev > 0.36 {
                        (1. - age / 0.30) * sev
                    } else {
                        0.
                    };
                    let d = world.sub(eye);
                    let dist_sq = d.x * d.x + d.y * d.y + d.z * d.z;
                    smoke_out.push((
                        dist_sq,
                        world,
                        radius,
                        seed + fi * 1.618,
                        Vec3::new(fade, age, ember),
                    ));
                }
            }
            let spark_intensity = sev.max(hit_flash);
            if spark_intensity > 0.04 {
                let spark_count = (5. + sev * 10. + hit_flash * 10.).round() as usize;
                for i in 0..spark_count {
                    let fi = i as f64;
                    let age = (time * 2.45 + seed * 1.7 + fi * 0.137).fract();
                    let prev = (age - 0.075).max(0.);
                    let (ox, oy, oz) = breach_offsets[(i + 1) % breach_offsets.len()];
                    let a1 = fi * 3.71 + seed * 5.1;
                    let a2 = fi * 2.13 + seed * 2.9;
                    let burst = right
                        .scale(a1.cos())
                        .add(up.scale(a1.sin() * a2.cos()))
                        .add(drift.scale(0.65 + a2.sin().abs() * 1.35))
                        .norm();
                    let base = pos
                        .add(right.scale(ox * scale))
                        .add(up.scale(oy * scale))
                        .add(fwd.scale(oz * scale));
                    let travel = scale * (1.8 + spark_intensity * 1.9);
                    let p_head = base
                        .add(burst.scale(age * travel))
                        .add(drift.scale(age * age * scale * 2.4));
                    let p_tail = base
                        .add(burst.scale(prev * travel))
                        .add(drift.scale(prev * prev * scale * 2.4));
                    let seg = p_head.sub(p_tail);
                    if seg.len() <= 0.05 {
                        continue;
                    }
                    let fade = (1. - age).powf(1.2) * (0.60 + spark_intensity * 0.40);
                    let spark_col = if i % 3 == 0 {
                        Vec3::new(1.0, 0.88, 0.50)
                    } else {
                        Vec3::new(1.0, 0.52, 0.18)
                    };
                    add_out.push((
                        p_tail,
                        scale * 0.085,
                        seed + fi,
                        2.,
                        spark_col,
                        seg,
                        Vec3::new(fade, age, 0.),
                    ));
                }
            }
        };

        // 1) Player ship (3rd-person orbit camera)
        if let Some(orbit) = &self.orbit {
            let id = pilot.ship.spec().id;
            let scale = player_ship_scale(id);
            let b = pilot.basis;
            let (s, c) = orbit.bank.sin_cos();
            let right = b.right.scale(c).add(b.up.scale(s));
            let up = b.up.scale(c).sub(b.right.scale(s));
            let pos = pilot.pos.add(up.scale((time * 2.2).sin() * 0.28));
            let boost = (sim.input.boost && sim.input.thrust_fwd > 0.)
                || pilot.autopilot.as_ref().is_some_and(|ap| ap.turbo);
            let vel_len = pilot.vel.len();
            let speed_f = (vel_len / 260.).clamp(0., 1.);
            let thrust = if boost {
                1.0
            } else if sim.input.thrust_fwd > 0. || pilot.autopilot.is_some() {
                speed_f.max(0.45)
            } else {
                (speed_f * 0.78).max(0.14)
            };
            let back_dir = if vel_len > 15. {
                b.forward
                    .scale(-0.55)
                    .add(pilot.vel.norm().scale(-0.45))
                    .norm()
            } else {
                b.forward.scale(-1.)
            };
            emit_engines(
                &mut add_vfx,
                id,
                pos,
                right,
                up,
                b.forward,
                back_dir,
                scale,
                thrust,
                boost,
                0.3,
            );
            let hull_ratio = (pilot.hull / pilot.ship.max_hull().max(1.)).clamp(0., 1.);
            let sev = ((0.72 - hull_ratio) / 0.72).clamp(0., 1.);
            let flash = pilot.damage_flash.clamp(0., 1.);
            if sev > 0.02 || flash > 0.05 {
                emit_damage(
                    &mut smoke_puffs,
                    &mut add_vfx,
                    pos,
                    right,
                    up,
                    b.forward,
                    back_dir,
                    scale,
                    sev,
                    flash,
                    0.7,
                );
            }
        }

        // 2) NPC convoys
        for (i, n) in sim
            .economy
            .npcs
            .iter()
            .filter(|n| n.system_id == sys.id)
            .enumerate()
        {
            if n.pos.dist(eye) > 14000. {
                continue;
            }
            let (mesh_id, scale) = match n.ship_id.as_str() {
                "madenci" => ("madenci", 18.),
                "kesif" => ("kesif", 19.5),
                "mekik" => ("mekik", 16.5),
                _ => ("yuk_gemisi", 20.),
            };
            let (right, up, fwd) = basis_from_dir(n.travel_dir());
            emit_engines(
                &mut add_vfx,
                mesh_id,
                n.pos,
                right,
                up,
                fwd,
                fwd.scale(-1.),
                scale,
                0.78,
                false,
                10. + i as f64 * 1.9,
            );
        }

        // 3) Kragor raiders (crimson engine trails + damage smoke & sparks)
        for (i, r) in sim
            .raiders
            .iter()
            .filter(|r| r.system_id == sys.id && r.respawn_timer <= 0.)
            .enumerate()
        {
            let dist = r.pos.dist(eye);
            if dist > 12000. {
                continue;
            }
            let scale = 26. / r.loadout.class.speed();
            let (right, up, fwd) = basis_from_dir(r.dir);
            let back = fwd.scale(-1.);
            emit_engines(
                &mut add_vfx,
                "kragor",
                r.pos,
                right,
                up,
                fwd,
                back,
                scale,
                if r.aggro { 0.95 } else { 0.68 },
                false,
                30. + i as f64 * 2.3,
            );
            if dist <= 8000. {
                let hp_ratio = (r.hp / r.max_hp.max(1.)).clamp(0., 1.);
                let sev = ((0.72 - hp_ratio) / 0.72).clamp(0., 1.);
                let flash = (r.hit_flash / 0.25).clamp(0., 1.);
                if sev > 0.02 || flash > 0.05 {
                    emit_damage(
                        &mut smoke_puffs,
                        &mut add_vfx,
                        r.pos,
                        right,
                        up,
                        fwd,
                        back,
                        scale,
                        sev,
                        flash,
                        40. + i as f64 * 3.1,
                    );
                }
            }
        }

        // 4) Remote players
        for (i, p) in sim
            .remote_players
            .iter()
            .filter(|p| p.system_id == sys.id && p.docked_station_id.is_none())
            .enumerate()
        {
            if p.pos.dist(eye) > 14000. {
                continue;
            }
            let (id, scale) = remote_ship_mesh(&p.ship_name);
            let (right, up, fwd) = basis_from_dir(p.dir);
            emit_engines(
                &mut add_vfx,
                id,
                p.pos,
                right,
                up,
                fwd,
                fwd.scale(-1.),
                scale,
                0.82,
                false,
                60. + i as f64 * 2.7,
            );
        }

        // 5) 3D HDR Blinking Station & Kragor Base Navigation Strobe Beacons
        for (si, st) in sys.stations.iter().enumerate() {
            if st.pos.dist(eye) > 9500. {
                continue;
            }
            use StationKind::*;
            let rate = if st.under_construction {
                0.035
            } else {
                match st.kind {
                    TradeHub | Research | Outpost | Refinery => 0.1,
                    MiningPost => 0.04,
                    Shipyard => 0.,
                }
            };
            let spin = time * rate;
            let (s_spin, c_spin) = spin.sin_cos();
            let r_mesh = st.radius * 1.18;
            let beacon_r = (r_mesh * 0.095).clamp(16., 55.);
            let tilt = -0.49_f64;
            let (st_t, ct_t) = tilt.sin_cos();
            let to_world = |lx: f64, ly: f64, lz: f64| -> Vec3 {
                let px = lx * c_spin + lz * s_spin;
                let pz = -lx * s_spin + lz * c_spin;
                let wy = ly * ct_t - pz * st_t;
                let wz = ly * st_t + pz * ct_t;
                st.pos.add(Vec3::new(px, wy, wz).scale(r_mesh))
            };
            // Spire aviation collision strobes (double-flash red/amber pulse)
            for (k, sy_off) in [-0.88_f64, 0.88].iter().enumerate() {
                let phase = si as f64 * 0.37 + k as f64 * 0.5;
                let p1 = (time * 2.1 + phase).fract();
                let flash = (1.0 - (p1 / 0.11).min(1.0)).powi(2)
                    + 0.65 * (1.0 - (((p1 - 0.16).max(0.0)) / 0.10).min(1.0)).powi(2)
                        * if p1 >= 0.16 { 1.0 } else { 0.0 };
                let intensity = 0.18 + 1.35 * flash.min(1.0);
                let col = if k == 0 {
                    Vec3::new(1.0, 0.22, 0.08)
                } else {
                    Vec3::new(1.0, 0.58, 0.14)
                };
                add_vfx.push((
                    to_world(0., *sy_off, 0.),
                    beacon_r,
                    0.,
                    8.,
                    col,
                    zero,
                    Vec3::new(intensity, 0., 0.),
                ));
            }
            // Sequenced outer ring cardinal docking / worksite beacons
            let ring_col = if st.under_construction {
                Vec3::new(1.0, 0.54, 0.10)
            } else {
                Vec3::new(0.24, 0.95, 0.86)
            };
            for k in 0..4 {
                let ang = k as f64 * std::f64::consts::FRAC_PI_2;
                let (sa, ca) = ang.sin_cos();
                let p = (time * 1.4 - k as f64 * 0.25 + si as f64 * 0.19).fract();
                let seq = (-((p - 0.18) * 10.0).powi(2)).exp();
                let intensity = 0.20 + 1.25 * seq;
                add_vfx.push((
                    to_world(ca * 0.94, 0., sa * 0.94),
                    beacon_r * 0.90,
                    0.,
                    8.,
                    ring_col,
                    zero,
                    Vec3::new(intensity, 0., 0.),
                ));
            }
        }
        for (bi, base) in sim
            .kragor_bases
            .iter()
            .filter(|base| base.system_id == pilot.system_id)
            .enumerate()
        {
            if base.pos.dist(eye) > 9500. {
                continue;
            }
            let spin = time * 0.028;
            let (s_spin, c_spin) = spin.sin_cos();
            let r_mesh = Simulation::KRAGOR_BASE_RADIUS;
            let beacon_r = (r_mesh * 0.10).clamp(16., 52.);
            let tilt = -0.49_f64;
            let (st_t, ct_t) = tilt.sin_cos();
            let to_world = |lx: f64, ly: f64, lz: f64| -> Vec3 {
                let px = lx * c_spin + lz * s_spin;
                let pz = -lx * s_spin + lz * c_spin;
                let wy = ly * ct_t - pz * st_t;
                let wz = ly * st_t + pz * ct_t;
                base.pos.add(Vec3::new(px, wy, wz).scale(r_mesh))
            };
            let scarlet = Vec3::new(1.0, 0.12, 0.10);
            for (k, &(lx, ly, lz)) in [
                (0., 0.86, 0.),
                (0., -0.86, 0.),
                (0.92, 0., 0.),
                (-0.46, 0., 0.80),
                (-0.46, 0., -0.80),
            ]
            .iter()
            .enumerate()
            {
                let pulse = (0.5 + 0.5 * (time * 4.2 + bi as f64 * 1.1 + k as f64 * 0.85).sin()).powi(4);
                let intensity = 0.22 + 1.45 * pulse;
                add_vfx.push((
                    to_world(lx, ly, lz),
                    beacon_r,
                    0.,
                    8.,
                    scarlet,
                    zero,
                    Vec3::new(intensity, 0., 0.),
                ));
            }
        }

        // Sort alpha-blended volumetric smoke back-to-front so overlapping puffs composite cleanly.
        smoke_puffs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let smoke_tint = Vec3::new(0.32, 0.35, 0.41);
        for (_, pos, radius, spin, params) in smoke_puffs {
            add(
                9,
                "quad",
                pos,
                radius,
                spin,
                3.,
                sys.sun_dir,
                smoke_tint,
                [zero, params, zero],
            );
        }
        // Thin sunlit coma occupies actual space around the comet nucleus.
        // At long range the sky shader draws the tails; at close range
        // this depth-tested layer reveals the irregular, illuminated dust.
        if let Some((nucleus,away))=timed_comet {
            let distance=nucleus.dist(eye);
            let opacity=(1.-((distance-5000.)/36000.).clamp(0.,1.)).powf(1.3);
            if opacity>0.005 {
                add(8,"quad",nucleus.add(away.scale(115.)),1050.,celestial.map_or(0.,|v|v.2)*0.0003,4.,
                    away.scale(-1.),Vec3::new(0.76,0.73,0.64),[away,Vec3::new(opacity,0.,0.),zero]);
            }
        }
        // Submit additive engine plumes, nozzle glows, and spark streaks.
        for (pos, radius, spin, kind, tint, axis, params) in add_vfx {
            add(
                8,
                "quad",
                pos,
                radius,
                spin,
                kind,
                sys.sun_dir,
                tint,
                [axis, params, zero],
            );
        }

        // 3D Curved Engine & Wingtip Ribbon Trails (ordinary space only).
        if berth.is_some() || deck_walk.is_some()
            || pilot.flight_status() == yorunge_core::flight::FlightStatus::WarpTransit
        {
            return;
        }
        if sys.id != self.trail_system || time < self.trail_time - 1e-5 {
            self.trails.clear();
            self.trail_system = sys.id.clone();
            self.trail_time = f64::NEG_INFINITY;
        }
        let time_advanced = time > self.trail_time + 1e-5;
        if time_advanced {
            self.trail_time = time;
            let mut push_sample = |key: (TrailOwner, TrailSlot),
                                   pos: Vec3,
                                   width: f64,
                                   color: Vec3,
                                   alpha: f64,
                                   max_age: f64,
                                   scale: f64| {
                if alpha <= 0.02 {
                    return;
                }
                let trail = self.trails.entry(key).or_insert_with(|| Trail {
                    samples: VecDeque::with_capacity(48),
                    max_age,
                    jump_limit: scale * 30.0,
                    min_step: scale * 0.12,
                });
                trail.max_age = max_age;
                if let Some(front) = trail.samples.front() {
                    if pos.dist(front.pos) > trail.jump_limit {
                        trail.samples.clear();
                    }
                }
                let should_push = match trail.samples.front() {
                    None => true,
                    Some(front) => {
                        pos.dist(front.pos) >= trail.min_step || (time - front.time) >= 0.025
                    }
                };
                if should_push {
                    trail.samples.push_front(TrailSample {
                        pos,
                        time,
                        width,
                        color,
                        alpha,
                    });
                    if trail.samples.len() > 48 {
                        trail.samples.pop_back();
                    }
                }
            };

            let emit_ship_ribbons = |push: &mut dyn FnMut((TrailOwner, TrailSlot), Vec3, f64, Vec3, f64, f64, f64),
                                     owner: TrailOwner,
                                     mesh_id: &str,
                                     pos: Vec3,
                                     right: Vec3,
                                     up: Vec3,
                                     fwd: Vec3,
                                     scale: f64,
                                     thrust: f64,
                                     is_boost: bool,
                                     wing_alpha: f64| {
                let (nozzles, base_col) = ship_engines(mesh_id);
                let eng_col = if is_boost {
                    Vec3::new(0.58, 0.96, 1.0)
                } else {
                    base_col
                };
                let eng_w = scale * if is_boost { 0.16 } else { 0.11 };
                let eng_alpha = (0.48 + thrust * 0.52).min(1.0);
                let eng_age = if is_boost { 1.15 } else { 0.85 };
                for (idx, &(nx, ny, nz)) in nozzles.iter().enumerate() {
                    let wp = pos
                        .add(right.scale(nx * scale))
                        .add(up.scale(ny * scale))
                        .add(fwd.scale(nz * scale));
                    push(
                        (owner.clone(), TrailSlot::Engine(idx)),
                        wp,
                        eng_w,
                        eng_col,
                        eng_alpha,
                        eng_age,
                        scale,
                    );
                }
                let wing_col = if mesh_id == "kragor" {
                    Vec3::new(1.0, 0.36, 0.28)
                } else {
                    Vec3::new(0.68, 0.88, 1.0)
                };
                let wing_w = scale * 0.048;
                for (idx, &(wx, wy, wz)) in ship_wingtips(mesh_id).iter().enumerate() {
                    let wp = pos
                        .add(right.scale(wx * scale))
                        .add(up.scale(wy * scale))
                        .add(fwd.scale(wz * scale));
                    push(
                        (owner.clone(), TrailSlot::Wing(idx)),
                        wp,
                        wing_w,
                        wing_col,
                        wing_alpha,
                        0.75,
                        scale,
                    );
                }
            };

            // 1) Player ship when self.orbit.is_some(), outside final docking
            if let Some(orbit) = self.orbit.as_ref().filter(|_| pilot.flight_status()!=yorunge_core::flight::FlightStatus::Docking) {
                let id = pilot.ship.spec().id;
                let scale = player_ship_scale(id);
                let b = pilot.basis;
                let (s, c) = orbit.bank.sin_cos();
                let right = b.right.scale(c).add(b.up.scale(s));
                let up = b.up.scale(c).sub(b.right.scale(s));
                let pos = pilot.pos.add(up.scale((time * 2.2).sin() * 0.28));
                let boost = (sim.input.boost && sim.input.thrust_fwd > 0.)
                    || pilot.autopilot.as_ref().is_some_and(|ap| ap.turbo);
                let speed_f = (pilot.vel.len() / 260.).clamp(0., 1.);
                let thrust = if boost {
                    1.0
                } else if sim.input.thrust_fwd > 0. || pilot.autopilot.is_some() {
                    speed_f.max(0.45)
                } else {
                    (speed_f * 0.78).max(0.14)
                };
                let wing_alpha = (speed_f * 0.55 + if boost { 0.35 } else { 0.0 }).clamp(0.0, 0.85);
                emit_ship_ribbons(
                    &mut push_sample,
                    TrailOwner::Player,
                    id,
                    pos,
                    right,
                    up,
                    b.forward,
                    scale,
                    thrust,
                    boost,
                    wing_alpha,
                );
            }

            // 2) NPC convoys
            for n in sim.economy.npcs.iter().filter(|n| n.system_id == sys.id) {
                if n.pos.dist(eye) > 14000. {
                    continue;
                }
                let (mesh_id, scale) = match n.ship_id.as_str() {
                    "madenci" => ("madenci", 18.),
                    "kesif" => ("kesif", 19.5),
                    "mekik" => ("mekik", 16.5),
                    _ => ("yuk_gemisi", 20.),
                };
                let (right, up, fwd) = basis_from_dir(n.travel_dir());
                emit_ship_ribbons(
                    &mut push_sample,
                    TrailOwner::Npc(n.id.clone()),
                    mesh_id,
                    n.pos,
                    right,
                    up,
                    fwd,
                    scale,
                    0.78,
                    false,
                    0.40,
                );
            }

            // 3) Kragor raiders
            for r in sim
                .raiders
                .iter()
                .filter(|r| r.system_id == sys.id && r.respawn_timer <= 0.)
            {
                if r.pos.dist(eye) > 12000. {
                    continue;
                }
                let scale = 26. / r.loadout.class.speed();
                let (right, up, fwd) = basis_from_dir(r.dir);
                emit_ship_ribbons(
                    &mut push_sample,
                    TrailOwner::Raider(r.id.clone()),
                    "kragor",
                    r.pos,
                    right,
                    up,
                    fwd,
                    scale,
                    if r.aggro { 0.95 } else { 0.68 },
                    false,
                    if r.aggro { 0.65 } else { 0.35 },
                );
            }

            // 4) Remote players
            for p in sim
                .remote_players
                .iter()
                .filter(|p| p.system_id == sys.id && p.docked_station_id.is_none())
            {
                if p.pos.dist(eye) > 14000. {
                    continue;
                }
                let (id, scale) = remote_ship_mesh(&p.ship_name);
                let (right, up, fwd) = basis_from_dir(p.dir);
                emit_ship_ribbons(
                    &mut push_sample,
                    TrailOwner::Remote(p.pilot_name.clone()),
                    id,
                    p.pos,
                    right,
                    up,
                    fwd,
                    scale,
                    0.82,
                    false,
                    0.42,
                );
            }

            // Prune expired samples & dead trails
            self.trails.retain(|_, trail| {
                let cutoff = time - trail.max_age;
                while let Some(back) = trail.samples.back() {
                    if back.time < cutoff {
                        trail.samples.pop_back();
                    } else {
                        break;
                    }
                }
                !trail.samples.is_empty()
            });
        }

        // Write RibbonCam uniform & build ribbon geometry
        let cam_rows = [
            [1.66 / aspect, 0., 0., 0.],
            [0., 1.66, 0., 0.],
            [0., 0., k, 1.],
            [0., 0., -near * k, 0.],
            [cam.right.x, cam.right.y, cam.right.z, time],
            [cam.up.x, cam.up.y, cam.up.z, 0.],
            [cam.forward.x, cam.forward.y, cam.forward.z, 0.],
        ];
        for (idx, row) in cam_rows.iter().enumerate() {
            for (c, &val) in row.iter().enumerate() {
                let off = (idx * 4 + c) * 4;
                self.ribbon_cam_bytes[off..off + 4].copy_from_slice(&(val as f32).to_le_bytes());
            }
        }
        let push_vert = |verts: &mut Vec<u8>, rel: Vec3, u: f32, v: f32, col: Vec3, alpha: f32| {
            for f in [
                rel.x as f32,
                rel.y as f32,
                rel.z as f32,
                u,
                v,
                col.x as f32,
                col.y as f32,
                col.z as f32,
                alpha,
            ] {
                verts.extend_from_slice(&f.to_le_bytes());
            }
        };
        for trail in self.trails.values() {
            let n = trail.samples.len();
            if n < 2 {
                continue;
            }
            let base_vert = (self.ribbon_vertices.len() / RIBBON_STRIDE as usize) as u32;
            for i in 0..n {
                let s = &trail.samples[i];
                let tangent = if i == 0 {
                    s.pos.sub(trail.samples[1].pos)
                } else if i + 1 == n {
                    trail.samples[n - 2].pos.sub(s.pos)
                } else {
                    trail.samples[i - 1].pos.sub(trail.samples[i + 1].pos)
                };
                let to_eye = eye.sub(s.pos);
                let cross = tangent.cross(to_eye);
                let side = if cross.len_sq() > 1e-10 {
                    cross.norm()
                } else {
                    cam.right
                };
                let u_idx = i as f32 / (n - 1) as f32;
                let u_age = ((time - s.time) / trail.max_age).clamp(0.0, 1.0) as f32;
                let u = u_idx.max(u_age);
                let half_w = s.width * (1.0 - 0.55 * u as f64);
                let rel = s.pos.sub(eye);
                let a = s.alpha as f32;
                push_vert(&mut self.ribbon_vertices, rel.sub(side.scale(half_w)), u, -1.0, s.color, a);
                push_vert(&mut self.ribbon_vertices, rel.add(side.scale(half_w)), u, 1.0, s.color, a);
            }
            for i in 0..(n - 1) as u32 {
                let b = base_vert + i * 2;
                self.ribbon_indices.extend_from_slice(&[b, b + 1, b + 2, b + 2, b + 1, b + 3]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a graphics adapter"]
    fn ribbons_do_not_survive_scene_transitions() {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (d, q) = pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let config = SurfaceConfiguration {
            width: 640,
            height: 360,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::RENDER_ATTACHMENT,
            present_mode: PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        let post = crate::post::PostProcess::new(&d, &adapter, config.width, config.height, config.format);
        let mut world = World::new(&d, &q, &config, post.hdr_format());
        let mut sim = Simulation::new();
        sim.economy.npcs.clear();
        sim.raiders.clear();
        sim.remote_players.clear();
        let aspect = 16. / 9.;
        let seed_flight = |world: &mut World, sim: &mut Simulation| {
            sim.pilot.system_id = "merkez".into();
            sim.pilot.docked_station_id = None;
            sim.pilot.autopilot = None;
            world.orbit = Some(Default::default());
            world.deck_walk = None;
            world.bay_progress = 1.;
            sim.time_sec += 1.;
            world.prepare(sim, aspect);
            assert!(world.ribbon_indices.is_empty(), "first flight frame must not reuse old history");
            sim.time_sec += 0.1;
            sim.pilot.pos = sim.pilot.pos.add(sim.pilot.basis.forward.scale(15.));
            world.prepare(sim, aspect);
            assert!(world.trails.iter().any(|((owner, _), trail)| matches!(owner, TrailOwner::Player) && trail.samples.len() >= 2));
            assert!(!world.ribbon_indices.is_empty(), "flight must still render ribbons");
        };
        let check_empty = |world: &World, scene: &str| {
            assert!(world.ribbon_indices.is_empty(), "{scene}: stale ribbon indices");
            assert!(world.ribbon_vertices.is_empty(), "{scene}: stale ribbon vertices");
            assert!(world.trails.is_empty(), "{scene}: stale trail history");
        };

        seed_flight(&mut world, &mut sim);
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        world.orbit = None;
        world.bay_progress = 0.15;
        world.prepare(&sim, aspect);
        check_empty(&world, "landing cinematic");
        world.bay_progress = 1.;
        world.prepare(&sim, aspect);
        check_empty(&world, "parked hangar");
        world.deck_walk = Some(crate::crew_deck::DeckWalk::new(&sim.pilot));
        world.prepare(&sim, aspect);
        check_empty(&world, "docked deck");

        seed_flight(&mut world, &mut sim);
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        sim.universe.systems[0].stations.iter_mut().find(|s| s.id == "merkez_limani").unwrap().under_construction = true;
        world.orbit = None;
        world.bay_progress = 0.5;
        world.prepare(&sim, aspect);
        check_empty(&world, "construction hangar");

        seed_flight(&mut world, &mut sim);
        world.orbit = None;
        world.deck_walk = Some(crate::crew_deck::DeckWalk::new(&sim.pilot));
        world.prepare(&sim, aspect);
        check_empty(&world, "mid-flight deck");

        seed_flight(&mut world, &mut sim);
        sim.start_autopilot("kusak", None, None).unwrap();
        sim.pilot.autopilot.as_mut().unwrap().stage = yorunge_core::flight::AutopilotStage::WarpTransit;
        sim.pilot.warp_intensity = 1.;
        world.orbit = None;
        world.deck_walk = Some(crate::crew_deck::DeckWalk::new(&sim.pilot));
        world.prepare(&sim, aspect);
        check_empty(&world, "warp transit deck");

        seed_flight(&mut world, &mut sim);
        // The non-deck warp renderer deliberately bypasses prepare().
        world.clear_trails();
        check_empty(&world, "warp renderer");

        seed_flight(&mut world, &mut sim);
        sim.pilot.system_id = "missing_system".into();
        world.prepare(&sim, aspect);
        check_empty(&world, "missing system");

        seed_flight(&mut world, &mut sim);
    }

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
        let post = crate::post::PostProcess::new(
            &d,
            &adapter,
            config.width,
            config.height,
            config.format.add_srgb_suffix(),
        );
        let mut world = World::new(&d, &q, &config, post.hdr_format());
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
            world.hide_rings = name.ends_with("_no_ring");
            world.bay_camera = matches!(name, "inspect_bay" | "construction_inspect").then_some((0.34, 0.15));
            let gallery_preview = name.starts_with("gallery_preview_");
            world.bay_look = match name {
                "gallery_preview_left" => (-0.72, 0.12),
                "gallery_preview_right" => (0.70, 0.14),
                _ => (0., 0.),
            };
            world.orbit = name.starts_with("external").then(Default::default);
            world.deck_walk = name.starts_with("crew_deck_").then(|| {
                let mut w = crate::crew_deck::DeckWalk::new(&sim.pilot);
                if name.starts_with("crew_deck_docked_") {
                    w.pos = Vec3::new(0., 16.5, w.layout.half_length*(1.-1./w.layout.bays as f64));
                    w.touch_start(0.,0.);
                    w.look(-std::f64::consts::FRAC_PI_2/0.006, 0.);
                    w.button(false);
                } else if name.ends_with("_side_monitor") {
                    w.pos=Vec3::new(w.layout.half_width-9.,16.5,w.layout.half_length*(1.-1./w.layout.bays as f64));
                    w.touch_start(0.,0.);
                    w.look(-std::f64::consts::FRAC_PI_2/0.006,0.93/0.006);
                    w.button(false);
                } else if name.ends_with("_walked") || name.contains("_front") {
                    for _ in 0..if name.contains("_front") { 12 } else { 27 } { w.step(1.,0.,0.05); }
                    if name.ends_with("_front_angle") { for _ in 0..7 { w.step(0.,1.,0.05); } }
                    w.touch_start(0.,0.);
                    w.look(if name.ends_with("_front_angle") { 585. } else if name.ends_with("_front") { 524. } else { 95. },-8.);
                    w.button(false);
                }
                w
            });
            if name.starts_with("crew_deck_docked_") {
                world.bay_progress = 1.;
            }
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
                    view: post.hdr_view(),
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let landing_frame = name.strip_prefix("landing_frame_")
                .and_then(|n| n.parse::<u32>().ok());
            let space_station = name.strip_prefix("space_station_");
            let port_crossing = name.strip_prefix("port_crossing_");
            let port_approach = name.strip_prefix("port_approach_");
            let station_preview = space_station.or(port_crossing).or(port_approach);
            if landing_frame.is_some() || station_preview.is_some() || gallery_preview || name.starts_with("touchdown_") || name.starts_with("ship_loss_") || matches!(
                name,
                "opening"
                    | "entry"
                    | "landing"
                    | "hangar"
                    | "inspect_bay"
                    | "bay_reference"
                    | "bay_approach"
                    | "construction_hangar"
                    | "construction_approach"
                    | "construction_inspect"
                    | "services"
                    | "trade"
                    | "ships"
                    | "missions"
            ) {
                let mut docked = Simulation::new();
                docked.pilot.ship.class = sim.pilot.ship.class;
                docked.pilot.docked_station_id = Some("merkez_limani".into());
                if name.starts_with("construction_") || station_preview == Some("construction_station") {
                    docked.universe.systems[0].stations[0].under_construction = true;
                }
                if let Some(station) = station_preview {
                    use yorunge_core::universe::StationKind::*;
                    docked.universe.systems[0].stations[0].kind = match station {
                        "hub" | "construction_station" => TradeHub, "research" => Research,
                        "mining" => MiningPost, "outpost" => Outpost, "refinery" => Refinery,
                        "shipyard" => Shipyard, _ => unreachable!(),
                    };
                }
                world.bay_progress = match name {
                    _ if landing_frame.is_some() => landing_frame.unwrap() as f64 / 192.,
                    _ if space_station.is_some() => 0.05,
                    _ if port_approach.is_some() => 0.255,
                    _ if port_crossing == Some("construction_station") => 0.42,
                    _ if port_crossing.is_some() => 0.335,
                    "opening" => 0.08,
                    "entry" => 0.37,
                    "landing" => 0.76,
                    _ if name.starts_with("touchdown_") => 0.91,
                    "bay_approach" | "construction_approach" => 0.85,
                    _ => 1.,
                };
                world.draw(&d, &q, &mut enc, post.hdr_view(), &docked, 1280. / 720.);
                if world.bay_progress < 1. {
                    // The arriving ship is its own draw, not one of the parked extras.
                    assert_eq!(world.commands[1], (2, docked.pilot.ship.spec().id));
                    if let Some(station) = station_preview {
                        assert!(world.commands.contains(&(1, station)));
                    }
                    if world.bay_progress > 0.8 {
                        assert!(!world.commands.iter().any(|(pipeline, _)| *pipeline == 1));
                    }
                }
            } else if name != "transit" {
                world.draw(&d, &q, &mut enc, post.hdr_view(), sim, 1280. / 720.);
            }
            post.resolve(&mut enc, &view);
            if name.starts_with("ship_loss_") || matches!(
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
                    | "mining_fx"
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
            if name == "ship_loss_black" {
                assert!(rgb.iter().all(|&v| v < 4), "rescue screen not fully black");
            } else {
                assert!(rgb.iter().filter(|&&v| v > 15).count() > 1000, "{name}");
            }
            if name == "ship_loss_return" {
                assert!(world.commands.iter().any(|(_,mesh)| *mesh=="shuttlebay"));
                assert!(!world.commands.iter().any(|(pipeline,_)|*pipeline==1));
            }
            if name == "inspect_bay" || gallery_preview {
                assert!(world.commands.contains(&(6, "shuttlebay")));
                assert!(world.commands.contains(&(6, "pedestrian_gallery")));
                assert_eq!(world.commands.iter().filter(|c| **c == (7, "crew")).count(), 8);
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
            if name == "construction_outside" {
                assert!(world.commands.contains(&(1, "construction_station")));
                assert!(!world.commands.contains(&(1, "hub")));
            }
            if matches!(name, "construction_hangar" | "construction_approach" | "construction_inspect") {
                assert!(world.commands.contains(&(6, "construction_hangar")));
                assert!(!world.commands.contains(&(6, "shuttlebay")));
                assert!(!world.commands.contains(&(6, "pedestrian_gallery")));
                assert!(!world.commands.iter().any(|(pipeline, _)| *pipeline == 7));
                assert_eq!(world.commands.iter().filter(|(p, _)| *p == 2).count(),
                           usize::from(name == "construction_approach"));
            }
            if name.starts_with("crew_deck_") {
                assert!(world.commands.contains(&(10, crate::crew_deck::Layout::for_ship(sim.pilot.ship.spec().id).mesh)));
            }
            if name.starts_with("crew_deck_docked_") {
                assert!(world.commands.contains(&(6, if name.ends_with("_construction") {"construction_hangar"} else {"shuttlebay"})));
                assert_eq!(world.commands.iter().filter(|&&(p,_)|p==10).count(), 1);
                assert_eq!(world.commands.iter().filter(|&&(p,_)|p==2).count(), if name.ends_with("_construction") {0} else {6});
            }
            if matches!(name,"celestial_asteroid_belt_far"|"celestial_asteroid_belt_near") {
                assert!(world.commands.iter().filter(|(pipeline,mesh)| *pipeline==0 && mesh.starts_with("asteroid")).count()>=8);
            }
            if name=="celestial_comet_passage_during" {
                assert!(world.commands.contains(&(0,"comet_nucleus")));
            }
            if name=="celestial_solar_flare_display_during" {
                assert!(world.commands.iter().any(|(pipeline,mesh)|*pipeline==8 && *mesh=="quad"));
            }
            let snapshot_dir = std::env::var("WARPBOUND_FRAMES").ok().or_else(|| {
                match name {
                    "external_poyraz" | "external_siper" | "external_atlas" | "external_kesif" => {
                        std::env::var("WARPBOUND_FLEET_FRAMES").ok()
                    }
                    _ if name.starts_with("touchdown_") || matches!(name, "opening" | "entry" | "landing" | "construction_approach") => {
                        std::env::var("WARPBOUND_LANDING_FRAMES").ok().or_else(|| {
                            (name == "construction_approach")
                                .then(|| std::env::var("WARPBOUND_CONSTRUCTION_FRAMES").ok()).flatten()
                        })
                    }
                    _ if landing_frame.is_some() => std::env::var("WARPBOUND_LANDING_SEQUENCE").ok(),
                    _ if space_station.is_some() => std::env::var("WARPBOUND_LANDING_FRAMES").ok(),
                    _ if port_crossing.is_some() || port_approach.is_some() || gallery_preview => std::env::var("WARPBOUND_GALLERY_FRAMES").ok(),
                    _ if name.starts_with("construction_") => {
                        std::env::var("WARPBOUND_CONSTRUCTION_FRAMES").ok()
                    }
                    _ if name.starts_with("crew_deck_docked_") => std::env::var("WARPBOUND_DOCKED_DECK_FRAMES").ok(),
                    _ if name.ends_with("_side_monitor") => std::env::var("WARPBOUND_SIDE_MONITOR_FRAMES").ok(),
                    _ if name.starts_with("crew_deck_") => std::env::var("WARPBOUND_DECK_FRAMES").ok(),
                    _ if name.starts_with("ship_loss_") => std::env::var("WARPBOUND_SHIP_LOSS_FRAMES").ok(),
                    _ if name.starts_with("explosion_") => std::env::var("WARPBOUND_EXPLOSION_FRAMES").ok(),
                    _ if name.starts_with("celestial_") => std::env::var("WARPBOUND_CELESTIAL_FRAMES").ok(),
                    _ => None,
                }
            });
            if let Some(dir) = snapshot_dir {
                let mut ppm = b"P6\n1280 720\n255\n".to_vec();
                ppm.extend_from_slice(&rgb);
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.ppm")), ppm)
                    .unwrap();
            }
            rgb
        };

        if std::env::var_os("WARPBOUND_SHIP_LOSS_FRAMES").is_some() {
            let mut s=Simulation::new();
            s.pilot.docked_station_id=Some("merkez_limani".into());
            for name in ["ship_loss_title","ship_loss_black","ship_loss_return"] { render(&s,name); }
            return;
        }
        if std::env::var_os("WARPBOUND_EXPLOSION_FRAMES").is_some() {
            // Fixture exercises the actual Metal/Vulkan depth-tested pipelines
            // with a fixed camera, normal craft scale and a time-continuous
            // sequence rather than a separate illustrative renderer.
            let mut s = Simulation::new();
            let original_body = s.universe.systems[0].bodies.iter()
                .find(|b| b.kind == BodyKind::Planet).unwrap().clone();
            s.pilot.pos = Vec3::ZERO;
            s.pilot.basis = Basis::identity();
            s.pilot.docked_station_id = None;
            s.universe.systems[0].bodies.clear();
            s.universe.systems[0].stations.clear();
            s.universe.systems[0].asteroids.clear();
            s.universe.systems[0].sky = Sky::Clear;
            s.economy.npcs.clear();
            s.raiders.clear();
            s.remote_players.clear();
            let baseline = render(&s, "explosion_before");
            s.pilot.explosion_pos = Some(Vec3::new(0., 0., 680.));
            for (time, phase) in [(0.04,"flash"), (0.24,"gas"), (0.64,"breakup"),
                (1.20,"fragments"), (2.10,"fading"), (2.70,"after")] {
                s.time_sec = time;
                s.pilot.explosion_timer = (0.85_f64 - time).max(0.);
                if s.pilot.explosion_timer == 0. { s.pilot.explosion_pos = None; }
                let frame = render(&s, &format!("explosion_{phase}"));
                if phase == "flash" || phase == "gas" || phase == "breakup" {
                    let changed = frame.iter().zip(&baseline).filter(|(a,b)| a.abs_diff(**b)>15).count();
                    assert!(changed > 200, "{phase}: blast should be visible ({changed} channels)");
                }
            }
            // A planet larger than all local ejecta must occlude the burst.
            let mut front = original_body;
            front.pos = Vec3::new(0.,0.,350.);
            front.radius = 210.;
            front.has_rings = false;
            s.universe.systems[0].bodies.push(front);
            s.time_sec = 3.0;
            let reference = render(&s,"explosion_occluded_reference");
            s.pilot.explosion_timer = 0.68;
            s.pilot.explosion_pos = Some(Vec3::new(0.,0.,850.));
            let behind = render(&s,"explosion_occluded");
            let changed = behind.iter().zip(&reference).filter(|(a,b)| a.abs_diff(**b)>3).count();
            assert!(changed <= 16,"depth leak: {changed} channels");
            return;
        }
        if std::env::var_os("WARPBOUND_DOCKED_DECK_FRAMES").is_some() {
            for class in yorunge_core::ships::ShipClass::all() {
                let mut docked = Simulation::new();
                docked.pilot.ship.class = *class;
                docked.pilot.docked_station_id = Some("merkez_limani".into());
                let name = class.spec().id;
                let normal = render(&docked, &format!("crew_deck_docked_{name}"));
                docked.universe.systems[0].stations[0].under_construction = true;
                let building = render(&docked, &format!("crew_deck_docked_{name}_construction"));
                assert_ne!(normal, building, "the window must show the surrounding station");
            }
            return;
        }
        if std::env::var_os("WARPBOUND_GALLERY_FRAMES").is_some() {
            sim.pilot.ship.class = yorunge_core::ships::ShipClass::Atlas;
            for station in ["hub", "research", "mining", "outpost", "refinery", "shipyard", "construction_station"] {
                render(&sim, &format!("port_crossing_{station}"));
            }
            render(&sim, "port_approach_outpost");
            render(&sim, "gallery_preview_forward");
            render(&sim, "gallery_preview_left");
            render(&sim, "gallery_preview_right");
            return;
        }
        if std::env::var_os("WARPBOUND_SIDE_MONITOR_FRAMES").is_some() {
            for class in yorunge_core::ships::ShipClass::all() {
                let mut flight=Simulation::new();
                flight.pilot.ship.class=*class;
                // Demonstrate real changing data and the new free-flight deck.
                flight.pilot.fuel=flight.pilot.ship.max_fuel()*0.74;
                flight.pilot.hull=flight.pilot.ship.max_hull()*0.92;
                let name=class.spec().id;
                let manual=render(&flight,&format!("crew_deck_{name}_side_monitor"));
                flight.start_autopilot("merkez",Some("yorunge_pazari"),None).unwrap();
                let automatic=render(&flight,&format!("crew_deck_{name}_ap_side_monitor"));
                assert_ne!(manual,automatic);
            }
            return;
        }
        if std::env::var_os("WARPBOUND_DECK_FRAMES").is_some() {
            for class in yorunge_core::ships::ShipClass::all() {
                let mut flight = Simulation::new();
                flight.pilot.ship.class = *class;
                flight.start_autopilot("merkez", Some("yorunge_pazari"), None).unwrap();
                for _ in 0..24 { flight.step(0.05); }
                assert!(crate::crew_deck::DeckWalk::available(&flight.pilot));
                let name = class.spec().id;
                let first = render(&flight, &format!("crew_deck_{name}"));
                let walked = render(&flight, &format!("crew_deck_{name}_walked"));
                assert_ne!(first, walked);
                let front = render(&flight, &format!("crew_deck_{name}_front"));
                assert_ne!(walked, front);
                let angle=render(&flight,&format!("crew_deck_{name}_front_angle"));
                assert_ne!(front,angle);
            }
            return;
        }
        if std::env::var_os("WARPBOUND_CELESTIAL_FRAMES").is_some() {
            let mut s=Simulation::new();
            s.pilot.pos=Vec3::ZERO;
            s.universe.systems[0].sky=Sky::Clear;
            s.universe.systems[0].stations.clear();
            s.universe.systems[0].asteroids.clear();
            s.economy.npcs.clear();
            let star=s.universe.systems[0].bodies.iter().find(|b|b.kind==BodyKind::Star).unwrap().clone();
            let seed=s.pilot.system_id.bytes().fold(2166136261u32,|h,b|(h^u32::from(b)).wrapping_mul(16777619));
            for kind in ["comet_passage","meteor_outburst","solar_flare_display"] {
                let angle=(seed%4096) as f64/4096.*std::f64::consts::TAU+((1804./3600.)-0.5)*1.4;
                let comet=star.pos.add(Vec3::new(angle.sin(),0.12,angle.cos()).norm().scale(68000.));
                let shader_seed=(seed%4096) as f64;
                let meteor=Vec3::new(shader_seed.sin(),0.37,shader_seed.cos());
                s.pilot.pos=if kind=="solar_flare_display" {
                    {
                        let n=Vec3::new(0.78,0.31,0.44).norm();
                        let t=Vec3::new(0.,1.,0.).cross(n).norm();
                        star.pos.add(n.cross(t).norm().scale(star.radius*3.7))
                    }
                } else if kind=="comet_passage" {
                    // Close, side-on observation: the actual angular size and
                    // projected dust/ion tails emerge naturally from the view.
                    let radial=comet.sub(star.pos).norm();
                    comet.add(radial.cross(Vec3::new(0.,1.,0.)).norm().scale(24500.))
                } else {Vec3::ZERO};
                s.pilot.basis=Basis::from_forward(match kind {
                    "comet_passage" => comet.sub(s.pilot.pos),
                    "meteor_outburst" => meteor,
                    _ => star.pos.sub(s.pilot.pos),
                });
                s.apply_server_sync(&yorunge_core::json::parse_json(r#"{"server_unix":2804,"active_event":null}"#).unwrap());
                let baseline=render(&s,&format!("celestial_{kind}_before"));
                s.apply_server_sync(&yorunge_core::json::parse_json(&format!(r#"{{"server_unix":2804,"active_event":{{"started_unix":1000,"expires_unix":4600,"sky_event":{{"system_id":"merkez","kind":"{kind}"}}}}}}"#)).unwrap());
                let during=render(&s,&format!("celestial_{kind}_during"));
                let changed=baseline.iter().zip(&during).filter(|(a,b)|a.abs_diff(**b)>4).count();
                assert!(changed>80,"{kind}: only {changed} changed channels");
                if kind=="comet_passage" {
                    // Show the real nucleus at a close but wholly visual
                    // observation range, rather than zooming a 2D image.
                    let (head,away)=s.comet_observation_geometry().unwrap();
                    s.pilot.pos=head.add(away.cross(Vec3::new(0.,1.,0.)).norm().scale(920.));
                    s.pilot.basis=Basis::from_forward(head.sub(s.pilot.pos));
                    render(&s,"celestial_comet_close");
                }
            }
            let mut belt_view=Simulation::new();
            let belt=belt_view.universe.systems[0].bodies.iter().find(|b|b.kind==BodyKind::AsteroidBelt).unwrap().clone();
            belt_view.universe.systems[0].stations.clear();
            belt_view.economy.npcs.clear();
            for (name,distance) in [("celestial_asteroid_belt_far",22000.),("celestial_asteroid_belt_near",2600.)] {
                belt_view.pilot.pos=belt.pos.add(Vec3::new(0.,600.,distance));
                belt_view.pilot.basis=Basis::from_forward(belt.pos.sub(belt_view.pilot.pos));
                render(&belt_view,name);
            }
            return;
        }
        // View a ringed giant from both faces at a shallow angle. Keep the
        // identical tilted planet in the reference so only the ring can vary.
        let mut ringed = Simulation::new();
        let mut giant = ringed.universe.systems[0]
            .bodies
            .iter()
            .find(|body| body.has_rings)
            .unwrap()
            .clone();
        giant.pos = Vec3::ZERO;
        let radius = giant.radius;
        ringed.universe.systems[0].bodies = vec![giant];
        ringed.universe.systems[0].stations.clear();
        ringed.universe.systems[0].asteroids.clear();
        ringed.universe.systems[0].sun_dir = Vec3::new(0.60, 0.35, -0.70).norm();
        ringed.economy.npcs.clear();
        ringed.raiders.clear();
        let axis = planet_axes(true);
        for (face, frame) in [(1., "ring_above"), (-1., "ring_below")] {
            let eye = axis.forward.scale(-1.)
                .add(axis.up.scale(face * 0.29)).norm().scale(radius * 4.7);
            let camera = Basis::from_forward(eye.scale(-1.));
            ringed.pilot.pos = eye;
            ringed.pilot.basis = camera;
            let with_ring = render(&ringed, frame);
            let planet_only = render(&ringed, &format!("{frame}_no_ring"));
            let mut foreground = 0;
            let mut occluded = 0;
            for y in (200..520).step_by(2) {
                for x in (440..840).step_by(2) {
                    let ray = camera.forward
                        .add(camera.right.scale((x as f64 + 0.5 - 640.) / (360. * 1.66)))
                        .add(camera.up.scale((360. - (y as f64 + 0.5)) / (360. * 1.66)))
                        .norm();
                    let closest = ray.dot(eye.scale(-1.));
                    let impact_sq = eye.len_sq() - closest * closest;
                    // Ignore the limb, where meshes and subpixel AA matter.
                    if impact_sq >= (radius * 0.86).powi(2) {
                        continue;
                    }
                    let ring_distance = -eye.dot(axis.up) / ray.dot(axis.up);
                    let ring_radius = eye.add(ray.scale(ring_distance)).len() / radius;
                    if ring_distance <= 0. || !(1.52..2.12).contains(&ring_radius) {
                        continue;
                    }
                    let surface = closest - (radius * radius - impact_sq).sqrt();
                    let i = (y * 1280 + x) * 3;
                    let change = (0..3).map(|c| with_ring[i+c].abs_diff(planet_only[i+c])).max().unwrap();
                    if ring_distance < surface - radius * 0.06 {
                        foreground += usize::from(change > 8);
                    } else if ring_distance > surface + radius * 0.06 {
                        assert!(change <= 2, "{frame}: a ring behind the planet must stay hidden");
                        occluded += 1;
                    }
                }
            }
            assert!(foreground >= 100, "{frame}: ring should cross the near side ({foreground})");
            assert!(occluded >= 100, "{frame}: must exercise far-side occlusion ({occluded})");
        }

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
        let station_fixture = sys.stations.pop().unwrap();
        let empty_approach = render(&preview, "station_empty");
        preview.universe.systems[0].stations.push(station_fixture);
        let mut seen = Vec::new();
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
            let pixels = render(&preview, name);
            let changed = pixels
                .chunks_exact(3)
                .zip(empty_approach.chunks_exact(3))
                .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 10))
                .count();
            assert!(changed > 1200, "{name}: exterior covers only {changed} pixels");
            assert!(!seen.contains(&pixels), "{name}: duplicate exterior render");
            seen.push(pixels);
            preview.pilot.pos = Vec3::new(540., 230., 140.);
            preview.pilot.basis = Basis::from_forward(Vec3::new(0., 0., 1100.).sub(preview.pilot.pos));
            render(&preview, &format!("{name}_angle"));
            preview.pilot.pos = Vec3::ZERO;
            preview.pilot.basis = Basis::identity();
        }
        preview.universe.systems[0].stations[0].kind = TradeHub;
        let station = render(&preview, "station_hub");
        preview.universe.systems[0].stations[0].under_construction = true;
        let construction = render(&preview, "construction_outside");
        assert_ne!(station, construction);
        render(&preview, "construction_hangar");
        render(&preview, "construction_approach");
        render(&preview, "construction_inspect");
        preview.universe.systems[0].stations.clear();
        let empty = render(&preview, "kragor_unseen");
        preview.kragor_bases.push(yorunge_core::KragorBaseVisual {
            id: "preview".into(), guard_count: 2, hp: 120., max_hp: 120.,
            system_id: preview.pilot.system_id.clone(),
            pos: Vec3::new(0., 0., 1100.),
            constructing: true,
        });
        let site = render(&preview, "kragor_construction");
        preview.kragor_bases[0].constructing = false;
        let base = render(&preview, "kragor_active");
        assert_ne!(empty, site, "surveyed construction renders 3D geometry");
        assert_ne!(site, base, "active installation has a different silhouette");
        preview.kragor_bases.clear();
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
        let mut mining = Simulation::new();
        crate::cockpit::mining_fixture(&mut mining);
        render(&mining, "mining_fx");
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
            render(&sim, &format!("touchdown_{}", class.spec().id));
        }
        if std::env::var_os("WARPBOUND_LANDING_SEQUENCE").is_some() {
            sim.pilot.ship.class = yorunge_core::ships::ShipClass::Kesif;
            for i in 0..192 {
                render(&sim, &format!("landing_frame_{i:03}"));
            }
        }
        sim.pilot.ship.class = yorunge_core::ships::ShipClass::Kesif;
        for station in ["hub", "research", "mining", "outpost", "refinery", "shipyard", "construction_station"] {
            render(&sim, &format!("space_station_{station}"));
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
