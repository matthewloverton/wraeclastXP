#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod input;
mod keys;
mod logwatch;
mod settings;

use logwatch::{AreaEvent, LevelEvent, LogEvent, LogHandle, LogStatus};
use serde::Serialize;
use serde_json::Value;
use settings::{Settings, Store};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

/// Overlay width in logical px; the frontend may resize it with the scale setting.
const OVERLAY_WIDTH: f64 = 340.0;
/// Keep in sync with DEFAULT_UI.scale in src/lib/defaults.ts.
const DEFAULT_SCALE: f64 = 1.15;

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct GameState {
    area: Option<AreaEvent>,
    character: Option<LevelEvent>,
    /// `area` reflects what the player is doing right now (live event or a recent log).
    fresh: bool,
    log: LogStatus,
}

struct AppState {
    store: Store,
    settings: Arc<RwLock<Settings>>,
    game: Arc<Mutex<GameState>>,
    input: input::InputHandle,
    log: LogHandle,
}

fn resolve_log_path(s: &Settings) -> Option<PathBuf> {
    if !s.client_log.trim().is_empty() {
        return Some(PathBuf::from(s.client_log.trim()));
    }
    logwatch::detect_paths().into_iter().next()
}

// ---------- commands ----------

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<AppState>, mut settings: Settings) -> Result<(), String> {
    // The overlay position is owned by the backend (saved on drag); keep it.
    settings.overlay_pos = state.settings.read().unwrap().overlay_pos;
    state.store.save_settings(&settings)?;
    let path_changed = state.settings.read().unwrap().client_log != settings.client_log;
    *state.settings.write().unwrap() = settings.clone();
    state.input.config_changed();
    if path_changed {
        state.log.set_path(resolve_log_path(&settings));
    }
    let _ = app.emit("settings:changed", settings);
    Ok(())
}

#[tauri::command]
fn get_game_state(state: State<AppState>) -> GameState {
    let mut g = state.game.lock().unwrap().clone();
    g.log = state.log.status.lock().unwrap().clone();
    g
}

#[tauri::command]
fn get_overlay_state(state: State<AppState>) -> input::OverlayState {
    state.input.state.lock().unwrap().clone()
}

#[tauri::command]
fn set_overlay_hidden(state: State<AppState>, hidden: Option<bool>) {
    state.input.set_hidden(hidden);
}

#[tauri::command]
fn refocus_game(state: State<AppState>) {
    state.input.refocus_game();
}

#[tauri::command]
fn list_profiles(state: State<AppState>) -> Vec<Value> {
    state.store.list_profiles()
}

#[tauri::command]
fn save_profile(app: AppHandle, state: State<AppState>, profile: Value) -> Result<(), String> {
    state.store.save_profile(&profile)?;
    let _ = app.emit("profiles:changed", ());
    Ok(())
}

#[tauri::command]
fn delete_profile(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.store.delete_profile(&id)?;
    let _ = app.emit("profiles:changed", ());
    Ok(())
}

#[tauri::command]
fn get_progress(state: State<AppState>) -> Value {
    state.store.load_progress()
}

#[tauri::command]
fn save_progress(state: State<AppState>, progress: Value) -> Result<(), String> {
    state.store.save_progress(&progress)
}

#[tauri::command]
fn load_guide(state: State<AppState>, id: String) -> Option<String> {
    state.store.load_guide(&id)
}

#[tauri::command]
fn save_guide(app: AppHandle, state: State<AppState>, id: String, json: String) -> Result<(), String> {
    state.store.save_guide(&id, &json)?;
    let _ = app.emit("guide:changed", id);
    Ok(())
}

#[tauri::command]
fn delete_guide(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    state.store.delete_guide(&id)?;
    let _ = app.emit("guide:changed", id);
    Ok(())
}

#[tauri::command]
fn detect_log_paths() -> Vec<String> {
    logwatch::detect_paths().into_iter().map(|p| p.display().to_string()).collect()
}

#[tauri::command]
fn config_dir(state: State<AppState>) -> String {
    state.store.root().display().to_string()
}

#[tauri::command]
async fn open_editor(app: AppHandle, tab: Option<String>) {
    show_editor(&app, tab);
}

#[tauri::command]
fn save_overlay_position(state: State<AppState>, x: i32, y: i32) -> Result<(), String> {
    let mut s = state.settings.write().unwrap();
    s.overlay_pos = Some((x, y));
    state.store.save_settings(&s)
}

#[tauri::command]
fn reset_overlay_position(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    {
        let mut s = state.settings.write().unwrap();
        s.overlay_pos = None;
        state.store.save_settings(&s)?;
    }
    let scale = ui_scale(&state.settings.read().unwrap());
    if let Some(w) = app.get_webview_window("overlay") {
        if let Some(p) = default_overlay_pos(&w, scale) {
            w.set_position(p).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ---------- windows ----------

/// Overlay scale chosen in the editor (frontend-owned `ui.scale`).
fn ui_scale(s: &Settings) -> f64 {
    s.ui.get("scale").and_then(|v| v.as_f64()).filter(|v| (0.5..=3.0).contains(v)).unwrap_or(DEFAULT_SCALE)
}

/// Just under the minimap, hugging the right edge. Measured on 2560x1440 as
/// 9px in from the right and 375px down; PoE2's HUD scales with screen height,
/// so both offsets are fractions of the height.
fn default_overlay_pos(w: &WebviewWindow, scale: f64) -> Option<PhysicalPosition<i32>> {
    let m = w.primary_monitor().ok()??;
    let (size, pos, sf) = (m.size(), m.position(), m.scale_factor());
    let h = size.height as f64;
    let width = (OVERLAY_WIDTH * scale * sf).round() as i32;
    let x = pos.x + size.width as i32 - width - (h * 9.0 / 1440.0).round() as i32;
    let y = pos.y + (h * 375.0 / 1440.0).round() as i32;
    Some(PhysicalPosition::new(x, y))
}

fn saved_pos_on_screen(w: &WebviewWindow, (x, y): (i32, i32)) -> bool {
    w.available_monitors()
        .map(|ms| {
            ms.iter().any(|m| {
                let (p, s) = (m.position(), m.size());
                x >= p.x && y >= p.y && x < p.x + s.width as i32 - 40 && y < p.y + s.height as i32 - 40
            })
        })
        .unwrap_or(false)
}

fn create_overlay(app: &AppHandle, settings: &Settings) -> tauri::Result<WebviewWindow> {
    let w = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("wraeclastXP overlay")
        .inner_size(OVERLAY_WIDTH, 160.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    let pos = settings
        .overlay_pos
        .filter(|p| saved_pos_on_screen(&w, *p))
        .map(|(x, y)| PhysicalPosition::new(x, y))
        .or_else(|| default_overlay_pos(&w, ui_scale(settings)));
    if let Some(p) = pos {
        w.set_position(p)?;
    }
    // focused(false) makes this a SW_SHOWNOACTIVATE: the game keeps focus.
    w.show()?;
    // A tool window has no taskbar button and stays out of Alt+Tab.
    if let Ok(h) = w.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        };
        unsafe {
            let hwnd = h.0 as windows_sys::Win32::Foundation::HWND;
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize));
        }
    }
    let _ = w.set_skip_taskbar(true);
    Ok(w)
}

/// Windows won't let a background app take the foreground, so a new window can
/// open behind the game. A topmost flip puts it on top of the z-order anyway.
fn raise(w: &WebviewWindow) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    let _ = w.set_always_on_top(false);
    let _ = w.set_focus();
}

fn show_editor(app: &AppHandle, tab: Option<String>) {
    if let Some(w) = app.get_webview_window("editor") {
        raise(&w);
        if let Some(t) = tab {
            let _ = w.emit("editor:tab", t);
        }
        return;
    }
    let url = match &tab {
        Some(t) => format!("editor.html#{t}"),
        None => "editor.html".into(),
    };
    // Building a webview from an event callback can deadlock on Windows, so do it off-thread.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let built = WebviewWindowBuilder::new(&app, "editor", WebviewUrl::App(url.into()))
            .title("wraeclastXP")
            .inner_size(1120.0, 780.0)
            .min_inner_size(860.0, 560.0)
            .decorations(false)
            .shadow(false)
            .resizable(true)
            .center()
            .build();
        match built {
            Ok(w) => raise(&w),
            Err(e) => eprintln!("could not open the editor: {e}"),
        }
    });
}

fn main() {
    tauri::Builder::default()
        // Launching again opens the editor; `--tab settings` picks the tab.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let tab = args.iter().position(|a| a == "--tab").and_then(|i| args.get(i + 1)).cloned();
            show_editor(app, tab);
        }))
        .setup(|app| {
            let handle = app.handle().clone();
            let root = app.path().app_config_dir()?;
            let store = Store::new(root);
            let settings = Arc::new(RwLock::new(store.load_settings()));
            let game = Arc::new(Mutex::new(GameState::default()));

            {
                let s = settings.read().unwrap().clone();
                create_overlay(&handle, &s)?;
            }

            let h = handle.clone();
            // The click-through hotkey flips the setting from the input thread; persist it.
            let input = input::start(handle.clone(), settings.clone(), move || {
                if let Some(st) = h.try_state::<AppState>() {
                    let s = st.settings.read().unwrap().clone();
                    let _ = st.store.save_settings(&s);
                    let _ = h.emit("settings:changed", s);
                }
            });

            let initial = resolve_log_path(&settings.read().unwrap());
            let (h1, g1) = (handle.clone(), game.clone());
            let (h2, g2, in2) = (handle.clone(), game.clone(), input.clone());
            let h3 = handle.clone();
            let log = logwatch::spawn(
                initial,
                move |snap| {
                    let mut g = g1.lock().unwrap();
                    g.area = snap.area;
                    g.character = snap.character;
                    g.fresh = snap.fresh;
                    let out = g.clone();
                    drop(g);
                    let _ = h1.emit("game:snapshot", out);
                },
                move |ev| match ev {
                    LogEvent::Area(a) => {
                        {
                            let mut g = g2.lock().unwrap();
                            g.area = Some(a.clone());
                            g.fresh = true;
                        }
                        in2.zone_changed();
                        let _ = h2.emit("game:area", a);
                    }
                    LogEvent::Level(c) => {
                        g2.lock().unwrap().character = Some(c.clone());
                        let _ = h2.emit("game:level", c);
                    }
                },
                move |status| {
                    let _ = h3.emit("game:log", status);
                },
            );

            app.manage(AppState { store, settings, game, input, log });

            let editor_i = MenuItem::with_id(app, "editor", "Profiles and settings", true, None::<&str>)?;
            let toggle_i = MenuItem::with_id(app, "toggle", "Show or hide overlay", true, None::<&str>)?;
            let reset_i = MenuItem::with_id(app, "reset_pos", "Reset overlay position", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&editor_i, &toggle_i, &reset_i, &sep, &quit_i])?;
            let mut tray = TrayIconBuilder::with_id("main")
                .tooltip("wraeclastXP")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "editor" => show_editor(app, None),
                    "toggle" => app.state::<AppState>().input.set_hidden(None),
                    "reset_pos" => {
                        let _ = reset_overlay_position(app.clone(), app.state::<AppState>());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        show_editor(tray.app_handle(), None);
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_game_state,
            get_overlay_state,
            set_overlay_hidden,
            refocus_game,
            list_profiles,
            save_profile,
            delete_profile,
            get_progress,
            save_progress,
            load_guide,
            save_guide,
            delete_guide,
            detect_log_paths,
            config_dir,
            open_editor,
            save_overlay_position,
            reset_overlay_position,
        ])
        .run(tauri::generate_context!())
        .expect("error while running wraeclastXP");
}
