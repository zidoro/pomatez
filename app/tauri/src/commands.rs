// Originally was only meant to have the commands, though due to the global mutex values adding a few extra for convenience for now
// Will tidy up in the future

use std::sync::Mutex;
// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use tauri::{Builder, LogicalSize, Runtime, Wry};

#[non_exhaustive]
struct WindowSize;

use crate::system_tray;
use crate::popover;
use crate::timer;
#[cfg(desktop)]
use crate::updater;

impl WindowSize {
    // Not sure why, if its due to UI scaling or what though these values seem to size smaller than the same values on electron
    pub const MIN: LogicalSize<u32> = LogicalSize {
        width: 340,
        height: 540,
    };
    pub const COMPACT: LogicalSize<u32> = LogicalSize {
        width: 340,
        height: 60,
    };
}

static ORIGINAL_SIZE: Mutex<LogicalSize<u32>> = Mutex::new(WindowSize::MIN);

static UNDECORATED_TITLE_SIZE: u32 = 40;

static HAS_DECORATIONS: Mutex<bool> = Mutex::new(true);
static IS_COMPACT: Mutex<bool> = Mutex::new(false);

#[tauri::command]
fn minimize_window<R: Runtime>(minimize_to_tray: bool, window: tauri::Window<R>) {
    println!("Minimize! {}", minimize_to_tray.to_string().as_str());
    if minimize_to_tray {
        window.hide().unwrap();
    } else {
        window.minimize().unwrap();
    }
}

#[tauri::command]
fn close_window<R: Runtime>(close_to_tray: bool, window: tauri::Window<R>) {
    println!("set_close! {}", close_to_tray);
    if close_to_tray {
        window.hide().unwrap();
    } else {
        window.close().unwrap();
    }
}

#[tauri::command]
fn show_window<R: Runtime>(_window: tauri::Window<R>) {
    println!("set_show!");
}

#[tauri::command]
fn set_always_on_top<R: Runtime>(always_on_top: bool, window: tauri::WebviewWindow<R>) {
    println!("set_always_on_top! {}", always_on_top);
    try_set_always_on_top(always_on_top, &window);
}

#[tauri::command]
fn set_fullscreen_break<R: Runtime>(
    should_fullscreen: bool,
    always_on_top: bool,
    window: tauri::WebviewWindow<R>,
) {
    println!(
        "set_fullscreen_break! {} {}",
        should_fullscreen, always_on_top
    );

    try_set_always_on_top(always_on_top, &window);
    if should_fullscreen {
        try_set_native_titlebar(true, &window);
    } else {
        let decorations_mutex = HAS_DECORATIONS.lock().unwrap();
        let decorations = *decorations_mutex;
        drop(decorations_mutex);
        try_set_native_titlebar(decorations, &window);
    }

    try_set_fullscreen(should_fullscreen, &window);
}

fn try_set_fullscreen<R: Runtime>(fullscreen: bool, window: &tauri::WebviewWindow<R>) {
    match window.set_fullscreen(fullscreen) {
        Ok(_) => (),
        Err(e) => println!("There was a problem setting fullscreen: {}", e),
    }
}

fn try_set_always_on_top<R: Runtime>(always_on_top: bool, window: &tauri::WebviewWindow<R>) {
    match window.set_always_on_top(always_on_top) {
        Ok(_) => (),
        Err(e) => println!("There was a problem altering always on top: {}", e),
    }
}

fn try_set_min_size<R: Runtime>(size: Option<LogicalSize<u32>>, window: &tauri::WebviewWindow<R>) {
    match window.set_min_size(size) {
        //Some(size)) {
        Ok(_) => (),
        Err(e) => println!("There was a problem setting min size! {:?}", e),
    }
}

fn try_set_size<R: Runtime>(size: LogicalSize<u32>, window: &tauri::WebviewWindow<R>) {
    match window.set_size(size) {
        Ok(_) => (),
        Err(e) => println!("There was a problem setting the window size! {:?}", e),
    }
    println!("Set size to {:?}", size);
}

fn try_set_resizeable<R: Runtime>(resizeable: bool, window: &tauri::WebviewWindow<R>) {
    println!("Window resizeable {:?}", resizeable);
    match window.set_resizable(resizeable) {
        Ok(_) => (),
        Err(e) => println!("There was a problem making the window resizeable {:?}", e),
    }
}

fn set_window_fixed_size<R: Runtime>(size: LogicalSize<u32>, window: &tauri::WebviewWindow<R>) {
    let decorations = HAS_DECORATIONS.lock().unwrap();

    let new_height = size.height
        + (if *decorations {
            0
        } else {
            UNDECORATED_TITLE_SIZE
        });

    let new_size = LogicalSize {
        width: size.width,
        height: new_height,
    };

    try_set_size(new_size, window);
    try_set_resizeable(false, window);
}

fn set_window_resizeable<R: Runtime>(
    min_size: LogicalSize<u32>,
    size: LogicalSize<u32>,
    window: &tauri::WebviewWindow<R>,
) {
    try_set_resizeable(true, window);
    try_set_size(size, window);
    try_set_min_size(Some(min_size), window);
}

#[tauri::command]
fn set_compact_mode<R: Runtime>(compact_mode: bool, window: tauri::WebviewWindow<R>) {
    {
        let mut compact = IS_COMPACT.lock().unwrap();
        *compact = compact_mode;
        drop(compact);
    }
    if compact_mode {
        {
            let mut size = ORIGINAL_SIZE.lock().unwrap();
            *size = window
                .outer_size()
                .unwrap()
                .to_logical(window.scale_factor().unwrap());
        }
        set_window_fixed_size(WindowSize::COMPACT, &window);
    } else {
        set_window_resizeable(
            WindowSize::MIN,
            ORIGINAL_SIZE.lock().unwrap().clone(),
            &window,
        );
    }
}

// TODO - This is doing nothing - Remove or fix
#[tauri::command]
fn set_ui_theme<R: Runtime>(is_dark_mode: bool, _window: tauri::WebviewWindow<R>) {
    println!("set_ui_theme! {}", is_dark_mode);
}

#[tauri::command]
fn set_native_titlebar<R: Runtime>(use_native_titlebar: bool, window: tauri::WebviewWindow<R>) {
    {
        let mut decorations = HAS_DECORATIONS.lock().unwrap();
        if *decorations == use_native_titlebar {
            println!("set_native_titlebar! {} already set", use_native_titlebar);
            return;
        }
        *decorations = use_native_titlebar;
        drop(decorations);
    }
    try_set_native_titlebar(use_native_titlebar, &window);
}

pub fn try_set_native_titlebar<R: Runtime>(use_native_titlebar: bool, window: &tauri::WebviewWindow<R>) {
    match window.set_decorations(use_native_titlebar) {
        Ok(_) => (),
        Err(e) => println!(
            "There was a problem setting the window decorations! {:?}",
            e
        ),
    }
    println!("set_native_titlebar! {}", use_native_titlebar);

    // Check DECORATIONS and IS_COMPACT
    let decorated = HAS_DECORATIONS.lock().unwrap();
    let compact = IS_COMPACT.lock().unwrap();
    if !*decorated && *compact {
        let size = LogicalSize {
            width: WindowSize::COMPACT.width,
            height: WindowSize::COMPACT.height + UNDECORATED_TITLE_SIZE,
        };
        try_set_size(size, window);
    }
}

/**
* We could do this by passing the object into a custom function that adds the commands but I wanted
* to practice more with rust. Plus it makes the setup cleaner.

* Switch to a function that takes and returns tauri::Builder<Wry> or uses a reference if we need to
* switch it.
*/
pub trait PomatezCommands {
    fn register_pomatez_commands(self) -> tauri::Builder<Wry>;
}

impl PomatezCommands for Builder<Wry> {
    #[cfg(desktop)]
    fn register_pomatez_commands(self) -> tauri::Builder<Wry> {
        self.invoke_handler(tauri::generate_handler![
            show_window,
            set_always_on_top,
            set_fullscreen_break,
            set_compact_mode,
            set_ui_theme,
            set_native_titlebar,
            system_tray::tray_icon_update,
            close_window,
            minimize_window,
            updater::check_for_updates,
            updater::install_update,
            timer::timer_get_state,
            timer::timer_toggle,
            timer::timer_skip,
            timer::timer_reset,
            timer::timer_reset_rounds,
            timer::timer_set_config,
            timer::sessions_since,
            popover::open_main_window,
            popover::hide_popover,
            popover::quit_app
        ])
    }

    #[cfg(not(desktop))]
    fn register_pomatez_commands(self) -> tauri::Builder<Wry> {
        self.invoke_handler(tauri::generate_handler![
            show_window,
            set_always_on_top,
            set_fullscreen_break,
            set_compact_mode,
            set_ui_theme,
            set_native_titlebar,
            system_tray::tray_icon_update,
            close_window,
            minimize_window,
            timer::timer_get_state,
            timer::timer_toggle,
            timer::timer_skip,
            timer::timer_reset,
            timer::timer_reset_rounds,
            timer::timer_set_config,
            timer::sessions_since,
            popover::open_main_window,
            popover::hide_popover,
            popover::quit_app
        ])
    }
}
