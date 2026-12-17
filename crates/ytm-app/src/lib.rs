pub mod bridge;
pub mod fonts;
pub mod icons;
pub mod shader;
pub mod state;
pub mod ui;

#[cfg(not(target_os = "android"))]
use bridge::DesktopBridge;
use bridge::PlatformBridge;
use shader::{KawarpGpuResources, SharedBackdropTexture};
use state::AppController;
use std::sync::Arc;
use ui::shell::draw_app_frame;
use ytm_core::backdrop::KawarpUniforms;

pub struct YtmEguiApp {
    ctrl: AppController,
}

impl YtmEguiApp {
    pub fn new(cc: &eframe::CreationContext<'_>, bridge: Arc<dyn PlatformBridge>) -> Self {
        let now = cc.egui_ctx.input(|i| i.time);
        let ctrl = AppController::new(bridge, now);
        ctrl.ev_tx.set_ctx(&cc.egui_ctx);

        if let Some(ref wgpu_state) = cc.wgpu_render_state {
            let def = KawarpUniforms::default();
            let res = KawarpGpuResources::new(
                &wgpu_state.device,
                &wgpu_state.queue,
                wgpu_state.target_format,
                [def.color1, def.color2, def.color3, def.color4],
            );
            wgpu_state.renderer.write().callback_resources.insert(res);
        }

        fonts::install_fonts(&cc.egui_ctx, ctrl.settings.font_name.as_deref());
        Self { ctrl }
    }
}

impl eframe::App for YtmEguiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        draw_app_frame(&mut self.ctrl, ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.05, 0.05, 0.06, 1.0]
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
    let icon_rgba = image::load_from_memory(icons::ICON_APP_512_PNG)
        .ok()
        .map(|im| im.to_rgba8());
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([420.0, 620.0])
        .with_title("ytm-rs");
    if let Some(rgba) = icon_rgba {
        let (w, h) = rgba.dimensions();
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba: rgba.into_raw(),
            width: w,
            height: h,
        }));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let bridge: Arc<dyn PlatformBridge> = Arc::new(DesktopBridge::new());
    eframe::run_native(
        "ytm-rs",
        options,
        Box::new(move |cc| Ok(Box::new(YtmEguiApp::new(cc, bridge)))),
    )
}

#[cfg(target_os = "android")]
pub fn run_android(
    android_app: android_activity::AndroidApp,
    bridge: Arc<dyn PlatformBridge>,
) -> eframe::Result<()> {
    let data_dir = bridge.data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let persist_file = data_dir.join("eframe_app.ron");
    let mut options = eframe::NativeOptions {
        android_app: Some(android_app),
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        persistence_path: Some(persist_file),
        ..Default::default()
    };
    if let egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = options.wgpu_options.wgpu_setup {
        // Use GLES on Android to avoid Vulkan WSI probing touching ANativeWindow before EGL connects
        create_new.instance_descriptor.backends = wgpu::Backends::GL;
    }
    eframe::run_native(
        "ytm-rs",
        options,
        Box::new(move |cc| Ok(Box::new(YtmEguiApp::new(cc, bridge)))),
    )
}

pub fn _touch_shared_backdrop(_b: &SharedBackdropTexture) {}
