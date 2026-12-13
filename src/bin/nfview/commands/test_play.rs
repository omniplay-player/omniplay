//! test-play [secs]: Sintel 1080p video + English audio, video synced to the audio clock.
//! Env: NFVIEW_NO_AUDIO=1 (monotonic clock), NFVIEW_INJECT_DECODE_ERR=<fragment no.,...>.

use anyhow::{anyhow, bail, Result};
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use nfplay::engine::{Engine, Options, View};
use nfplay::video_out::VideoOut;
use std::sync::Arc;

/// Noto Sans CJK collection; face 3 is Traditional Chinese.
const CJK_FONTS: &[&str] = &[
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
];
const CJK_TC_INDEX: u32 = 3;

pub fn run(args: &[String]) -> Result<()> {
    let secs: f64 = args.first().map(|s| s.parse()).transpose()?.unwrap_or(60.0);
    let inject = match std::env::var("NFVIEW_INJECT_DECODE_ERR") {
        Ok(v) => v.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse()).collect::<Result<Vec<u32>, _>>()?,
        Err(_) => Vec::new(),
    };
    if !inject.is_empty() {
        eprintln!("[test-play] injecting decode errors at video fragments {inject:?}");
    }
    let no_audio = std::env::var("NFVIEW_NO_AUDIO").is_ok_and(|v| v == "1");
    let (engine, view) = Engine::start(Options { limit_secs: secs, no_audio, inject_decode_err: inject })?;

    // Low power GPU: the CDM decodes on the CPU, the GPU only converts colour (G3-VIDEO: -17 MiB).
    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut wgpu_options.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("nfview test-play").with_inner_size([1280.0, 720.0]),
        wgpu_options,
        ..Default::default()
    };
    let mut view = Some(view);
    let res = eframe::run_native(
        "nfview",
        opts,
        Box::new(|cc| {
            let rs = cc.wgpu_render_state.as_ref().ok_or_else(|| anyhow!("wgpu backend not available"))?;
            let ai = rs.adapter.get_info();
            eprintln!("[test-play] GPU: {} ({:?}, {:?})", ai.name, ai.device_type, ai.backend);
            let view = view.take().expect("app created once");
            let ctx = cc.egui_ctx.clone();
            view.set_waker(move || ctx.request_repaint());
            Ok(Box::new(App { view, video: VideoOut::new(rs), font_loaded: false }))
        }),
    );
    drop(view);
    // Stop the engine and wait until the CDM thread has dropped the Cdm before main
    // returns (DEF-EXIT-SEGV). Runs on every path: end, window closed, error.
    let report = engine.finish();
    print!("{report}");
    res.map_err(|e| anyhow!("eframe: {e}"))?;
    if let Some(e) = report.error {
        bail!("playback stopped: {e}");
    }
    Ok(())
}

struct App {
    view: View,
    video: VideoOut,
    font_loaded: bool,
}

/// Load a CJK font for the error message. Only on error: the font costs ~20 MiB.
fn load_cjk_font(ctx: &egui::Context) {
    for p in CJK_FONTS {
        if let Ok(bytes) = std::fs::read(p) {
            let mut fd = egui::FontData::from_owned(bytes);
            fd.index = CJK_TC_INDEX;
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("cjk".into(), Arc::new(fd));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().push("cjk".into());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
    eprintln!("[test-play] warning: no Noto Sans CJK font found; the message may not render");
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t = self.view.tick();
        if let (Some(f), Some(rs)) = (&t.frame, frame.wgpu_render_state()) {
            self.video.upload(rs, f.width, f.height, &f.data);
        }
        self.video.paint(ui);
        if let Some(msg) = self.view.error() {
            // Stopped on an error: keep the window open with the message (REQ-PLAY-083).
            if !self.font_loaded {
                self.font_loaded = true;
                load_cjk_font(&ctx);
                ctx.request_repaint();
            }
            let area = ui.max_rect();
            let galley = ui.painter().layout(msg, egui::FontId::proportional(22.0), egui::Color32::WHITE, area.width() * 0.8);
            let rect = egui::Rect::from_center_size(area.center(), galley.size() + egui::vec2(32.0, 24.0));
            ui.painter().rect_filled(rect, 8.0, egui::Color32::from_black_alpha(200));
            ui.painter().galley(rect.min + egui::vec2(16.0, 12.0), galley, egui::Color32::WHITE);
            return;
        }
        match t.wait {
            Some(d) => ctx.request_repaint_after(d),
            None => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}
