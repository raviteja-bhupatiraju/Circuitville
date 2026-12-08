
use circuitville::ui::app::CircuitvilleApp;

#[allow(dead_code)]
mod icon_art;

/// The window icon (the same artwork `build.rs` embeds in the Windows exe).
fn icon() -> egui::IconData {
    let n = 128usize;
    egui::IconData { rgba: icon_art::icon_rgba(n), width: n as u32, height: n as u32 }
}

/// Write panics to `~/.circuitville/crash.log` (a windowed Windows build has no console to show them in).
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = circuitville::profile::default_root();
        let _ = std::fs::create_dir_all(&dir);
        let line = format!("{info}\n{}\n", std::backtrace::Backtrace::force_capture());
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("crash.log")).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        default(info);
        // a windowed Windows build has no console: say what happened instead of vanishing (UI thread only; worker
        // threads such as the Python runner catch their own panics and report them in the app)
        if cfg!(windows) && std::thread::current().name() == Some("main") {
            let msg = format!(
                "Circuitville ran into a problem and has to close.\n\nYour last free-build circuit was autosaved and will be offered when Circuitville starts again.\n\nDetails were written to:\n{}",
                dir.join("crash.log").display()
            );
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Circuitville").set_description(msg).set_buttons(rfd::MessageButtons::Ok).show();
        }
    }));
}

fn main() -> eframe::Result {
    install_crash_log();
    // packaging helper: `circuitville --icon out.png` writes the application icon
    let args: Vec<String> = std::env::args().collect();
    // packaging helper: `circuitville --ico out.ico` writes the multi-size Windows icon (used by the installer)
    if let Some(i) = args.iter().position(|a| a == "--ico") {
        if let Some(path) = args.get(i + 1) {
            if let Err(e) = std::fs::write(path, icon_art::icon_ico()) {
                eprintln!("circuitville: could not write {path}: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--icon") {
        let ic = icon();
        if let (Some(path), Some(img)) = (args.get(i + 1), image::RgbaImage::from_raw(ic.width, ic.height, ic.rgba)) {
            if let Err(e) = img.save(path) {
                eprintln!("circuitville: could not write {path}: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("circuitville {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        println!("Circuitville {}: a Raspberry Pi circuit simulator\n\nUsage: circuitville [FILE]\n\n  FILE            a circuit (.circuitville), SPICE netlist (.cir) or Python program (.py) to open\n  --mcp           run the MCP server on stdio (no window)\n  --icon OUT.png  write the application icon\n  --version       print the version\n\nEnvironment: CIRCUITVILLE_RENDERER=glow|wgpu picks the graphics back end.", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if std::env::args().any(|a| a == "--mcp") {
        // headless MCP server on stdio (attaches to its own simulator)
        let sim = circuitville::sim::shared();
        let host = circuitville::mcp::Host::new(sim.clone());
        let s2 = sim.clone();
        std::thread::spawn(move || loop {
            s2.lock().unwrap_or_else(|e| e.into_inner()).tick();
            std::thread::sleep(std::time::Duration::from_millis(20));
        });
        host.serve_stdio();
        return Ok(());
    }
    let renderer = choose_renderer();
    let shot = circuitville::ui::shot::Shot::from_env();
    // developer harness: CIRCUITVILLE_WINDOW=WxH sets the starting window size (used for scripted screenshots)
    let start_size = std::env::var("CIRCUITVILLE_WINDOW")
        .ok()
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?])))
        .unwrap_or([1100.0, 700.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(start_size) // refined to the screen on the first run; later runs restore the last size
            .with_min_inner_size([640.0, 420.0])
            .with_title("Circuitville — Raspberry Pi circuit simulator")
            .with_app_id("circuitville") // Wayland / X11 class, matches packaging/circuitville.desktop
            .with_drag_and_drop(true) // drop .circuitville / .cir / .py files onto the window to open them
            .with_icon(icon()),
        // remember the window's size, position and maximised state between runs (in the per-user app data folder)
        persist_window: true,
        renderer,
        ..Default::default()
    };
    let result = eframe::run_native("Circuitville", options, Box::new(move |cc| Ok(Box::new(CircuitvilleApp::new(cc, shot)))));
    if let Err(e) = &result {
        startup_failed(renderer, &e.to_string());
    }
    result
}

/// Direct3D 12 / Vulkan (wgpu) on Windows, where OpenGL drivers are often missing or old (virtual machines, remote
/// desktop, basic display drivers); OpenGL (glow) elsewhere. `CIRCUITVILLE_RENDERER=glow|wgpu` overrides.
fn choose_renderer() -> eframe::Renderer {
    match std::env::var("CIRCUITVILLE_RENDERER").as_deref() {
        Ok("glow") | Ok("opengl") => eframe::Renderer::Glow,
        Ok("wgpu") => eframe::Renderer::Wgpu,
        _ if cfg!(windows) => eframe::Renderer::Wgpu,
        _ => eframe::Renderer::Glow,
    }
}

/// The window could not be created with this renderer: try once more with the other one (a fresh process, since a
/// window event loop can only be created once per process), and if that fails too, say so in a message box (a
/// windowed Windows build has no console to print to).
fn startup_failed(renderer: eframe::Renderer, err: &str) {
    let other = match renderer {
        eframe::Renderer::Glow => "wgpu",
        _ => "glow",
    };
    let log = circuitville::profile::default_root().join("crash.log");
    let _ = std::fs::create_dir_all(circuitville::profile::default_root());
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&log).and_then(|mut f| std::io::Write::write_all(&mut f, format!("startup with {renderer:?} failed: {err}\n").as_bytes()));
    if std::env::var_os("CIRCUITVILLE_RENDERER_RETRY").is_none() && std::env::var_os("CIRCUITVILLE_RENDERER").is_none() {
        if let Ok(exe) = std::env::current_exe() {
            let status = std::process::Command::new(exe).args(std::env::args_os().skip(1)).env("CIRCUITVILLE_RENDERER", other).env("CIRCUITVILLE_RENDERER_RETRY", "1").status();
            if let Ok(st) = status {
                std::process::exit(st.code().unwrap_or(0));
            }
        }
    }
    let msg = format!("Circuitville could not open its window.\n\n{err}\n\nPlease update your graphics driver. Details were written to {}.", log.display());
    eprintln!("{msg}");
    if cfg!(windows) {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Circuitville").set_description(msg).set_buttons(rfd::MessageButtons::Ok).show();
    }
}
