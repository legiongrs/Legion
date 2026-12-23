#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;

use config::{LauncherConfig, LogSummary, Readiness, base_dir_from_exe, detect_exe_label, parse_log_summary};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::http::header::CONTENT_TYPE;
use wry::http::Response;
use wry::WebViewBuilder;

// Embedded offline assets (zero external CDNs, 100% self-contained)
const INDEX_HTML: &[u8] = include_bytes!("../ui/index.html");
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo-256.png");
const LAUNCHER_ICON_PNG: &[u8] = include_bytes!("../assets/launcher-icon-256.png");
const FONT_HEADING: &[u8] = include_bytes!("../../crates/larp-overlay/assets/Heading.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../../crates/larp-overlay/assets/SemiBold.ttf");
const FONT_REGULAR: &[u8] = include_bytes!("../../crates/larp-overlay/assets/Regular.ttf");
const FONT_ITALIC_BLACK: &[u8] = include_bytes!("../../crates/larp-overlay/assets/ItalicBlack.ttf");

#[derive(Debug)]
enum UserEvent {
    EvalJs(String),
    WinDrag,
    WinMinimize,
    WinToggleMaximize,
    WinClose,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum IpcRequest {
    LoadState,
    SaveConfig { config: LauncherConfig },
    PickGameDir,
    InstallRuntimes,
    SetupNvProfile,
    EnableLargePages,
    LaunchGame { config: LauncherConfig },
    StopGame,
    OpenFolder { target: String },
    OpenUrl { url: String },
    RefreshLogs,
    ResetDefaults,
    WinDrag,
    WinMinimize,
    WinToggleMaximize,
    WinClose,
}

#[derive(Serialize)]
struct FullState {
    version: &'static str,
    upstream: &'static str,
    config: LauncherConfig,
    readiness: Readiness,
    logs: LogSummary,
}

struct AppState {
    base_dir: PathBuf,
    running_child: Mutex<Option<Child>>,
}

fn push_event_js(proxy: &EventLoopProxy<UserEvent>, event: &str, payload: &impl Serialize) {
    if let Ok(json) = serde_json::to_string(payload) {
        let js = format!("window.__legionDispatch && window.__legionDispatch({event:?}, {json});");
        let _ = proxy.send_event(UserEvent::EvalJs(js));
    }
}

fn push_toast(proxy: &EventLoopProxy<UserEvent>, kind: &str, msg: &str) {
    #[derive(Serialize)]
    struct Toast<'a> {
        kind: &'a str,
        message: &'a str,
    }
    push_event_js(proxy, "toast", &Toast { kind, message: msg });
}

fn gather_readiness(base_dir: &Path, cfg: &LauncherConfig, running: bool) -> Readiness {
    let exe = base_dir.join("legion.exe");
    let exe_found = exe.is_file();
    let exe_label = if exe_found {
        detect_exe_label(&exe)
    } else {
        "legion.exe not found".into()
    };

    let game_dir_valid = !cfg.game_dir.trim().is_empty()
        && Path::new(cfg.game_dir.trim()).join("game_scarlett_master.exe").is_file();

    let shaders_count = fs::read_dir(base_dir.join("shader-replace"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "dxil"))
                .count()
        })
        .unwrap_or(0);

    let (ram_total_gb, ram_free_gb) = query_ram_gb();
    let cpu_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);

    Readiness {
        base_dir: base_dir.to_string_lossy().into_owned(),
        exe_found,
        exe_label,
        game_dir_valid,
        runtimes_d3d12: base_dir.join("D3D12").join("D3D12Core.dll").is_file(),
        runtimes_dlss: base_dir.join("dlss").join("nvngx_dlss.dll").is_file(),
        runtimes_fsr: base_dir.join("fsr").join("amd_fidelityfx_loader_dx12.dll").is_file(),
        runtimes_xess: base_dir.join("xess").join("libxess_fg.dll").is_file(),
        runtimes_streamline: base_dir.join("streamline").join("sl.interposer.dll").is_file(),
        has_get_runtimes: base_dir.join("scripts").join("get-runtimes.ps1").is_file(),
        shaders_count,
        has_mfg_unlocker: base_dir.join("mfg").join("MFGUnlocker.dll").is_file(),
        ram_total_gb,
        ram_free_gb,
        cpu_threads,
        large_pages_granted: probe_large_pages_privilege(),
        running,
    }
}

fn build_full_state(state: &AppState) -> FullState {
    let cfg = LauncherConfig::load_from(&state.base_dir);
    let running = state
        .running_child
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false);
    let readiness = gather_readiness(&state.base_dir, &cfg, running);
    let logs = parse_log_summary(&state.base_dir.join("logs").join("play.log"));
    FullState {
        version: config::LAUNCHER_VERSION,
        upstream: config::UPSTREAM_BASE,
        config: cfg,
        readiness,
        logs,
    }
}

#[cfg(windows)]
fn query_ram_gb() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut ms: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
        let gib = 1024.0 * 1024.0 * 1024.0;
        (ms.ullTotalPhys as f64 / gib, ms.ullAvailPhys as f64 / gib)
    } else {
        (0.0, 0.0)
    }
}

#[cfg(not(windows))]
fn query_ram_gb() -> (f64, f64) {
    (0.0, 0.0)
}

#[cfg(windows)]
fn probe_large_pages_privilege() -> bool {
    use windows_sys::Win32::System::Memory::{
        GetLargePageMinimum, MEM_COMMIT, MEM_LARGE_PAGES, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
        VirtualAlloc, VirtualFree,
    };
    let min = unsafe { GetLargePageMinimum() };
    if min == 0 {
        return false;
    }
    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            min,
            MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES,
            PAGE_READWRITE,
        )
    };
    if !ptr.is_null() {
        unsafe {
            VirtualFree(ptr, 0, MEM_RELEASE);
        }
        true
    } else {
        false
    }
}

#[cfg(not(windows))]
fn probe_large_pages_privilege() -> bool {
    false
}

#[cfg(windows)]
fn style_win11_window(hwnd_raw: isize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, LoadIconW, SendMessageW, WM_SETICON,
    };

    let hwnd = hwnd_raw as HWND;
    unsafe {
        // Dark mode + Win11 rounded corners (33 = DWMWCP_ROUND = 2) + #ff1493 neon border (COLORREF = 0x00BBGGRR)
        let dark: i32 = 1;
        let corner_round: u32 = 2;
        let border_bgr: u32 = 0x0093_14FF;
        let _ = DwmSetWindowAttribute(hwnd, 20, (&raw const dark).cast(), 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, (&raw const corner_round).cast(), 4);
        let _ = DwmSetWindowAttribute(hwnd, 34, (&raw const border_bgr).cast(), 4);

        // Bind embedded resource icon #1 (legion.ico) to taskbar & Alt+Tab
        let hmod = GetModuleHandleW(std::ptr::null());
        let icon = LoadIconW(hmod, 1usize as *const u16);
        if !icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon as isize);
        }
    }
}

#[cfg(windows)]
fn open_external_url(url: &str) {
    let allowed = [
        "https://github.com/legiongrs/Legion",
        "https://github.com/skuza-oss/vodka",
        "https://github.com/larp-more-better/larp-more-better",
        "https://portwatch-vi.xyz",
    ];
    if !allowed.iter().any(|p| url.starts_with(p)) {
        return;
    }
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let to_wide = |s: &str| -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    };
    let op = to_wide("open");
    let u = to_wide(url);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            u.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
fn open_external_url(_url: &str) {}

#[cfg(windows)]
fn run_elevated(file: &str, params: &str, dir: &Path) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let to_wide = |s: &str| -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    };
    let op = to_wide("runas");
    let f = to_wide(file);
    let p = to_wide(params);
    let d = to_wide(&dir.to_string_lossy());
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            f.as_ptr(),
            p.as_ptr(),
            d.as_ptr(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if rc <= 32 {
        Err(format!("Elevation cancelled or failed (code {rc})"))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn run_elevated(_file: &str, _params: &str, _dir: &Path) -> Result<(), String> {
    Err("Windows only".into())
}

fn handle_ipc(raw: String, state: Arc<AppState>, proxy: EventLoopProxy<UserEvent>) {
    let Ok(req) = serde_json::from_str::<IpcRequest>(&raw) else {
        return;
    };

    match req {
        IpcRequest::LoadState => {
            let full = build_full_state(&state);
            push_event_js(&proxy, "state", &full);
            if let Ok(tab) = std::env::var("LEGION_LAUNCHER_TAB") {
                if matches!(tab.as_str(), "home" | "graphics" | "tuning" | "logs" | "about") {
                    let _ = proxy.send_event(UserEvent::EvalJs(format!(
                        "window.__legionSetTab && window.__legionSetTab({tab:?});"
                    )));
                }
            }
        }
        IpcRequest::SaveConfig { config } => {
            match config.save_to(&state.base_dir) {
                Ok(()) => {
                    let full = build_full_state(&state);
                    push_event_js(&proxy, "state", &full);
                    push_toast(&proxy, "ok", "Settings saved");
                }
                Err(e) => push_toast(&proxy, "err", &e),
            }
        }
        IpcRequest::PickGameDir => {
            std::thread::spawn(move || {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Select GTA VI Game Folder (containing game_scarlett_master.exe)")
                    .pick_folder()
                {
                    let mut cfg = LauncherConfig::load_from(&state.base_dir);
                    cfg.game_dir = dir.to_string_lossy().into_owned();
                    let _ = cfg.save_to(&state.base_dir);
                    let valid = dir.join("game_scarlett_master.exe").is_file();
                    let full = build_full_state(&state);
                    push_event_js(&proxy, "state", &full);
                    if valid {
                        push_toast(&proxy, "ok", "Game folder verified!");
                    } else {
                        push_toast(&proxy, "warn", "game_scarlett_master.exe not found in selected folder");
                    }
                }
            });
        }
        IpcRequest::InstallRuntimes => {
            let script = state.base_dir.join("scripts").join("get-runtimes.ps1");
            if !script.is_file() {
                push_toast(&proxy, "err", "scripts\\get-runtimes.ps1 not found");
                return;
            }
            let base = state.base_dir.clone();
            std::thread::spawn(move || {
                push_toast(&proxy, "info", "Downloading verified runtimes in PowerShell...");
                let status = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        &format!(
                            "& '{}' -Destination '{}'; Write-Host ''; Write-Host 'Done! Closing in 3s...' -ForegroundColor Green; Start-Sleep 3",
                            script.display(),
                            base.display()
                        ),
                    ])
                    .status();
                let full = build_full_state(&state);
                push_event_js(&proxy, "state", &full);
                match status {
                    Ok(s) if s.success() => push_toast(&proxy, "ok", "Official runtimes installed & verified!"),
                    _ => push_toast(&proxy, "warn", "Runtime installer closed — verify readiness pills"),
                }
            });
        }
        IpcRequest::SetupNvProfile => {
            let exe = state.base_dir.join("legion.exe");
            if !exe.is_file() {
                push_toast(&proxy, "err", "legion.exe not found in this folder");
                return;
            }
            let cmd = format!(
                "/c \"\"{}\" nv-profile --mb 2048 --exe \"{}\" & echo. & pause\"",
                exe.display(),
                exe.display()
            );
            match run_elevated("cmd.exe", &cmd, &state.base_dir) {
                Ok(()) => push_toast(&proxy, "ok", "NVIDIA Shader Heap (2048 MiB) prompt opened"),
                Err(e) => push_toast(&proxy, "warn", &e),
            }
        }
        IpcRequest::EnableLargePages => {
            let helper = state.base_dir.join("enable-large-pages-admin.cmd");
            let helper_alt = state.base_dir.join("3-Ativar-LargePages-2MB-Admin.cmd");
            let target = if helper.is_file() {
                helper
            } else if helper_alt.is_file() {
                helper_alt
            } else {
                push_toast(&proxy, "err", "enable-large-pages-admin.cmd not found");
                return;
            };
            match run_elevated(&target.to_string_lossy(), "", &state.base_dir) {
                Ok(()) => push_toast(&proxy, "ok", "Large Pages Admin helper launched — sign out/in once after granting"),
                Err(e) => push_toast(&proxy, "warn", &e),
            }
        }
        IpcRequest::LaunchGame { config } => {
            if state.running_child.lock().map(|g| g.is_some()).unwrap_or(false) {
                push_toast(&proxy, "warn", "Legion is already running!");
                return;
            }
            let exe = state.base_dir.join("legion.exe");
            if !exe.is_file() {
                push_toast(&proxy, "err", "legion.exe not found in this folder");
                return;
            }
            let title = Path::new(config.game_dir.trim()).join("game_scarlett_master.exe");
            if !title.is_file() {
                push_toast(&proxy, "err", "Select a valid game folder first (game_scarlett_master.exe)");
                return;
            }
            if let Err(e) = config.save_to(&state.base_dir) {
                push_toast(&proxy, "err", &e);
                return;
            }

            let cache_dir = state.base_dir.join("cache");
            let data_dir = state.base_dir.join("data");
            let logs_dir = state.base_dir.join("logs");
            let _ = fs::create_dir_all(&cache_dir);
            let _ = fs::create_dir_all(&data_dir);
            let _ = fs::create_dir_all(&logs_dir);

            let log_path = logs_dir.join("play.log");
            let log_file = match File::create(&log_path) {
                Ok(f) => f,
                Err(e) => {
                    push_toast(&proxy, "err", &format!("Could not create logs/play.log: {e}"));
                    return;
                }
            };
            let err_file = log_file.try_clone().ok();

            let mut cmd = Command::new(&exe);
            cmd.current_dir(&state.base_dir);
            // Clear inherited LARP_* / LEGION_* vars
            for (k, _) in std::env::vars() {
                if k.starts_with("LARP_")
                    || k.starts_with("LEGION_")
                    || k.starts_with("VICTORY_")
                    || k.starts_with("TEQUILA_")
                    || k.starts_with("HYPERPORT_")
                {
                    cmd.env_remove(&k);
                }
            }
            for (k, v) in config.build_env(&state.base_dir) {
                cmd.env(k, v);
            }

            cmd.arg("run")
                .arg(&title)
                .arg("--execute")
                .arg("--console")
                .arg(&config.console)
                .arg("--");
            if config.skip_intro {
                cmd.arg("-skipToIIS");
            }
            cmd.stdout(Stdio::from(log_file));
            if let Some(ef) = err_file {
                cmd.stderr(Stdio::from(ef));
            }

            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            match cmd.spawn() {
                Ok(child) => {
                    if let Ok(mut guard) = state.running_child.lock() {
                        *guard = Some(child);
                    }
                    let full = build_full_state(&state);
                    push_event_js(&proxy, "state", &full);
                    push_toast(&proxy, "ok", "Legion v0.6.0 launched!");

                    let st = Arc::clone(&state);
                    let pr = proxy.clone();
                    std::thread::spawn(move || {
                        loop {
                            std::thread::sleep(std::time::Duration::from_millis(750));
                            let exited = {
                                let Ok(mut guard) = st.running_child.lock() else {
                                    break;
                                };
                                match guard.as_mut() {
                                    Some(c) => match c.try_wait() {
                                        Ok(Some(status)) => {
                                            *guard = None;
                                            Some(status.code())
                                        }
                                        Ok(None) => None,
                                        Err(_) => {
                                            *guard = None;
                                            Some(None)
                                        }
                                    },
                                    None => break,
                                }
                            };
                            if let Some(code) = exited {
                                let full = build_full_state(&st);
                                push_event_js(&pr, "state", &full);
                                let msg = match code {
                                    Some(0) => "Legion exited cleanly (code 0)".into(),
                                    Some(c) => format!("Legion exited (code {c}) — check Logs tab"),
                                    None => "Legion closed".into(),
                                };
                                push_toast(&pr, if code == Some(0) { "info" } else { "warn" }, &msg);
                                break;
                            }
                        }
                    });
                }
                Err(e) => push_toast(&proxy, "err", &format!("Launch failed: {e}")),
            }
        }
        IpcRequest::StopGame => {
            if let Ok(mut guard) = state.running_child.lock() {
                if let Some(child) = guard.as_mut() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                *guard = None;
            }
            let full = build_full_state(&state);
            push_event_js(&proxy, "state", &full);
            push_toast(&proxy, "info", "Legion stopped");
        }
        IpcRequest::OpenFolder { target } => {
            let cfg = LauncherConfig::load_from(&state.base_dir);
            let path = match target.as_str() {
                "logs" => {
                    let p = state.base_dir.join("logs");
                    let _ = fs::create_dir_all(&p);
                    p
                }
                "game" if !cfg.game_dir.trim().is_empty() => PathBuf::from(cfg.game_dir.trim()),
                _ => state.base_dir.clone(),
            };
            let _ = Command::new("explorer.exe").arg(&path).spawn();
        }
        IpcRequest::OpenUrl { url } => {
            open_external_url(&url);
        }
        IpcRequest::RefreshLogs => {
            let full = build_full_state(&state);
            push_event_js(&proxy, "state", &full);
            push_toast(&proxy, "info", "Telemetry refreshed");
        }
        IpcRequest::ResetDefaults => {
            let old = LauncherConfig::load_from(&state.base_dir);
            let mut def = LauncherConfig::default();
            def.game_dir = old.game_dir;
            def.ui_lang = old.ui_lang;
            let _ = def.save_to(&state.base_dir);
            let full = build_full_state(&state);
            push_event_js(&proxy, "state", &full);
            push_toast(&proxy, "ok", "Reset to Legion Recommended defaults");
        }
        IpcRequest::WinDrag => {
            let _ = proxy.send_event(UserEvent::WinDrag);
        }
        IpcRequest::WinMinimize => {
            let _ = proxy.send_event(UserEvent::WinMinimize);
        }
        IpcRequest::WinToggleMaximize => {
            let _ = proxy.send_event(UserEvent::WinToggleMaximize);
        }
        IpcRequest::WinClose => {
            let _ = proxy.send_event(UserEvent::WinClose);
        }
    }
}

fn main() {
    let base_dir = base_dir_from_exe();
    let state = Arc::new(AppState {
        base_dir,
        running_child: Mutex::new(None),
    });

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut wb = WindowBuilder::new()
        .with_title("LEGION v0.6.0")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1180.0, 760.0))
        .with_min_inner_size(LogicalSize::new(980.0, 660.0))
        .with_resizable(true);

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        wb = wb.with_undecorated_shadow(true);
    }

    let window = wb
        .build(&event_loop)
        .expect("Failed to create LegionLauncher window");

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        style_win11_window(window.hwnd());
    }

    let ipc_state = Arc::clone(&state);
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new()
        .with_background_color((11, 10, 12, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_custom_protocol("legion".into(), |_id, req| {
            let path = req.uri().path();
            let (mime, body): (&str, &'static [u8]) = match path {
                "/" | "/index.html" => ("text/html; charset=utf-8", INDEX_HTML),
                "/assets/logo.png" => ("image/png", LOGO_PNG),
                "/assets/launcher-icon.png" => ("image/png", LAUNCHER_ICON_PNG),
                "/fonts/Heading.ttf" => ("font/ttf", FONT_HEADING),
                "/fonts/SemiBold.ttf" => ("font/ttf", FONT_SEMIBOLD),
                "/fonts/Regular.ttf" => ("font/ttf", FONT_REGULAR),
                "/fonts/ItalicBlack.ttf" => ("font/ttf", FONT_ITALIC_BLACK),
                _ => ("text/plain", b"Not Found"),
            };
            let status = if mime == "text/plain" { 404 } else { 200 };
            Response::builder()
                .status(status)
                .header(CONTENT_TYPE, mime)
                .body(Cow::Borrowed(body))
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let body = req.body().clone();
            handle_ipc(body, Arc::clone(&ipc_state), ipc_proxy.clone());
        })
        .with_url("http://legion.localhost/")
        .build(&window)
        .expect("Failed to initialize WebView2 (ensure Microsoft Edge WebView2 Runtime is installed)");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::EvalJs(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UserEvent::WinDrag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::WinMinimize) => {
                window.set_minimized(true);
            }
            Event::UserEvent(UserEvent::WinToggleMaximize) => {
                window.set_maximized(!window.is_maximized());
            }
            Event::UserEvent(UserEvent::WinClose) => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
