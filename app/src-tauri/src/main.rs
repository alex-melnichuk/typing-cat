// No console window in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // the cat renderer process (native OpenGL window) spawned by the main process
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--cat-renderer") => return murchyk_lib::cat::run_renderer(),
        Some("--cat-snapshot") if args.len() >= 4 => return murchyk_lib::cat::run_snapshot(&args[2], &args[3]),
        _ => {}
    }
    #[cfg(target_os = "linux")]
    {
        // Under Wayland an app can't keep its window on top, position it, or pass clicks through,
        // so we run via XWayland (set MURCHYK_WAYLAND=1 to disable this).
        if std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("MURCHYK_WAYLAND").is_none() {
            std::env::set_var("GDK_BACKEND", "x11");
        }
        // otherwise WebKitGTK window transparency often breaks
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    #[cfg(target_os = "linux")]
    murchyk_lib::reexec_with_input_group();
    murchyk_lib::run()
}
