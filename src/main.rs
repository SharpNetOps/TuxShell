#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use std::time::Instant;

mod art;
mod config;
mod host;
mod session;
mod ssh;
mod store;
mod terminal;
mod ui;
mod vault;

struct Application {
    started: Instant,
    gui: host::Result<ui::TuxShell>,
}

impl eframe::App for Application {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        match &mut self.gui {
            Ok(gui) => gui.draw(ctx, self.started.elapsed().as_secs_f32()),
            Err(error) => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(config::CANVAS))
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(ui.available_height() * 0.38);
                            ui.heading("TuxShell startup failed");
                            ui.add_space(12.);
                            ui.label(*error);
                            ui.add_space(16.);
                            if ui.button("Close").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
            }
        }
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(config::APPLICATION_TITLE)
            .with_app_id("tuxshell")
            .with_inner_size([config::STARTING_WIDTH, config::STARTING_HEIGHT])
            .with_min_inner_size([config::MINIMUM_WIDTH, config::MINIMUM_HEIGHT])
            .with_icon(art::icon()),
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        config::APPLICATION_TITLE,
        opts,
        Box::new(|cc| {
            let gui = store::Store::open().and_then(|store| ui::TuxShell::new(&cc.egui_ctx, store));
            Ok(Box::new(Application {
                started: Instant::now(),
                gui,
            }))
        }),
    )
}
