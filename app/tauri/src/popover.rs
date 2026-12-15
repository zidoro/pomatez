//! The menu bar panel: a borderless, translucent window that opens under the
//! menu bar icon on click and hides again when it loses focus.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectState};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, Rect, Runtime, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub const LABEL: &str = "popover";
pub const MAIN_LABEL: &str = "main";

const WIDTH: f64 = 340.0;
const HEIGHT: f64 = 560.0;
/// Gap between the menu bar and the top of the panel, in logical pixels.
const GAP: f64 = 6.0;

/// When the panel last hid because it lost focus. A click on the menu bar
/// icon takes focus away first, so without this the same click that should
/// close the panel would open it again.
static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);

/// Builds the hidden panel window once, at startup.
pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Pomodoro Lovers")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .focused(false)
        .effects(WindowEffectsConfig {
            effects: vec![Effect::Popover],
            state: Some(EffectState::Active),
            radius: Some(12.0),
            color: None,
        })
        .build()?;

    let handle = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            if handle.is_visible().unwrap_or(false) {
                let _ = handle.hide();
                *LAST_BLUR_HIDE.lock().unwrap() = Some(Instant::now());
            }
        }
    });

    Ok(window)
}

/// Opens the panel under the icon, or closes it if it is open.
pub fn toggle<R: Runtime>(app: &AppHandle<R>, icon: Rect) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }

    let just_hidden = LAST_BLUR_HIDE
        .lock()
        .unwrap()
        .map(|t| t.elapsed() < Duration::from_millis(250))
        .unwrap_or(false);
    if just_hidden {
        return;
    }

    place_under_icon(&window, icon);
    let _ = window.show();
    let _ = window.set_focus();
}

fn place_under_icon<R: Runtime>(window: &WebviewWindow<R>, icon: Rect) {
    let scale = window.scale_factor().unwrap_or(2.0);
    let icon_pos: PhysicalPosition<f64> = icon.position.to_physical(scale);
    let icon_size: tauri::PhysicalSize<f64> = icon.size.to_physical(scale);

    let size: tauri::PhysicalSize<f64> = LogicalSize::new(WIDTH, HEIGHT).to_physical(scale);
    let mut x = icon_pos.x + icon_size.width / 2.0 - size.width / 2.0;
    let y = icon_pos.y + icon_size.height + GAP * scale;

    // Keep the panel on the screen the icon is on.
    if let Ok(Some(monitor)) = window.monitor_from_point(icon_pos.x, icon_pos.y) {
        let left = monitor.position().x as f64;
        let right = left + monitor.size().width as f64;
        let margin = 8.0 * scale;
        x = x.clamp(left + margin, (right - size.width - margin).max(left + margin));
    }

    let _ = window.set_position(PhysicalPosition::new(x.round(), y.round()));
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
    }
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    hide(app);
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Opens the full window, optionally on one of its screens ("/", "/tasks",
/// "/config" or "/settings").
#[tauri::command]
pub fn open_main_window<R: Runtime>(route: Option<String>, app: AppHandle<R>) {
    show_main(&app);
    if let (Some(route), Some(window)) = (route, app.get_webview_window(MAIN_LABEL)) {
        let route = serde_json::to_string(&route).unwrap_or_else(|_| "\"/\"".into());
        let _ = window.eval(&format!("window.location.hash = {route};"));
    }
}

#[tauri::command]
pub fn hide_popover<R: Runtime>(app: AppHandle<R>) {
    hide(&app);
}

#[tauri::command]
pub fn quit_app<R: Runtime>(app: AppHandle<R>) {
    app.exit(0);
}
