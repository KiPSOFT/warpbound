use wgpu::util::DeviceExt;

const BLOOM_THRESHOLD: f32 = 1.08;
const BLOOM_KNEE: f32 = 0.16;
const BLOOM_SCATTER: f32 = 0.66;
const BLOOM_INTENSITY: f32 = 0.30;
const EXPOSURE: f32 = 1.05;
const VIGNETTE: f32 = 0.12;
const MAX_BLOOM_MIPS: usize = 2;

struct BloomMip {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    downsample_bg: wgpu::BindGroup,
    upsample_bg: Option<wgpu::BindGroup>,
}

pub struct PostProcess {
    hdr_format: wgpu::TextureFormat,
    surface_target: wgpu::TextureFormat,
    width: u32,
    height: u32,
    sampler: wgpu::Sampler,
    group0_layout: wgpu::BindGroupLayout,
    group1_layout: wgpu::BindGroupLayout,
    prefilter_pipeline: wgpu::RenderPipeline,
    downsample_pipeline: wgpu::RenderPipeline,
    upsample_pipeline: wgpu::RenderPipeline,
    tonemap_pipeline: wgpu::RenderPipeline,
    _hdr_texture: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    mips: Vec<BloomMip>,
    tonemap_bg0: wgpu::BindGroup,
    tonemap_bg1: wgpu::BindGroup,
}

impl PostProcess {
    pub fn new(
        device: &wgpu::Device,
        adapter: &wgpu::Adapter,
        width: u32,
        height: u32,
        surface_target: wgpu::TextureFormat,
    ) -> Self {
        let features = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let required_usages =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let required_flags = wgpu::TextureFormatFeatureFlags::FILTERABLE
            | wgpu::TextureFormatFeatureFlags::BLENDABLE;
        let hdr_format = if features.allowed_usages.contains(required_usages)
            && features.flags.contains(required_flags)
        {
            wgpu::TextureFormat::Rgba16Float
        } else {
            surface_target.remove_srgb_suffix()
        };

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Post linear sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let group0_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post group 0"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(32),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let group1_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post group 1"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("post.wgsl"));

        let pass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post bloom pass layout"),
            bind_group_layouts: &[&group0_layout],
            push_constant_ranges: &[],
        });

        let tonemap_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post tonemap layout"),
            bind_group_layouts: &[&group0_layout, &group1_layout],
            push_constant_ranges: &[],
        });

        let make_pipeline = |label,
                             layout: &wgpu::PipelineLayout,
                             entry: &str,
                             format: wgpu::TextureFormat,
                             blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };

        let prefilter_pipeline =
            make_pipeline("Post prefilter", &pass_layout, "fs_prefilter", hdr_format, None);
        let downsample_pipeline =
            make_pipeline("Post downsample", &pass_layout, "fs_downsample", hdr_format, None);
        let upsample_pipeline = make_pipeline(
            "Post upsample",
            &pass_layout,
            "fs_upsample",
            hdr_format,
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
        );
        let tonemap_pipeline = make_pipeline(
            "Post tonemap",
            &tonemap_layout,
            "fs_tonemap",
            surface_target,
            None,
        );

        let w = width.max(1);
        let h = height.max(1);
        let (_hdr_texture, hdr_view, mips, tonemap_bg0, tonemap_bg1) = Self::build_targets(
            device,
            hdr_format,
            surface_target,
            w,
            h,
            &sampler,
            &group0_layout,
            &group1_layout,
        );

        Self {
            hdr_format,
            surface_target,
            width: w,
            height: h,
            sampler,
            group0_layout,
            group1_layout,
            prefilter_pipeline,
            downsample_pipeline,
            upsample_pipeline,
            tonemap_pipeline,
            _hdr_texture,
            hdr_view,
            mips,
            tonemap_bg0,
            tonemap_bg1,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        (
            self._hdr_texture,
            self.hdr_view,
            self.mips,
            self.tonemap_bg0,
            self.tonemap_bg1,
        ) = Self::build_targets(
            device,
            self.hdr_format,
            self.surface_target,
            w,
            h,
            &self.sampler,
            &self.group0_layout,
            &self.group1_layout,
        );
    }

    pub fn hdr_format(&self) -> wgpu::TextureFormat {
        self.hdr_format
    }

    pub fn hdr_view(&self) -> &wgpu::TextureView {
        &self.hdr_view
    }

    #[allow(dead_code)]
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder, dst_view: &wgpu::TextureView) {
        self.resolve_with_overlay(encoder, dst_view, |_| {});
    }

    pub fn resolve_with_overlay<F: FnOnce(&mut wgpu::RenderPass<'_>)>(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        dst_view: &wgpu::TextureView,
        overlay: F,
    ) {
        // 1. Prefilter: hdr_view -> mips[0]
        Self::run_fullscreen(
            encoder,
            "Post prefilter",
            &self.prefilter_pipeline,
            &self.mips[0].view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &self.mips[0].downsample_bg,
            None,
        );

        // 2. Downsample: mips[i-1] -> mips[i]
        for i in 1..self.mips.len() {
            Self::run_fullscreen(
                encoder,
                "Post downsample",
                &self.downsample_pipeline,
                &self.mips[i].view,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                &self.mips[i].downsample_bg,
                None,
            );
        }

        // 3. Upsample (additive): mips[i] -> mips[i-1]
        for i in (1..self.mips.len()).rev() {
            if let Some(bg) = &self.mips[i].upsample_bg {
                Self::run_fullscreen(
                    encoder,
                    "Post upsample",
                    &self.upsample_pipeline,
                    &self.mips[i - 1].view,
                    wgpu::LoadOp::Load,
                    bg,
                    None,
                );
            }
        }

        // 4. Tonemap: (hdr_view, mips[0]) -> dst_view (+ optional overlay)
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Post tonemap"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.tonemap_pipeline);
        pass.set_bind_group(0, &self.tonemap_bg0, &[]);
        pass.set_bind_group(1, &self.tonemap_bg1, &[]);
        pass.draw(0..3, 0..1);
        overlay(&mut pass);
    }

    fn run_fullscreen(
        encoder: &mut wgpu::CommandEncoder,
        label: &str,
        pipeline: &wgpu::RenderPipeline,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        bg0: &wgpu::BindGroup,
        bg1: Option<&wgpu::BindGroup>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bg0, &[]);
        if let Some(bg1) = bg1 {
            pass.set_bind_group(1, bg1, &[]);
        }
        pass.draw(0..3, 0..1);
    }

    fn create_params_bg(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        src_view: &wgpu::TextureView,
        params: [f32; 8],
    ) -> wgpu::BindGroup {
        let mut bytes = [0u8; 32];
        for (i, val) in params.iter().enumerate() {
            bytes[i * 4..(i + 1) * 4].copy_from_slice(&val.to_le_bytes());
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Post params"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    fn build_targets(
        device: &wgpu::Device,
        hdr_format: wgpu::TextureFormat,
        surface_target: wgpu::TextureFormat,
        w: u32,
        h: u32,
        sampler: &wgpu::Sampler,
        group0_layout: &wgpu::BindGroupLayout,
        group1_layout: &wgpu::BindGroupLayout,
    ) -> (
        wgpu::Texture,
        wgpu::TextureView,
        Vec<BloomMip>,
        wgpu::BindGroup,
        wgpu::BindGroup,
    ) {
        let make_tex = |label: &str, width: u32, height: u32| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: hdr_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            (texture, view)
        };

        let (hdr_texture, hdr_view) = make_tex("HDR scene", w, h);

        let mut mip_sizes = Vec::with_capacity(MAX_BLOOM_MIPS);
        let mut mw = (w / 4).max(1);
        let mut mh = (h / 4).max(1);
        for _ in 0..MAX_BLOOM_MIPS {
            mip_sizes.push((mw, mh));
            if mw == 1 && mh == 1 {
                break;
            }
            let next_w = (mw / 2).max(1);
            let next_h = (mh / 2).max(1);
            if next_w == mw && next_h == mh {
                break;
            }
            mw = next_w;
            mh = next_h;
        }

        let mut mips: Vec<BloomMip> = Vec::with_capacity(mip_sizes.len());
        for (i, &(mw, mh)) in mip_sizes.iter().enumerate() {
            let (texture, view) = make_tex("Bloom mip", mw, mh);
            let (src_view, src_w, src_h) = if i == 0 {
                (&hdr_view, w, h)
            } else {
                (&mips[i - 1].view, mips[i - 1].width, mips[i - 1].height)
            };
            let downsample_bg = Self::create_params_bg(
                device,
                group0_layout,
                sampler,
                src_view,
                [
                    1.0 / src_w as f32,
                    1.0 / src_h as f32,
                    BLOOM_THRESHOLD,
                    BLOOM_KNEE,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ],
            );
            let upsample_bg = (i > 0).then(|| {
                Self::create_params_bg(
                    device,
                    group0_layout,
                    sampler,
                    &view,
                    [
                        1.0 / mw as f32,
                        1.0 / mh as f32,
                        BLOOM_THRESHOLD,
                        BLOOM_KNEE,
                        BLOOM_SCATTER,
                        0.0,
                        0.0,
                        0.0,
                    ],
                )
            });
            mips.push(BloomMip {
                _texture: texture,
                view,
                width: mw,
                height: mh,
                downsample_bg,
                upsample_bg,
            });
        }

        let encode_srgb = if surface_target.is_srgb() { 0.0 } else { 1.0 };
        let tonemap_bg0 = Self::create_params_bg(
            device,
            group0_layout,
            sampler,
            &hdr_view,
            [
                1.0 / w as f32,
                1.0 / h as f32,
                BLOOM_THRESHOLD,
                BLOOM_KNEE,
                BLOOM_INTENSITY,
                EXPOSURE,
                VIGNETTE,
                encode_srgb,
            ],
        );
        let tonemap_bg1 = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Post tonemap bloom"),
            layout: group1_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&mips[0].view),
            }],
        });

        (hdr_texture, hdr_view, mips, tonemap_bg0, tonemap_bg1)
    }
}
