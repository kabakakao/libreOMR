// The console subsystem makes Windows shells wait and collect the exit code.
// The embedded manifest suppresses automatic console allocation on Windows 11 24H2+.
#![cfg_attr(target_os = "windows", windows_subsystem = "console")]

mod app;
mod icon;
mod preview;
#[cfg(feature = "ui-screenshot")]
mod screenshot;
mod settings;
mod startup;
mod theme;

fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(target_os = "windows")]
    if !args.is_empty() {
        startup::attach_parent_console();
    }
    let options = match libreomr::cli::parse(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("libreOMR: {error}\nUse --help for usage.");
            return std::process::ExitCode::from(2);
        }
    };
    if options.help {
        print!("{}", libreomr::cli::HELP);
        return std::process::ExitCode::SUCCESS;
    }
    if options.cli {
        // Keep the default stderr panic hook: a headless failure must never open a dialog.
        return match std::panic::catch_unwind(|| {
            libreomr::cli::run(
                &options,
                &mut std::io::stdout().lock(),
                libreomr::cli::ProgressMode::for_stdout(),
            )
        }) {
            Ok(Ok(())) => std::process::ExitCode::SUCCESS,
            Ok(Err(error)) => {
                eprintln!("libreOMR: {error}");
                std::process::ExitCode::FAILURE
            }
            Err(_) => std::process::ExitCode::FAILURE,
        };
    }
    #[cfg(target_os = "windows")]
    startup::detach_private_console();
    settings::Settings::load().apply_language();
    startup::install_panic_hook();
    let input = match options
        .input
        .map(|path| libreomr::input::detect(&path).map(|kind| (path, kind)))
        .transpose()
    {
        Ok(input) => input,
        Err(error) => {
            startup::report_error(&error);
            return std::process::ExitCode::FAILURE;
        }
    };
    match run(input) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            startup::report_error(&format!("{error}\n\n{error:?}"));
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(input: Option<(std::path::PathBuf, libreomr::input::InputKind)>) -> eframe::Result {
    let compact_capture = cfg!(feature = "ui-screenshot")
        && std::env::var_os("LIBREOMR_COMPACT_SCREENSHOT").is_some();
    let options = eframe::NativeOptions {
        // Keep OpenGL on Linux/macOS; Windows uses the bundled wgpu renderer.
        #[cfg(target_os = "windows")]
        renderer: eframe::Renderer::Wgpu,
        #[cfg(not(target_os = "windows"))]
        renderer: eframe::Renderer::Glow,
        #[cfg(target_os = "windows")]
        wgpu_options: startup::windows_wgpu_options(),
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("org.libreomr.libreomr")
            .with_icon(icon::window_icon())
            .with_inner_size(if compact_capture {
                [760.0, 520.0]
            } else {
                [1280.0, 820.0]
            })
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "libreOMR",
        options,
        Box::new(move |context| {
            #[cfg(target_os = "macos")]
            icon::set_dock_icon();
            Ok(Box::new(app::App::new(context, input)))
        }),
    )
}
