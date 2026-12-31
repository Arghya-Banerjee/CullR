//! Native viewport, renderer and fonts.

use cullr_core::WindowConfig;
use eframe::egui_wgpu::WgpuSetupCreateNew;
use egui::{Context, FontData, FontDefinitions, FontFamily, ViewportBuilder, pos2};

pub(crate) fn options(
    window: &WindowConfig,
    icon: Option<egui::IconData>,
) -> eframe::NativeOptions {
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
    #[cfg(windows)]
    {
        let root = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
            .join("Fonts");
        let regular = std::fs::read(root.join("segoeui.ttf")).ok();
        let semibold = std::fs::read(root.join("seguisb.ttf"))
            .or_else(|_| std::fs::read(root.join("segoeuib.ttf")))
            .ok();
        let symbols = std::fs::read(root.join("seguisym.ttf")).ok();
        [
            ("Segoe UI", regular),
            ("Segoe UI Semibold", semibold),
            ("Segoe UI Symbol", symbols),
        ]
        .into_iter()
        .filter_map(|(name, data)| data.map(|data| (name, data)))
        .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn apply(ctx: &Context, fonts: Vec<(&'static str, Vec<u8>)>) {
    let mut definitions = FontDefinitions::default();
    let mut medium = None;
    for (name, bytes) in fonts {
        definitions
            .font_data
            .insert(name.to_owned(), FontData::from_owned(bytes).into());
        if name == "Segoe UI Semibold" {
            medium = Some(name.to_owned());
        } else {
            let family = definitions
                .families
                .entry(FontFamily::Proportional)
                .or_default();
            if name == "Segoe UI" {
                family.insert(0, name.to_owned());
            } else {
                family.push(name.to_owned());
            }
        }
    }
    let mut fallback = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(medium) = medium {
        fallback.insert(0, medium);
    }
    definitions
        .families
        .insert(crate::theme::semibold_family(), fallback);
    ctx.set_fonts(definitions);
    crate::theme::apply(ctx);
}
