mod detect;
mod docker;
mod git;
mod model;
mod probe;
mod project;
mod scan;

use model::{Probe, Service};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_positioner::{Position, WindowExt};

const POPUP: &str = "popup";
const HOTKEY: &str = "CommandOrControl+Alt+P";
/// When the popup closed itself on blur. A tray click right after is the same click, so it must not reopen.
static LAST_BLUR_CLOSE: Mutex<Option<Instant>> = Mutex::new(None);

#[tauri::command]
async fn list_services() -> Vec<Service> {
    tauri::async_runtime::spawn_blocking(|| {
        let listeners = scan::scan();
        let with_fw: Vec<_> = listeners
            .into_iter()
            .map(|l| (detect::detect(&l.process_name, &l.cmd, l.cwd.as_deref()), l))
            .collect();
        // Ask Docker only when a Docker process holds a port: `docker ps` costs a process spawn.
        let containers = if with_fw.iter().any(|(f, _)| f.is_some_and(|f| f.id == "docker")) {
            docker::containers()
        } else {
            Default::default()
        };
        let mut services: Vec<Service> = with_fw
            .into_iter()
            .map(|(framework, l)| {
                let container = containers.get(&l.port).cloned();
                // A desktop app's cwd (e.g. C:\Windows\System32) is not a project; only name dev servers.
                // A container's project is its compose project, not Docker's own folder.
                let project = match &container {
                    Some(c) => c.project.clone(),
                    None => framework
                        .and(l.cwd.as_deref())
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned()),
                };
                // Same rule as the project name; a container's cwd is Docker's own folder.
                let branch = match container {
                    Some(_) => None,
                    None => framework.and(l.cwd.as_deref()).and_then(git::branch),
                };
                Service {
                    framework,
                    project,
                    branch,
                    container,
                    port: l.port,
                    pid: l.pid,
                    address: l.address,
                    process_name: l.process_name,
                    cmd: l.cmd,
                    cwd: l.cwd,
                }
            })
            .collect();
        services.sort_by_key(|s| s.port);
        services
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn kill_service(pid: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || scan::kill(pid))
        .await
        .map_err(|e| e.to_string())?
}

/// Read, and optionally set, whether portpeek starts at login. Returns the resulting state.
#[tauri::command]
fn autostart(app: AppHandle, enable: Option<bool>) -> Result<bool, String> {
    let al = app.autolaunch();
    if let Some(on) = enable {
        if on { al.enable() } else { al.disable() }.map_err(|e| e.to_string())?;
    }
    al.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
async fn probe_port(port: u16) -> Probe {
    tauri::async_runtime::spawn_blocking(move || probe::probe(port))
        .await
        .unwrap_or_default()
}

#[tauri::command]
async fn open_project(pid: u32, target: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || project::open(pid, &target))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restart_service(pid: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || project::restart(pid))
        .await
        .map_err(|e| e.to_string())?
}

/// The popup lives only while open: destroying it frees the webview's memory, so idle cost is just the tray.
fn toggle_popup(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(POPUP) {
        let _ = w.destroy();
        return;
    }
    let recently_closed = LAST_BLUR_CLOSE
        .lock()
        .ok()
        .and_then(|t| *t)
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if recently_closed {
        return;
    }
    let b = WebviewWindowBuilder::new(app, POPUP, WebviewUrl::default())
        .title("portpeek")
        .inner_size(380.0, 480.0)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false);
    // The blurred menu material of native menu bar extras; the page paints no background over it.
    #[cfg(target_os = "macos")]
    let b = b.transparent(true).effects(
        tauri::window::EffectsBuilder::new()
            .effect(tauri::window::Effect::Menu)
            .state(tauri::window::EffectState::Active)
            .radius(10.0)
            .build(),
    );
    let Ok(w) = b.build() else {
        return;
    };
    // The tray position is unknown until the icon is clicked once (e.g. opened by the hotkey).
    if w.move_window(Position::TrayCenter).is_err() {
        let _ = w.move_window(Position::BottomRight);
    }
    clamp_to_work_area(&w);
    let _ = w.show();
    let _ = w.set_focus();
    let opened = Instant::now();
    let handle = w.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            // Windows hands focus back to the tray right after the click; take it back instead of closing.
            if opened.elapsed() < Duration::from_millis(400) {
                let _ = handle.set_focus();
                return;
            }
            if let Ok(mut t) = LAST_BLUR_CLOSE.lock() {
                *t = Some(Instant::now());
            }
            let _ = handle.destroy();
        }
    });
}

/// Tray icons sit at the screen edge, so a popup centered on one can spill off-screen.
fn clamp_to_work_area(w: &tauri::WebviewWindow) {
    let (Ok(Some(m)), Ok(pos), Ok(size)) = (w.current_monitor(), w.outer_position(), w.outer_size()) else {
        return;
    };
    let area = m.work_area();
    let max_x = area.position.x + area.size.width as i32 - size.width as i32;
    let max_y = area.position.y + area.size.height as i32 - size.height as i32;
    let x = pos.x.clamp(area.position.x, max_x.max(area.position.x));
    let y = pos.y.clamp(area.position.y, max_y.max(area.position.y));
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts([HOTKEY])
                .expect("valid hotkey")
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_popup(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            list_services,
            kill_service,
            probe_port,
            open_project,
            restart_service,
            autostart
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let hint = MenuItem::with_id(app, "hint", format!("Open: {}", HOTKEY.replace("CommandOrControl", if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" })), false, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit portpeek", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&hint, &quit])?;
            TrayIconBuilder::with_id("main")
                // Simplified mark (gear + magnifier): the full logo's port detail is mush at 16 px.
                .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
                .tooltip("portpeek")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    if e.id() == "quit" {
                        app.exit(0);
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_popup(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building portpeek")
        .run(|_, event| {
            // Closing the popup closes the last window; a tray app must keep running.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
