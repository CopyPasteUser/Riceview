use riceview::{
    config::Settings,
    ui::{RiceviewApp, app_icon},
};
use std::{env, path::PathBuf, process::ExitCode};

const HELP: &str = "RiceView — a lightweight riceable image viewer

USAGE
  riceview [FILE]
  riceview --help | --version

RICEBOWL
  Export RICEBOWL_RICE=<windows10|luna|macos> to pick a skin. Without it the
  skin follows the active RiceBowl rice. RICEBOWL_COLOR_SCHEME=prefer-dark turns
  on the dark appearance while it is set to Automatic.
  Settings: ~/.config/riceview/config.toml
";

fn main() -> ExitCode {
    let started_at = std::time::Instant::now();
    let bench = env::var_os("RICEVIEW_BENCH_FIRST_FRAME").is_some_and(|v| v == "1");
    let mut file = None;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!("RiceView {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other if other.starts_with("--") => {
                eprintln!("riceview: unknown option {other}");
                return ExitCode::FAILURE;
            }
            path => {
                if file.is_none() {
                    file = Some(PathBuf::from(path));
                }
            }
        }
    }
    let settings = Settings::load();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("RiceView")
        .with_inner_size([1000.0, 700.0])
        .with_min_inner_size([480.0, 340.0])
        // Matches riceview.desktop, so docks and taskbars find the icon.
        .with_app_id("riceview");
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "RiceView",
        options,
        Box::new(move |cc| {
            let mut app = RiceviewApp::new(&cc.egui_ctx, settings, file);
            if bench {
                app.enable_first_frame_bench(started_at);
            }
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("riceview: GUI startup failed: {error}");
            ExitCode::FAILURE
        }
    }
}
