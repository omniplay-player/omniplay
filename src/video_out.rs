//! wgpu YUV (I420) textures + BT.709 limited-range shader, aspect-fit (G3). Owner: task G3-VIDEO.
//!
//! Three R8 textures (Y full size, U and V half size) are uploaded with `queue.write_texture`
//! and drawn through an `egui_wgpu` paint callback, under the rest of the egui UI.
//! Decoded pictures stay in process memory and GPU memory only.

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};

const SHADER: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

// One triangle that covers the viewport (egui sets the viewport to the callback rect).
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    o.uv = uv;
    return o;
}

@group(0) @binding(0) var ty: texture_2d<f32>;
@group(0) @binding(1) var tu: texture_2d<f32>;
@group(0) @binding(2) var tv: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

// BT.709, limited range: Y 16-235, Cb/Cr 16-240.
@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let y = (textureSample(ty, samp, in.uv).r - 16.0 / 255.0) * (255.0 / 219.0);
    let u = (textureSample(tu, samp, in.uv).r - 128.0 / 255.0) * (255.0 / 224.0);
    let v = (textureSample(tv, samp, in.uv).r - 128.0 / 255.0) * (255.0 / 224.0);
    var rgb = clamp(
        vec3<f32>(y + 1.5748 * v, y - 0.1873 * u - 0.4681 * v, y + 1.8556 * u),
        vec3<f32>(0.0), vec3<f32>(1.0));
    LINEARIZE
    return vec4<f32>(rgb, 1.0);
}
"#;

/// sRGB decode, used only when the surface format is an sRGB format (the GPU encodes again on write).
const SRGB_TO_LINEAR: &str =
    "rgb = select(pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)), rgb / 12.92, rgb <= vec3<f32>(0.04045));";

/// GPU objects shared with the paint callback (stored in egui_wgpu's callback resources).
struct Gpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    bind_group: Option<wgpu::BindGroup>,
}

struct Planes {
    width: u32,
    height: u32,
    tex: [wgpu::Texture; 3],
}

/// Video layer. Call `upload` for each new picture and `paint` each UI pass.
pub struct VideoOut {
    planes: Option<Planes>,
    /// Size of a picture another layer draws (`outside`, X1-windows-ui).
    outside: Option<(u32, u32)>,
    /// Display size of the title (`set_display`). None: the picture's own size.
    display: Option<(u32, u32)>,
}

impl VideoOut {
    pub fn new(rs: &egui_wgpu::RenderState) -> Self {
        let device = &rs.device;
        let src = SHADER.replace("LINEARIZE", if rs.target_format.is_srgb() { SRGB_TO_LINEAR } else { "" });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("yuv"),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("yuv"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("yuv"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("yuv"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: rs.target_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("yuv"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        rs.renderer.write().callback_resources.insert(Gpu { pipeline, layout, sampler, bind_group: None });
        Self { planes: None, outside: None, display: None }
    }

    /// Upload one packed I420 picture (Y, then U, then V; no padding).
    pub fn upload(&mut self, rs: &egui_wgpu::RenderState, width: u32, height: u32, data: &[u8]) {
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let (ys, cs) = ((width * height) as usize, (cw * ch) as usize);
        if data.len() < ys + 2 * cs {
            return;
        }
        if !self.planes.as_ref().is_some_and(|p| p.width == width && p.height == height) {
            self.planes = Some(self.create_planes(rs, width, height));
        }
        let p = self.planes.as_ref().unwrap();
        let sizes = [(width, height, 0, ys), (cw, ch, ys, cs), (cw, ch, ys + cs, cs)];
        for (tex, (w, h, off, len)) in p.tex.iter().zip(sizes) {
            rs.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &data[off..off + len],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
    }

    fn create_planes(&self, rs: &egui_wgpu::RenderState, width: u32, height: u32) -> Planes {
        let mk = |w, h| {
            rs.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("yuv-plane"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let tex = [mk(width, height), mk(cw, ch), mk(cw, ch)];
        let views: Vec<_> = tex.iter().map(|t| t.create_view(&Default::default())).collect();
        let mut renderer = rs.renderer.write();
        let gpu: &mut Gpu = renderer.callback_resources.get_mut().expect("VideoOut::new not called");
        let bind_group = rs.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("yuv"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
            ],
        });
        gpu.bind_group = Some(bind_group);
        Planes { width, height, tex }
    }

    /// Display size of the title: the size of its main video file (`engine::View::display_size`).
    /// Every picture is drawn in the rectangle of this size, also a picture of another size
    /// (the low-resolution file of the first fragment after a seek, DEF-SEEK-SHRINK): it is
    /// stretched to the same rectangle. None: each picture is drawn at its own size.
    ///
    /// This assumes square pixels in the main file. A main file with non-square pixels
    /// would need the pixel aspect ratio (`pasp` or the SPS VUI), which is not read.
    pub fn set_display(&mut self, size: Option<(u32, u32)>) {
        self.display = size.filter(|(w, h)| *w > 0 && *h > 0);
    }

    /// Pixel size of the current picture. None before the first picture.
    pub fn tex_size(&self) -> Option<(u32, u32)> {
        self.outside.or_else(|| self.planes.as_ref().map(|p| (p.width, p.height)))
    }

    /// A video layer that draws nothing: another layer under the UI shows the picture
    /// (protected playback of Windows). Only its size is known (`set_outside`), for the
    /// subtitle rectangle.
    pub fn outside() -> Self {
        VideoOut { planes: None, outside: None, display: None }
    }

    pub fn set_outside(&mut self, width: u32, height: u32) {
        self.outside = (width > 0 && height > 0).then_some((width, height));
    }

    /// Where the current picture is drawn inside `area` (aspect-fit, centred).
    /// None before the first picture. Subtitles use the same rectangle.
    pub fn video_rect(&self, area: egui::Rect) -> Option<egui::Rect> {
        self.tex_size().map(|tex| picture_rect(area, self.display, tex))
    }

    /// Draw the current picture aspect-fit inside `ui.max_rect()`. The rest stays the clear
    /// color (set it to black in the app).
    pub fn paint(&self, ui: &egui::Ui) {
        if self.planes.is_none() {
            return;
        }
        let Some(rect) = self.video_rect(ui.max_rect()) else { return };
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, Draw));
    }
}

/// The largest `width`:`height` rectangle that fits in `area`, centred (REQ-PLAY-042).
pub fn fit_rect(area: egui::Rect, width: u32, height: u32) -> egui::Rect {
    if width == 0 || height == 0 {
        return egui::Rect::from_center_size(area.center(), egui::Vec2::ZERO);
    }
    let scale = (area.width() / width as f32).min(area.height() / height as f32);
    egui::Rect::from_center_size(area.center(), egui::vec2(width as f32 * scale, height as f32 * scale))
}

/// The rectangle of a `tex` picture in `area`: aspect-fit at the `display` size when it is
/// set (a picture of another size is stretched into it), else at the picture's size.
fn picture_rect(area: egui::Rect, display: Option<(u32, u32)>, tex: (u32, u32)) -> egui::Rect {
    let (w, h) = display.unwrap_or(tex);
    fit_rect(area, w, h)
}

struct Draw;

impl egui_wgpu::CallbackTrait for Draw {
    fn paint(&self, _info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let Some(gpu) = res.get::<Gpu>() else { return };
        let Some(bg) = &gpu.bind_group else { return };
        rp.set_pipeline(&gpu.pipeline);
        rp.set_bind_group(0, bg, &[]);
        rp.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_rect_letterbox_and_pillarbox() {
        let wide = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0));
        let r = fit_rect(wide, 1920, 818);
        assert_eq!(r.width(), 1280.0);
        assert!((r.height() - 1280.0 * 818.0 / 1920.0).abs() < 0.01);
        assert_eq!(r.center(), wide.center());
        let tall = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 800.0));
        let r = fit_rect(tall, 1920, 1080);
        assert_eq!(r.width(), 400.0);
        assert_eq!(fit_rect(wide, 0, 0).width(), 0.0);
    }

    /// DEF-SEEK-SHRINK: the 720x480 picture after a seek is drawn in the 16:9 rectangle of
    /// the 1920x1080 main file, not at 3:2.
    #[test]
    fn picture_rect_uses_the_display_size() {
        for area in [
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1022.0)),
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0)),
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)),
        ] {
            let main = picture_rect(area, Some((1920, 1080)), (1920, 1080));
            let low = picture_rect(area, Some((1920, 1080)), (720, 480));
            assert_eq!(low, main);
            let ratio = low.width() / low.height();
            assert!((ratio / (16.0 / 9.0) - 1.0).abs() <= 0.005, "ratio {ratio}");
            // Without a display size: as before, the picture's own size.
            assert_eq!(picture_rect(area, None, (720, 480)), fit_rect(area, 720, 480));
            assert_eq!(picture_rect(area, None, (1920, 1080)), fit_rect(area, 1920, 1080));
        }
    }
}
