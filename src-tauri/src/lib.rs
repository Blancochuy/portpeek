mod detect;
mod model;
mod scan;

use model::Service;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_positioner::{Position, WindowExt};

const POPUP: &str = "popup";
/// When the popup closed itself on blur. A tray click right after is the same click, so it must not reopen.
static LAST_BLUR_CLOSE: Mutex<Option<Instant>> = Mutex::new(None);

#[tauri::command]
async fn list_services() -> Vec<Service> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut services: Vec<Service> = scan::scan()
            .into_iter()
            .map(|l| {
                let framework = detect::detect(&l.process_name, &l.cmd, l.cwd.as_deref());
                // A desktop app's cwd (e.g. C:\Windows\System32) is not a project; only name dev servers.
                let project = framework
                    .and(l.cwd.as_deref())
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned());
                Service {
                    framework,
                    project,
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
    let Ok(w) = WebviewWindowBuilder::new(app, POPUP, WebviewUrl::default())
        .title("portpeek")
        .inner_size(380.0, 480.0)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()
    else {
        return;
    };
    let _ = w.move_window(Position::TrayCenter);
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
        .invoke_handler(tauri::generate_handler![list_services, kill_service])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let quit = MenuItem::with_id(app, "quit", "Quit portpeek", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&quit])?;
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
