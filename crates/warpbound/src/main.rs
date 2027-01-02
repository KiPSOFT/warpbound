mod audio;
mod cockpit;
mod crew_deck;
mod orbit;
mod post;
mod steering;
mod tts;
mod world;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
use yorunge_core::Simulation;

struct Renderer {
    cockpit: cockpit::Cockpit,
    world: world::World,
    post: post::PostProcess,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    target: wgpu::TextureFormat,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    hud: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    data: Vec<u8>,
    #[cfg(target_arch = "wasm32")]
    first_frame_presented: bool,
}

// Expose startup progress in the browser console and DOM for support reports.
#[cfg(target_arch = "wasm32")]
fn web_startup_attribute(name: &str, value: &str) {
    if let Some(root) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
    {
        let _ = root.set_attribute(name, value);
    }
}

#[cfg(target_arch = "wasm32")]
fn web_startup_stage(stage: &str) {
    web_startup_attribute("data-warpbound-stage", stage);
    web_sys::console::info_1(&format!("[Warpbound] startup: {stage}").into());
}

#[cfg(target_arch = "wasm32")]
async fn web_graphics_instance() -> wgpu::Instance {
    let webgl_selected = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
        .and_then(|root| root.get_attribute("data-warpbound-renderer"))
        .as_deref()
        == Some("webgl");
    let webgl_requested = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("renderer"))
        .as_deref()
        == Some("webgl");
    let mut descriptor = wgpu::InstanceDescriptor::default();
    if webgl_selected || webgl_requested {
        // A canvas cannot change context type after it has been initialized.
        // Select GL before creating its surface, including when explicitly
        // requested by ?renderer=webgl.
        descriptor.backends = wgpu::Backends::GL;
        wgpu::Instance::new(&descriptor)
    } else {
        // Some browsers (notably Chromium on Linux) expose navigator.gpu
        // even when requestAdapter() returns null. Instance::default()
        // checks only the property; wgpu's async helper checks an adapter.
        wgpu::util::new_instance_with_webgpu_detection(&descriptor).await
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn web_required_limits(adapter_limits: wgpu::Limits, backend: wgpu::Backend) -> wgpu::Limits {
    let mut limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter_limits);
    if backend == wgpu::Backend::Gl {
        // Stars, world, reticle and cockpit each render to a single color
        // attachment. Chromium's ANGLE/SwiftShader WebGL2 can advertise fewer
        // attachments than wgpu's downlevel default of eight (observed: six).
        // Asking for extra unused attachments rejects an otherwise usable GPU.
        limits.max_color_attachments = 1;
        // Allow the most expensive single color format; the surface's
        // concrete format is chosen after device creation.
        limits.max_color_attachment_bytes_per_sample = wgpu::TextureFormat::MAX_TARGET_PIXEL_BYTE_COST;
    }
    limits
}

#[cfg(test)]
mod web_renderer_limit_tests {
    use super::*;

    #[test]
    fn web_renderer_limits_accept_linux_gl_with_six_color_attachments() {
        let mut adapter = wgpu::Limits::downlevel_webgl2_defaults();
        adapter.max_color_attachments = 6;
        adapter.max_color_attachment_bytes_per_sample = 6 * wgpu::TextureFormat::MAX_TARGET_PIXEL_BYTE_COST;
        assert!(!wgpu::Limits::downlevel_webgl2_defaults().check_limits(&adapter));
        let required = web_required_limits(adapter.clone(), wgpu::Backend::Gl);
        assert_eq!(required.max_color_attachments, 1);
        assert_eq!(required.max_color_attachment_bytes_per_sample, wgpu::TextureFormat::MAX_TARGET_PIXEL_BYTE_COST);
        assert!(required.check_limits(&adapter));
        // The same request shape works on a GL adapter with one attachment.
        adapter.max_color_attachments = 1;
        adapter.max_color_attachment_bytes_per_sample = wgpu::TextureFormat::MAX_TARGET_PIXEL_BYTE_COST;
        assert!(required.check_limits(&adapter));
    }

    #[test]
    fn web_renderer_limits_keep_non_gl_requirements_and_other_gl_limits() {
        let adapter = wgpu::Limits::default();
        let previously_required = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.clone());
        assert_eq!(web_required_limits(adapter.clone(), wgpu::Backend::BrowserWebGpu), previously_required);
        let mut gl = web_required_limits(adapter, wgpu::Backend::Gl);
        gl.max_color_attachments = previously_required.max_color_attachments;
        gl.max_color_attachment_bytes_per_sample = previously_required.max_color_attachment_bytes_per_sample;
        assert_eq!(gl, previously_required);
    }
}

const STRIDE: u64 = 20;

fn capped_render_size(phys_w: u32, phys_h: u32, scale_factor: f64, max_dpr: f64, max_pixels: f64) -> (u32, u32) {
    let sw = phys_w.max(1);
    let sh = phys_h.max(1);
    let dpr_scale = if scale_factor > max_dpr { max_dpr / scale_factor } else { 1.0 };
    let w1 = (sw as f64 * dpr_scale).round().max(1.0);
    let h1 = (sh as f64 * dpr_scale).round().max(1.0);
    let budget_scale = if w1 * h1 > max_pixels {
        (max_pixels / (w1 * h1)).sqrt()
    } else {
        1.0
    };
    let rw = ((w1 * budget_scale).round() as u32).clamp(1, sw);
    let rh = ((h1 * budget_scale).round() as u32).clamp(1, sh);
    (rw, rh)
}

#[cfg(target_arch = "wasm32")]
fn surface_render_size(phys_w: u32, phys_h: u32, scale_factor: f64) -> (u32, u32) {
    capped_render_size(phys_w, phys_h, scale_factor, 1.25, 1_843_200.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn surface_render_size(phys_w: u32, phys_h: u32, _scale_factor: f64) -> (u32, u32) {
    (phys_w.max(1), phys_h.max(1))
}

#[cfg(target_arch = "wasm32")]
fn scene_render_size(phys_w: u32, phys_h: u32, scale_factor: f64) -> (u32, u32) {
    capped_render_size(phys_w, phys_h, scale_factor, 1.10, 1_382_400.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn scene_render_size(phys_w: u32, phys_h: u32, scale_factor: f64) -> (u32, u32) {
    capped_render_size(phys_w, phys_h, scale_factor, 1.25, 2_073_600.0)
}
impl Renderer {
    async fn new(window: Arc<Window>, count: usize) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let instance = wgpu::Instance::default();
        #[cfg(target_arch = "wasm32")]
        let instance = {
            web_startup_stage("graphics-backend");
            web_graphics_instance().await
        };
        #[cfg(target_arch = "wasm32")]
        web_startup_stage("graphics-surface");
        let surface = instance
            .create_surface(window.clone())
            .expect("Failed to create graphics surface");
        #[cfg(target_arch = "wasm32")]
        web_startup_stage("graphics-adapter");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("No compatible graphics adapter");
        let info = adapter.get_info();
        eprintln!("{} ({:?})", info.name, info.backend);
        #[cfg(target_arch = "wasm32")]
        {
            let backend = if info.backend == wgpu::Backend::Gl {
                "webgl"
            } else {
                info.backend.to_str()
            };
            web_startup_attribute("data-warpbound-backend", backend);
            web_sys::console::info_1(
                &format!("[Warpbound] graphics backend: {backend}; adapter: {}", info.name).into(),
            );
            web_startup_stage("graphics-device");
        }
        #[cfg(target_arch = "wasm32")]
        let limits = web_required_limits(adapter.limits(), info.backend);
        #[cfg(not(target_arch = "wasm32"))]
        let limits = wgpu::Limits::default();
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_limits: limits,
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("Failed to create graphics device");
        #[cfg(target_arch = "wasm32")]
        web_startup_stage("graphics-configure");
        let size = window.inner_size();
        let scale = window.scale_factor();
        let (surf_w, surf_h) = surface_render_size(size.width, size.height, scale);
        let mut config = surface
            .get_default_config(&adapter, surf_w, surf_h)
            .expect("No supported graphics surface configuration");
        config.width = surf_w;
        config.height = surf_h;
        let target = if info.backend == wgpu::Backend::Gl {
            config.format
        } else {
            let srgb = config.format.add_srgb_suffix();
            if srgb != config.format {
                config.view_formats.push(srgb);
            }
            srgb
        };
        surface.configure(&device, &config);
        #[cfg(target_arch = "wasm32")]
        web_startup_stage("graphics-pipelines");
        let shader = device.create_shader_module(wgpu::include_wgsl!("stars.wgsl"));
        let (raw_sw, raw_sh) = scene_render_size(size.width, size.height, scale);
        let scene_w = raw_sw.min(surf_w);
        let scene_h = raw_sh.min(surf_h);
        let mut scene_config = config.clone();
        scene_config.width = scene_w;
        scene_config.height = scene_h;
        let post = post::PostProcess::new(&device, &adapter, scene_w, scene_h, target);
        let hdr_format = post.hdr_format();
        window.set_cursor(winit::window::CursorIcon::Crosshair);
        let make_pipeline = |label, shader: &wgpu::ShaderModule, blend, format, depth_stencil| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: STRIDE,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32],
                    }],
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline(
            "Stars",
            &shader,
            None,
            hdr_format,
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
        );
        let reticle = device.create_shader_module(wgpu::include_wgsl!("reticle.wgsl"));
        let hud = make_pipeline(
            "Cockpit reticle",
            &reticle,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            target,
            None,
        );
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Star instances"),
            size: (count as u64 + 1) * STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        #[cfg(target_arch = "wasm32")]
        web_startup_stage("cockpit-world");
        Self {
            cockpit: cockpit::Cockpit::new(&window, &device, target),
            world: world::World::new(&device, &queue, &scene_config, hdr_format),
            post,
            window,
            surface,
            config,
            target,
            device,
            queue,
            pipeline,
            hud,
            vertices,
            data: Vec::with_capacity(count * STRIDE as usize),
            #[cfg(target_arch = "wasm32")]
            first_frame_presented: false,
        }
    }

    fn resize(&mut self) {
        let size = self.window.inner_size();
        if size.width > 0 && size.height > 0 {
            let scale = self.window.scale_factor();
            let (surf_w, surf_h) = surface_render_size(size.width, size.height, scale);
            self.config.width = surf_w;
            self.config.height = surf_h;
            self.surface.configure(&self.device, &self.config);
            let (raw_sw, raw_sh) = scene_render_size(size.width, size.height, scale);
            let scene_w = raw_sw.min(surf_w);
            let scene_h = raw_sh.min(surf_h);
            self.world.resize_scene(&self.device, scene_w, scene_h);
            self.post.resize(&self.device, scene_w, scene_h);
            self.window.request_redraw();
        }
    }

    fn draw(&mut self, sim: &mut Simulation, hover: (f64, f64)) -> Result<(), wgpu::SurfaceError> {
        let phys = self.window.inner_size();
        if phys.width == 0 || phys.height == 0 {
            return Ok(());
        }
        let native_scale = self.window.scale_factor();
        let logical_w = (phys.width.max(1) as f64 / native_scale).max(1.0);
        let logical_h = (phys.height.max(1) as f64 / native_scale).max(1.0);
        let (surf_w, surf_h) = surface_render_size(phys.width, phys.height, native_scale);
        if (surf_w, surf_h) != (self.config.width, self.config.height) {
            self.config.width = surf_w;
            self.config.height = surf_h;
            self.surface.configure(&self.device, &self.config);
        }
        let (raw_sw, raw_sh) = scene_render_size(phys.width, phys.height, native_scale);
        let (scene_w, scene_h) = (
            raw_sw.min(self.config.width),
            raw_sh.min(self.config.height),
        );
        self.world.resize_scene(&self.device, scene_w, scene_h);
        self.post.resize(&self.device, scene_w, scene_h);

        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.target),
            ..Default::default()
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if self.cockpit.prepare_ship_loss(sim) {
            self.world.orbit = None;
        }
        self.cockpit.prepare_docking_visuals(sim, &mut self.world.orbit);
        self.world.bay_look = self.cockpit.bay_look();
        self.world.bay_camera = self.cockpit.bay_camera();
        self.world.bay_progress = self.cockpit.bay_progress();
        self.world.park_slot = self.cockpit.park_slot();
        self.world.parking_motion = self.cockpit.parking_motion();
        self.cockpit.ensure_walk_available(sim);
        self.world.deck_walk = self.cockpit.walk().cloned();
        if self.world.deck_walk.is_some() { self.world.orbit = None; }
        let aspect = self.config.width as f64 / self.config.height as f64;
        let basis = if let Some(basis) = self.world.walk_basis(sim) {
            basis
        } else if sim.pilot.docked_station_id.is_some() {
            self.world.bay_basis(aspect)
        } else {
            self.world
                .orbit
                .as_ref()
                .map_or(sim.pilot.basis, |o| o.camera(&sim.pilot).1)
        };
        let w = self.config.width as f64;
        let h = self.config.height as f64;
        self.data.clear();
        for star in &sim.stars {
            let z = star.dir.dot(basis.forward);
            if z <= 0.001 {
                continue;
            }
            let x = star.dir.dot(basis.right) * 1.66 * h / (z * w);
            let y = star.dir.dot(basis.up) * 1.66 / z;
            let radius_ndc_x = (star.size * 5.0 / logical_w).max(1.1 / scene_w as f64);
            let radius_ndc_y = (star.size * 5.0 / logical_h).max(1.1 / scene_h as f64);
            for value in [x, y, radius_ndc_x, radius_ndc_y, star.brightness] {
                self.data.extend_from_slice(&(value as f32).to_ne_bytes());
            }
        }
        let stars = (self.data.len() as u64 / STRIDE) as u32;
        let render_scale = self.config.width as f64 / logical_w;
        for value in [
            2.0 / logical_w,
            -2.0 / logical_h,
            hover.0 * 68.0,
            -hover.1 * 68.0,
            render_scale,
        ] {
            self.data.extend_from_slice(&(value as f32).to_ne_bytes());
        }
        self.queue.write_buffer(&self.vertices, 0, &self.data);
        if self.world.deck_walk.is_some()
            || sim.pilot.flight_status() != yorunge_core::flight::FlightStatus::WarpTransit
        {
            self.world.draw_with_stars(
                &self.device,
                &self.queue,
                &mut encoder,
                self.post.hdr_view(),
                sim,
                aspect,
                Some((&self.pipeline, &self.vertices, stars)),
            );
        } else {
            // Warp bypasses World::prepare; do not carry old trails to arrival.
            self.world.clear_trails();
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Warp stars"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.post.hdr_view(),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.world.depth_view(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..4, 0..stars);
        }
        let show_reticle = self.world.deck_walk.is_none() && self.world.parking_motion.is_none()
            && !(sim.pilot.docked_station_id.is_some() && self.world.bay_progress < 1.);
        self.post.resolve_with_overlay(&mut encoder, &view, |pass| {
            if show_reticle {
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_pipeline(&self.hud);
                pass.draw(0..4, stars..stars + 1);
            }
        });
        self.cockpit.frame(
            &self.window,
            &self.device,
            &self.queue,
            &mut encoder,
            &view,
            [self.config.width, self.config.height],
            sim,
            &mut self.world.orbit,
            hover,
        );
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        frame.present();
        #[cfg(target_arch = "wasm32")]
        if !self.first_frame_presented {
            self.first_frame_presented = true;
            web_startup_stage("ready");
            if let Some(loading) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.get_element_by_id("loading"))
            {
                loading.remove();
            }
        }
        Ok(())
    }
}

struct App {
    audio: audio::Audio,
    tts: tts::Tts,
    renderer: Option<Renderer>,
    sim: Simulation,
    keys: HashSet<KeyCode>,
    mouse: steering::Steering,
    steer_touch: Option<u64>,
    touches: HashMap<u64, (f64, f64)>,
    last: Instant,
    last_input: Instant,
    #[cfg(not(target_arch = "wasm32"))]
    next_frame: Instant,
    acc: f64,
    hidden: bool,
    backgrounded: bool,
    smoke_test: bool,
}
impl App {
    fn background_step(&mut self) {
        let Some(r) = self.renderer.as_mut() else {
            return;
        };
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f64();
        if elapsed < 2.0 {
            return;
        }
        self.last = now;
        self.backgrounded = true;
        if !r.cockpit.guide_active() {
            let mut rem = elapsed.min(12.0);
            while rem > 0.0 {
                let dt = rem.min(0.05);
                self.sim.set_input(0., 0., 0., 0., 0.);
                self.sim.step(dt);
                rem -= dt;
            }
        }
        r.cockpit.background_tick(&mut self.sim);
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.renderer.is_none() {
            let window = el
                .create_window(
                    Window::default_attributes()
                        .with_title("Warpbound · Native Preview")
                        .with_inner_size(winit::dpi::LogicalSize::new(1280, 720)),
                )
                .unwrap();
            self.renderer = Some(pollster::block_on(Renderer::new(
                Arc::new(window),
                self.sim.stars.len(),
            )));
            self.last = Instant::now();
            self.last_input = self.last;
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.next_frame = self.last;
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(renderer) = &self.renderer {
            renderer.window.request_redraw();
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        use KeyCode::*;
        let Some(r) = self.renderer.as_mut() else {
            return;
        };
        let blocked = r.cockpit.event(&r.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                self.tts.silence();
                r.cockpit.save(&self.sim);
                el.exit()
            }
            WindowEvent::Focused(false) => {
                r.cockpit.save(&self.sim);
                self.audio.silence();
                self.tts.silence();
                self.keys.clear();
                self.touches.clear();
                self.steer_touch = None;
                if let Some(o) = &mut r.world.orbit {
                    o.button(false)
                }
                if let Some(walk) = r.cockpit.walk_mut() {
                    walk.button(false);
                    walk.touch_forward = 0.;
                    walk.touch_right = 0.;
                }
                self.mouse.reset();
            }
            WindowEvent::CursorLeft { .. } => self.mouse.leave(),
            WindowEvent::CursorMoved { position, .. } if r.window.has_focus() => {
                self.last_input = Instant::now();
                if blocked {
                    if let Some(walk) = r.cockpit.walk_mut() { walk.button(false); }
                    self.mouse.suspend_hover();
                    return;
                }
                let scale = r.window.scale_factor();
                let pos = position.to_logical::<f64>(scale);
                let size = r.window.inner_size().to_logical::<f64>(scale);
                if let Some(walk) = r.cockpit.walk_mut() {
                    walk.look(pos.x, pos.y)
                } else if let Some(o) = &mut r.world.orbit {
                    o.moved(pos.x, pos.y)
                } else {
                    self.mouse.moved(pos.x, pos.y, size.width, size.height);
                }
            }
            WindowEvent::MouseInput { state, .. } => {
                self.last_input = Instant::now();
                if state.is_pressed() {
                    self.audio.start();
                }
                if blocked && state.is_pressed() {
                    return;
                }
                if let Some(walk) = r.cockpit.walk_mut() {
                    walk.button(state.is_pressed())
                } else if let Some(o) = &mut r.world.orbit {
                    o.button(state.is_pressed())
                } else {
                    self.mouse.button(state.is_pressed())
                }
            }
            WindowEvent::Touch(touch) => {
                self.last_input = Instant::now();
                use winit::event::TouchPhase::*;
                r.cockpit.enable_touch();
                self.mouse.set_touch(true);
                let scale = r.window.scale_factor();
                let pos = touch.location.to_logical::<f64>(scale);
                let size = r.window.inner_size().to_logical::<f64>(scale);
                if let Some(walk) = r.cockpit.walk_mut() {
                    match touch.phase {
                        Started if !blocked && self.steer_touch.is_none() => {
                            self.steer_touch = Some(touch.id);
                            walk.touch_start(pos.x, pos.y);
                        }
                        Moved if !blocked && self.steer_touch == Some(touch.id) => walk.look(pos.x, pos.y),
                        Ended | Cancelled if self.steer_touch == Some(touch.id) => {
                            self.steer_touch = None;
                            walk.button(false);
                        }
                        _ => {}
                    }
                    return;
                }
                match touch.phase {
                    Started => {
                        self.audio.start();
                        if !blocked {
                            self.touches.insert(touch.id, (pos.x, pos.y));
                            if self.touches.len() >= 2 && r.world.orbit.is_some() {
                                self.steer_touch = None;
                                if let Some(o) = &mut r.world.orbit {
                                    o.button(false);
                                }
                            } else if self.touches.len() == 1 && self.steer_touch.is_none() {
                                self.steer_touch = Some(touch.id);
                                if let Some(o) = &mut r.world.orbit {
                                    o.touch_start(pos.x, pos.y);
                                } else {
                                    self.mouse.touch_start(pos.x, pos.y);
                                }
                            }
                        }
                    }
                    Moved => {
                        if self.touches.contains_key(&touch.id) {
                            let prev_dist = if self.touches.len() == 2 {
                                let mut it = self.touches.values().copied();
                                if let (Some(a), Some(b)) = (it.next(), it.next()) {
                                    Some(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt())
                                } else {
                                    None
                                }
                            } else {
                                None
                            };
                            self.touches.insert(touch.id, (pos.x, pos.y));
                            if let (Some(prev), Some(o)) = (prev_dist, &mut r.world.orbit) {
                                let mut it = self.touches.values().copied();
                                if let (Some(a), Some(b)) = (it.next(), it.next()) {
                                    let new_dist =
                                        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
                                    o.zoom((new_dist - prev) * 2.2);
                                }
                            } else if !blocked && self.steer_touch == Some(touch.id) {
                                if let Some(o) = &mut r.world.orbit {
                                    o.moved(pos.x, pos.y);
                                } else {
                                    self.mouse.moved(pos.x, pos.y, size.width, size.height);
                                }
                            }
                        }
                    }
                    Ended | Cancelled => {
                        self.touches.remove(&touch.id);
                        if self.steer_touch == Some(touch.id) {
                            self.steer_touch = None;
                            if let Some(o) = &mut r.world.orbit {
                                o.button(false);
                            } else {
                                self.mouse.button(false);
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !blocked => {
                self.last_input = Instant::now();
                if let Some(o) = &mut r.world.orbit {
                    use winit::event::MouseScrollDelta::*;
                    o.zoom(match delta {
                        LineDelta(_, lines) => lines as f64 * 100.,
                        PixelDelta(pos) => pos.y / r.window.scale_factor(),
                    });
                }
            }
            WindowEvent::Occluded(hidden) => {
                if hidden {
                    self.audio.silence();
                    self.tts.silence();
                } else if (Instant::now() - self.last).as_secs_f64() > 2.5
                    || std::mem::take(&mut self.backgrounded)
                {
                    r.cockpit.on_resume();
                }
                self.hidden = hidden;
                self.last = Instant::now();
                if !hidden {
                    r.window.request_redraw();
                }
            }
            WindowEvent::Focused(true) => {
                self.last_input = Instant::now();
                if (Instant::now() - self.last).as_secs_f64() > 2.5
                    || std::mem::take(&mut self.backgrounded)
                {
                    r.cockpit.on_resume();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => r.resize(),
            WindowEvent::KeyboardInput { event, .. } => {
                self.last_input = Instant::now();
                if event.state.is_pressed() && !event.repeat {
                    self.audio.start();
                }
                if let PhysicalKey::Code(key) = event.physical_key {
                    if r.cockpit.ship_loss_active() || self.sim.awaiting_online_rescue {
                        self.keys.clear();
                        self.touches.clear();
                        self.steer_touch = None;
                        self.mouse.reset();
                        return;
                    }
                    if r.cockpit.walk().is_some() {
                        if event.state.is_pressed() && !event.repeat && matches!(key, KeyB | Escape) {
                            r.cockpit.toggle_walk(&self.sim);
                            self.keys.clear();
                            self.touches.clear();
                            self.steer_touch = None;
                            self.mouse.reset();
                        } else if matches!(key, KeyW | KeyA | KeyS | KeyD | ArrowUp | ArrowDown | ArrowLeft | ArrowRight) {
                            if event.state.is_pressed() { self.keys.insert(key); }
                            else { self.keys.remove(&key); }
                        }
                        return;
                    }
                    if key == KeyB && event.state.is_pressed() && !event.repeat && r.cockpit.toggle_walk(&self.sim) {
                        self.keys.clear();
                        self.touches.clear();
                        self.steer_touch = None;
                        self.mouse.reset();
                        r.world.orbit = None;
                        return;
                    }
                    if event.state.is_pressed()
                        && !event.repeat
                        && (r.cockpit.menu() || matches!(key, KeyM | KeyC))
                    {
                        self.keys.clear();
                        self.mouse.suspend_hover();
                        r.cockpit.key(
                            key,
                            &mut self.sim,
                            self.keys.contains(&ShiftLeft) || self.keys.contains(&ShiftRight),
                        );
                        return;
                    }
                    if key == Escape && event.state.is_pressed() && !event.repeat {
                        r.cockpit.save(&self.sim);
                        self.keys.clear();
                        self.mouse.suspend_hover();
                        r.cockpit.key(KeyM, &mut self.sim, false);
                    } else if event.state.is_pressed() {
                        if !event.repeat {
                            r.cockpit.key(
                                key,
                                &mut self.sim,
                                self.keys.contains(&ShiftLeft) || self.keys.contains(&ShiftRight),
                            );
                        }
                        if self.keys.insert(key)
                            && key == KeyV
                            && !event.repeat
                            && self.sim.pilot.docked_station_id.is_none()
                        {
                            self.mouse.reset();
                            r.world.orbit = if r.world.orbit.is_some() {
                                None
                            } else {
                                Some(Default::default())
                            };
                        }
                    } else {
                        self.keys.remove(&key);
                    }
                }
            }
            WindowEvent::RedrawRequested if !self.hidden && !el.exiting() => {
                let size = r.window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                let now = Instant::now();
                let target_dt = if !r.window.has_focus() {
                    1.0 / 16.0 // ~15 FPS when browser window is unfocused
                } else if r.cockpit.menu() && !r.cockpit.entry_active() {
                    1.0 / 32.0 // ~30 FPS while browsing modal menus / Star Map / Handbook
                } else if self.sim.pilot.docked_station_id.is_some()
                    && !r.cockpit.entry_active()
                    && r.cockpit.walk().is_none()
                    && (now - self.last_input).as_secs_f64() > 0.6
                {
                    1.0 / 32.0 // ~30 FPS while sitting idle in the hangar
                } else {
                    1.0 / 63.0 // ~60 FPS cap on 120Hz+ ProMotion displays without dropping 60Hz VSync ticks
                };
                let elapsed = (now - self.last).as_secs_f64();
                if !self.smoke_test && elapsed < target_dt {
                    #[cfg(target_arch = "wasm32")]
                    r.window.request_redraw();
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.next_frame = self.last + std::time::Duration::from_secs_f64(target_dt);
                    }
                    return;
                }
                if elapsed > 2.5 || std::mem::take(&mut self.backgrounded) {
                    r.cockpit.on_resume();
                }
                self.acc += elapsed.min(0.1);
                self.last = now;
                if r.cockpit.menu() {
                    self.keys.clear();
                    self.touches.clear();
                    self.steer_touch = None;
                    self.mouse.suspend_hover();
                }
                let was_walking = r.cockpit.walk().is_some();
                let walking = r.cockpit.ensure_walk_available(&self.sim);
                if r.cockpit.take_walk_exit() || (was_walking && !walking) {
                    self.keys.clear();
                    self.steer_touch = None;
                    self.mouse.reset();
                }
                let held = |key| self.keys.contains(&key);
                let pair = |a, b| (held(a) || held(b)) as u8 as f64;
                let (t_fwd, t_strafe, t_roll, t_boost) = r.cockpit.touch_controls();
                let requested = (pair(ArrowUp, KeyW) - pair(ArrowDown, KeyS) + t_fwd).clamp(-1., 1.);
                let thrust = r.cockpit.resolve_thrust(&self.sim, requested);
                let strafe = (pair(ArrowRight, KeyD) - pair(ArrowLeft, KeyA) + t_strafe).clamp(-1., 1.);
                let roll = (held(KeyE) as u8 as f64 - held(KeyQ) as u8 as f64 + t_roll).clamp(-1., 1.);
                self.sim.set_boost(!walking && (held(ShiftLeft) || held(ShiftRight) || t_boost));
                if !walking && !r.cockpit.menu() && held(KeyX) && self.sim.pilot.docked_station_id.is_none() {
                    r.cockpit.repeat_fire(&mut self.sim);
                }
                let frame_dt = elapsed.clamp(0.001, 0.05);
                if let Some(walk) = r.cockpit.walk_mut() {
                    walk.step(pair(ArrowUp,KeyW)-pair(ArrowDown,KeyS),
                        pair(ArrowRight,KeyD)-pair(ArrowLeft,KeyA), frame_dt);
                }
                let pause_sim = r.cockpit.guide_active();
                if !pause_sim {
                    let substeps = if frame_dt > 0.025 { 2 } else { 1 };
                    let sub_dt = frame_dt / (substeps as f64);
                    let bank_blend = 1. - (-frame_dt * 7.5).exp();
                    if let Some(o) = &mut r.world.orbit {
                        o.bank += (-strafe * 0.22 - o.bank) * bank_blend;
                    }
                    if r.cockpit.flight_steering_blocked() { self.mouse.suspend_hover(); }
                    let (yaw, pitch) = self.mouse.tick();
                    for _ in 0..substeps {
                        if walking || self.sim.pilot.docked_station_id.is_some() {
                            self.sim.set_input(0., 0., 0., 0., 0.);
                        } else {
                            self.sim.set_input(thrust, strafe, yaw, pitch, roll);
                        }
                        self.sim.step(sub_dt);
                    }
                }
                self.acc = 0.;
                let lost = r.cockpit.prepare_ship_loss(&self.sim);
                if lost {
                    self.keys.clear();
                    self.touches.clear();
                    self.steer_touch = None;
                    self.mouse.reset();
                    r.world.orbit = None;
                }
                let muted = r.cockpit.muted() || !r.window.has_focus();
                let tts_muted = muted || lost;
                self.audio.update(
                    &self.sim,
                    muted,
                    r.cockpit.music(),
                    r.cockpit.entry_phase(),
                );
                if let Some((tr_text, en_text)) = r.cockpit.take_tts_ping() {
                    if !tts_muted && r.cockpit.tts() {
                        self.tts
                            .speak_now(tr_text, en_text, r.cockpit.en(), self.sim.time_sec);
                    }
                }
                self.tts
                    .update(&self.sim, tts_muted, r.cockpit.tts(), r.cockpit.en());
                r.cockpit
                    .record_local_hails(&self.sim.pilot.system_id, self.tts.drain_recorded_hails());
                if tts_muted || !r.cockpit.tts() {
                    r.cockpit.clear_incoming_voice();
                } else if self.tts.active_comms(self.sim.time_sec).is_none() {
                    if let Some((role, speaker, tr_txt, en_txt)) = r.cockpit.take_incoming_voice() {
                        let en = r.cockpit.en();
                        let text = if en && !en_txt.is_empty() {
                            en_txt
                        } else if !tr_txt.is_empty() {
                            tr_txt
                        } else {
                            en_txt
                        };
                        self.tts
                            .speak_external(role, speaker, text, en, self.sim.time_sec);
                    }
                }
                r.cockpit
                    .set_active_comms(self.tts.active_comms(self.sim.time_sec));
                match r.draw(&mut self.sim, self.mouse.hover()) {
                    Ok(()) if self.smoke_test => {
                        eprintln!("First frame presented");
                        el.exit();
                    }
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => r.resize(),
                    Ok(()) => {
                        self.tts.finish_dock_announcement(
                            &self.sim,
                            r.cockpit.entry_active(),
                            !muted && r.cockpit.tts(),
                            r.cockpit.en(),
                        );
                        #[cfg(target_arch = "wasm32")]
                        r.window.request_redraw();
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            self.next_frame = now + std::time::Duration::from_secs_f64(target_dt);
                        }
                    }
                    Err(wgpu::SurfaceError::Timeout) => r.window.request_redraw(),
                    Err(err) => panic!("{err}"),
                }
            }
            _ => {}
        }
    }
    fn user_event(&mut self, _el: &ActiveEventLoop, _: ()) {
        if (Instant::now() - self.last).as_secs_f64() >= 2.2 {
            self.background_step();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn new_events(&mut self, el: &ActiveEventLoop, cause: winit::event::StartCause) {
        if matches!(cause, winit::event::StartCause::ResumeTimeReached { .. })
            && !self.hidden
            && !el.exiting()
        {
            if let Some(r) = &self.renderer {
                r.window.request_redraw();
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let hidden = self.hidden
            || self
                .renderer
                .as_ref()
                .is_some_and(|r| r.window.is_minimized() == Some(true));
        if hidden {
            el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                Instant::now() + std::time::Duration::from_secs(2),
            ));
            self.background_step();
        } else if let Some(r) = &self.renderer {
            if Instant::now() >= self.next_frame {
                r.window.request_redraw();
                el.set_control_flow(winit::event_loop::ControlFlow::Wait);
            } else {
                el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(self.next_frame));
            }
        } else {
            el.set_control_flow(winit::event_loop::ControlFlow::Wait);
        }
    }
}
fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        // WASM traps otherwise surface as only "RuntimeError: unreachable".
        // Keep the original panic (including the Rust location) in DevTools.
        std::panic::set_hook(Box::new(|panic| {
            web_sys::console::error_1(&format!("[Warpbound] Rust panic: {panic}").into());
        }));
        web_startup_stage("wasm-main");
    }
    let mut app = App {
        audio: Default::default(),
        tts: Default::default(),
        renderer: None,
        sim: Simulation::new(),
        keys: HashSet::new(),
        mouse: Default::default(),
        steer_touch: None,
        touches: HashMap::new(),
        last: Instant::now(),
        last_input: Instant::now(),
        #[cfg(not(target_arch = "wasm32"))]
        next_frame: Instant::now(),
        acc: 0.,
        hidden: false,
        backgrounded: false,
        smoke_test: !cfg!(target_arch = "wasm32") && std::env::args().any(|a| a == "--smoke-test"),
    };
    let event_loop = EventLoop::<()>::with_user_event().build().unwrap();
    #[cfg(target_arch = "wasm32")]
    let proxy = event_loop.create_proxy();
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.run_app(&mut app).unwrap();
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        use wasm_bindgen::{closure::Closure, JsCast};
        use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};
        web_startup_stage("window");
        let win = web_sys::window().unwrap();
        let doc = win.document().unwrap();
        let canvas = doc.get_element_by_id("game").unwrap().dyn_into().unwrap();
        #[allow(deprecated)]
        let window = event_loop
            .create_window(Window::default_attributes().with_canvas(Some(canvas)))
            .unwrap();
        app.renderer = Some(Renderer::new(Arc::new(window), app.sim.stars.len()).await);
        app.last = Instant::now();
        app.last_input = app.last;
        let interval_cb = Closure::<dyn FnMut()>::new(move || {
            let _ = proxy.send_event(());
        });
        let _ = win.set_interval_with_callback_and_timeout_and_arguments_0(
            interval_cb.as_ref().unchecked_ref(),
            3000,
        );
        interval_cb.forget();
        // Leave the loading overlay in place until Renderer::draw actually
        // presents a frame. A configured surface alone is not a running game.
        web_startup_stage("first-frame");
        event_loop.spawn_app(app);
    });
}
