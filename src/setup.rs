#![windows_subsystem = "windows"]
#![allow(dead_code, unused_imports)]
mod art;
mod windows_setup;
use art::*;
use eframe::egui::{self, vec2};
struct Setup {
    logo: egui::TextureHandle,
    error: String,
}
impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(29)).show(ctx,|ui|{
 ui.vertical_centered(|ui|{
 picture(ui,self.logo.id(),104.);
 ui.label(title("Install ZenMC",27.));
 ui.label(sub("Minecraft server manager for Windows x64"));
 ui.add_space(10.);
 if self.error.is_empty(){ui.label(sub("Installs for your Windows account and adds a Start menu shortcut. ZenMC opens automatically after setup."));}
 else{ui.colored_label(RED,&self.error);}
 ui.add_space(10.);
 if button(ui,"Install and open ZenMC",true){
 match windows_setup::install(include_bytes!(env!("ZENMC_EXE"))){Ok(())=>ctx.send_viewport_cmd(egui::ViewportCommand::Close),Err(e)=>self.error=format!("{e:#}")}
 }
 });
 });
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "ZenMC Setup",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("ZenMC Setup")
                .with_inner_size(vec2(466., 395.))
                .with_min_inner_size(vec2(440., 390.))
                .with_icon(icon()),
            ..Default::default()
        },
        Box::new(|cc| {
            theme(&cc.egui_ctx);
            Ok(Box::new(Setup {
                logo: logo(&cc.egui_ctx),
                error: String::new(),
            }))
        }),
    )
}
