//! The UI layer of the Windows player (X1-windows-ui, REQ-XPL-035): egui drawn with wgpu into
//! the DirectComposition visual above the video ([`Player::ui_visual`]), premultiplied alpha.
//! The screen is the one of Linux ([`ui::Player`]) over [`mfmedia::Remote`]: control bar, menus,
//! keys, subtitles. This module only draws it and carries its window input and commands.
//!
//! Hard limits (REQ-XPL-032): the swap chain here holds what egui draws, nothing else. It has
//! no access to the video layer under it.

use super::mfmedia;
use super::mfplay::Player;
use crate::ui::{self, PlayerState};
use anyhow::{anyhow, Context as _, Result};
use eframe::egui::{self, Event, ViewportCommand, ViewportId, ViewportInfo};
use eframe::egui_wgpu::{self, wgpu};
use std::time::{Duration, Instant};

pub struct Overlay {
    ctx: egui::Context,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: egui_wgpu::Renderer,
    config: wgpu::SurfaceConfiguration,
    /// Input not given to egui yet.
    events: Vec<Event>,
    start: Instant,
    /// The next pass, when egui asked for one.
    due: Instant,
    /// UI frames presented. A screenshot does not show a protected picture, so this count in
    /// the log is the sign that the layer draws.
    presented: u64,
}

/// wgpu's futures on native are ready or block inside the poll: no executor is needed.
fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

impl Overlay {
    pub(super) fn new(player: &Player) -> Result<Overlay> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        // SAFETY: the visual of the player's composition tree; the surface takes its own
        // reference, and the player outlives the overlay (`mfbrowse` drops the overlay first).
        let surface = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CompositionVisual(player.ui_visual())) }.context("UI surface")?;
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).context("UI adapter")?;
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).context("UI device")?;
        let caps = surface.get_capabilities(&adapter);
        let format = egui_wgpu::preferred_framebuffer_format(&caps.formats).map_err(|e| anyhow!("UI surface format: {e}"))?;
        if !caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
            return Err(anyhow!("UI surface without premultiplied alpha"));
        }
        let (w, h) = player.client_size();
        let mut config = surface.get_default_config(&adapter, w, h).context("UI surface configuration")?;
        config.format = format;
        config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        player.commit()?;
        let renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        let ctx = egui::Context::default();
        crate::subs_render::install_fonts(&ctx);
        eprintln!("[mfplay] UI layer {w}x{h} format={format:?} alpha=premultiplied");
        Ok(Overlay { ctx, surface, device, queue, renderer, config, events: Vec::new(), start: Instant::now(), due: Instant::now(), presented: 0 })
    }

    pub(super) fn presented(&self) -> u64 {
        self.presented
    }

    pub fn ctx(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// An input event from outside the window (a key of the browse window).
    pub fn push(&mut self, e: Event) {
        self.events.push(e);
    }

    /// 1 round: take the window input; when there is some or a pass is due, run the screen,
    /// draw it, and do what it asked of the window. `clear`: no picture under this layer yet,
    /// so it paints black itself.
    pub(super) fn frame(&mut self, player: &mut Player, screen: &mut ui::Player, clear: bool) -> Result<PlayerState> {
        let ppp = player.pixels_per_point();
        self.events.extend(player.input().into_iter().filter_map(|m| mfmedia::event(m, ppp)));
        // Minimized: no client area. The screen still runs, at its last size, so the keys of the
        // browse window act at once; nothing is presented.
        let (mut w, mut h) = player.client_size();
        let minimized = w == 0 || h == 0;
        if minimized {
            (w, h) = (self.config.width, self.config.height);
        }
        let resized = (w, h) != (self.config.width, self.config.height);
        let now = Instant::now();
        if self.events.is_empty() && !resized && now < self.due {
            return Ok(PlayerState::Running);
        }
        if resized {
            (self.config.width, self.config.height) = (w, h);
            self.surface.configure(&self.device, &self.config);
            player.commit()?;
        }

        let size = egui::vec2(w as f32, h as f32) / ppp;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let focused = player.is_focused();
        let info = ViewportInfo {
            native_pixels_per_point: Some(ppp),
            inner_rect: Some(rect),
            fullscreen: Some(player.is_fullscreen()),
            maximized: Some(player.is_maximized()),
            focused: Some(focused),
            ..Default::default()
        };
        let mut raw = egui::RawInput {
            screen_rect: Some(rect),
            time: Some(self.start.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused,
            ..Default::default()
        };
        raw.viewports.insert(ViewportId::ROOT, info);
        screen.raw_input(&mut raw);
        let mut state = PlayerState::Running;
        let out = self.ctx.run_ui(raw, |ui| state = screen.update_over(ui));

        player.set_cursor(out.platform_output.cursor_icon);
        let viewport = out.viewport_output.get(&ViewportId::ROOT);
        let wait = viewport.map_or(Duration::from_secs(1), |v| v.repaint_delay);
        self.due = now + wait.min(Duration::from_secs(1));
        for c in viewport.map(|v| v.commands.as_slice()).unwrap_or_default() {
            match c {
                ViewportCommand::Fullscreen(on) => player.set_fullscreen(*on),
                ViewportCommand::Close => player.close_window(),
                ViewportCommand::StartDrag => {
                    player.drag_window();
                    // The system took the button: its release does not come here.
                    self.events.push(Event::PointerGone);
                }
                _ => {}
            }
        }

        for (id, delta) in &out.textures_delta.set {
            for d in delta {
                self.renderer.update_texture(&self.device, &self.queue, *id, d);
            }
        }
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let frame = match (!minimized).then(|| self.surface.get_current_texture()) {
            Some(wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t)) => Some(t),
            Some(wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost) => {
                self.surface.configure(&self.device, &self.config);
                player.commit()?;
                self.due = now;
                None
            }
            _ => None,
        };
        if let Some(frame) = frame {
            let view = frame.texture.create_view(&Default::default());
            let screen_desc = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: out.pixels_per_point };
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let extra = self.renderer.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen_desc);
            {
                let black = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: if clear { 1.0 } else { 0.0 } };
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui layer"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(black), store: wgpu::StoreOp::Store },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                self.renderer.render(&mut pass.forget_lifetime(), &jobs, &screen_desc);
            }
            self.queue.submit(extra.into_iter().chain([encoder.finish()]));
            self.queue.present(frame);
            self.presented += 1;
        }
        for id in &out.textures_delta.free {
            self.renderer.free_texture(id);
        }
        Ok(state)
    }
}
