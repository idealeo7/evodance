mod app;
mod audio;
mod library;
mod lyrics;
mod model;
mod online;
mod storage;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Echo Music")
            .with_inner_size([1260.0, 820.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Echo Music",
        options,
        Box::new(|creation_context| Ok(Box::new(app::EchoApp::new(creation_context)))),
    )
}
