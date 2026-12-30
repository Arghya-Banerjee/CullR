//! Native viewport, renderer and fonts.

use cullr_core::WindowConfig;
use eframe::egui_wgpu::WgpuSetupCreateNew;
use egui::{Context, FontData, FontDefinitions, FontFamily, ViewportBuilder, pos2};

pub(crate) fn options(window: &WindowConfig, icon: Option<egui::IconData>) -> eframe::NativeOptions {
    let mut builder = ViewportBuilder::default()
        .with_decorations(false)
        .with_min_inner_size([960.0, 600.0])
        .with_inner_size([
            f32::from(window.width.max(960)),
            f32::from(window.height.max(600)),
        ])
        .with_maximized(window.maximized)
        .with_drag_and_drop(true);
    if let Some(icon) = icon {
        builder = builder.with_icon(icon);
    }
    let saved_position = (window.x, window.y) != (0, 0);
    if saved_position {
        builder = builder.with_position(pos2(window.x as f32, window.y as f32));
    }
    let mut options = eframe::NativeOptions {
        viewport: builder,
        renderer: eframe::Renderer::Wgpu,
        centered: !saved_position,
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
    options
}

pub(crate) fn read_fonts() -> Vec<(&'static str, Vec<u8>)> {
    let Some(root) = std::env::var_os("WINDIR").map(std::path::PathBuf::from) else {
        return Vec::new();
    };
    [
        ("Segoe UI", "segoeui.ttf"),
        ("Segoe UI Symbol", "seguisym.ttf"),
    ]
    .into_iter()
    .filter_map(|(name, file)| {
        std::fs::read(root.join("Fonts").join(file))
            .ok()
            .map(|data| (name, data))
    })
    .collect()
}

pub(crate) fn apply(ctx: &Context, fonts: Vec<(&'static str, Vec<u8>)>) {
    if !fonts.is_empty() {
        let mut definitions = FontDefinitions::default();
        for (index, (name, bytes)) in fonts.into_iter().enumerate() {
            definitions
                .font_data
                .insert(name.to_owned(), FontData::from_owned(bytes).into());
            definitions
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(index, name.to_owned());
        }
        ctx.set_fonts(definitions);
    }
    crate::theme::apply(ctx);
}
