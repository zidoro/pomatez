use std::path::PathBuf;
use tauri::path::BaseDirectory;
use tauri::{
    image::Image,
    tray::TrayIconBuilder,
    App, Manager, Runtime,
};

use crate::popover;

use base64::engine::general_purpose;
use base64::Engine;

const TRAY_ID: &str = "main";

#[tauri::command]
pub fn tray_icon_update<R: Runtime>(data_url: String, window: tauri::Window<R>) {
    let base64_str = data_url.trim_start_matches("data:image/png;base64,");

    let decoded_vec = match general_purpose::STANDARD.decode(base64_str) {
        Ok(vec) => vec,
        Err(e) => {
            eprintln!("Error decoding Base64 string: {}", e);
            return;
        }
    };

    let icon = match Image::from_bytes(&decoded_vec) {
        Ok(img) => img,
        Err(e) => {
            eprintln!("Error parsing tray icon image: {}", e);
            return;
        }
    };

    if let Some(tray) = window.app_handle().tray_by_id(TRAY_ID) {
        if let Err(e) = tray.set_icon(Some(icon)) {
            eprintln!("Error setting tray icon: {}", e);
        }
    }
}

pub trait PomatezTray {
    fn set_pomatez_system_tray(&self);
}

impl PomatezTray for App {
    /*
     * The icon is updated after rendering on the frontend so that is handled in the commands file.
     * However the initial setup and behavior is handled here.
     *
     * There is no tray menu: any click on the icon opens or closes the menu bar
     * panel (see popover.rs), which has Open window and Quit in it.
     */
    fn set_pomatez_system_tray(&self) {
        let icon_path: PathBuf = self
            .path()
            .resolve("icons/icon.png", BaseDirectory::Resource)
            .expect("failed to resolve icon path; this should not happen as it is an internal file");

        let icon = Image::from_path(&icon_path).expect("failed to load tray icon image");

        if let Err(e) = popover::create(self.handle()) {
            eprintln!("Failed to create the menu bar panel: {e}");
        }

        let tray = TrayIconBuilder::with_id(TRAY_ID)
            .tooltip("Pomodoro Lovers")
            .icon(icon)
            .build(self)
            .expect("failed to build tray icon");

        // tray-icon's own click events don't arrive on current macOS, so the
        // status item's button reports clicks to us directly.
        let handle = self.handle().clone();
        let _ = tray.with_inner_tray_icon(move |inner| {
            if let Some(item) = inner.ns_status_item() {
                crate::tray_click::attach(
                    item,
                    Box::new(move |rect| popover::toggle(&handle, rect)),
                );
            }
        });
    }
}

/// Shows the time left next to the icon, or nothing when `text` is None.
pub fn set_tray_title<R: Runtime>(app: &tauri::AppHandle<R>, text: Option<&str>) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_title(text);
    }
}
