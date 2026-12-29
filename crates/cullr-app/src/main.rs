//! Cullr's native window and application entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui_wgpu::WgpuSetupCreateNew;
use egui::{CentralPanel, Color32, Frame, ViewportBuilder};
use tracing_subscriber::EnvFilter;

struct Cullr;

impl eframe::App for Cullr {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(0x12, 0x12, 0x12)))
            .show(ctx, |_| {});
    }
}

fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::builder()
        .with_env_var("CULLR_LOG")
        .with_default_directive(tracing::level_filters::LevelFilter::INFO.into())
        .from_env_lossy();
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    options.wgpu_options.wgpu_setup = WgpuSetupCreateNew {
        instance_descriptor: wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        },
        power_preference: wgpu::PowerPreference::LowPower,
        ..Default::default()
    }
    .into();

    tracing::info!("starting Cullr");
    eframe::run_native("Cullr", options, Box::new(|_| Ok(Box::new(Cullr))))
        .map_err(|error| anyhow::anyhow!("{error}"))
}
