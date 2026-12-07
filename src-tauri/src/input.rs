//! Keyboard + focus tracking. A low-level keyboard hook watches (never blocks)
//! keys so we can follow the inventory panel and fire hotkeys while PoE2 has
//! focus, and a WinEvent hook tells us when the foreground window changes.
//! The overlay is never hidden at the OS level (re-showing a window can steal
//! focus); it fades out and turns click-through instead.

use crate::keys::{parse_combo, vk_from_name, Combo};
use crate::settings::Settings;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, SetForegroundWindow, SetWindowsHookExW,
    EVENT_SYSTEM_FOREGROUND, HC_ACTION, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL,
    WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Focus {
    Game,
    Ours,
    Other,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayState {
    pub visible: bool,
    pub focus: Focus,
    pub inventory_open: bool,
    pub user_hidden: bool,
    pub click_through: bool,
}

enum Msg {
    Key { vk: u32, down: bool },
    Foreground(isize),
    ZoneChanged,
    SetHidden(Option<bool>),
    ConfigChanged,
}

#[derive(Clone)]
pub struct InputHandle {
    tx: Sender<Msg>,
    pub state: Arc<Mutex<OverlayState>>,
    game_hwnd: Arc<Mutex<isize>>,
}

impl InputHandle {
    pub fn zone_changed(&self) {
        let _ = self.tx.send(Msg::ZoneChanged);
    }
    pub fn set_hidden(&self, hidden: Option<bool>) {
        let _ = self.tx.send(Msg::SetHidden(hidden));
    }
    pub fn config_changed(&self) {
        let _ = self.tx.send(Msg::ConfigChanged);
    }
    /// Hand keyboard focus back to the game (e.g. after clicking the overlay).
    pub fn refocus_game(&self) {
        let h = *self.game_hwnd.lock().unwrap();
        if h != 0 {
            unsafe {
                if IsWindow(h as HWND) != 0 {
                    SetForegroundWindow(h as HWND);
                }
            }
        }
    }
}

static TX: OnceLock<Sender<Msg>> = OnceLock::new();

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
        if down || up {
            if let Some(tx) = TX.get() {
                let _ = tx.send(Msg::Key { vk: kb.vkCode, down });
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        if let Some(tx) = TX.get() {
            let _ = tx.send(Msg::Foreground(hwnd as isize));
        }
    }
}

fn wide_to_string(buf: &[u16], n: i32) -> String {
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn classify(hwnd: isize) -> Focus {
    if hwnd == 0 {
        return Focus::Other;
    }
    unsafe {
        let h = hwnd as HWND;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() {
            return Focus::Ours;
        }
        let mut buf = [0u16; 256];
        let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32);
        if wide_to_string(&buf, n) == "POEWindowClass" {
            return Focus::Game;
        }
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        if wide_to_string(&buf, n).starts_with("Path of Exile 2") {
            return Focus::Game;
        }
    }
    Focus::Other
}

#[derive(Clone, Copy, Debug)]
enum Action {
    NextZone,
    PrevZone,
    StepDone,
    StepUndo,
    ToggleOverlay,
    ToggleClickThrough,
}

impl Action {
    fn event_name(self) -> &'static str {
        match self {
            Action::NextZone => "nextZone",
            Action::PrevZone => "prevZone",
            Action::StepDone => "stepDone",
            Action::StepUndo => "stepUndo",
            Action::ToggleOverlay => "toggleOverlay",
            Action::ToggleClickThrough => "toggleClickThrough",
        }
    }
}

struct Parsed {
    hotkeys: Vec<(Combo, Action)>,
    inventory: Option<u32>,
    close_keys: Vec<u32>,
    chat: Option<u32>,
    hide_on_inventory: bool,
    zone_closes: bool,
    only_focused: bool,
    click_through: bool,
}

fn parse(s: &Settings) -> Parsed {
    let h = &s.hotkeys;
    let hotkeys = [
        (&h.next_zone, Action::NextZone),
        (&h.prev_zone, Action::PrevZone),
        (&h.step_done, Action::StepDone),
        (&h.step_undo, Action::StepUndo),
        (&h.toggle_overlay, Action::ToggleOverlay),
        (&h.toggle_click_through, Action::ToggleClickThrough),
    ]
    .into_iter()
    .filter_map(|(k, a)| parse_combo(k).map(|c| (c, a)))
    .collect();
    Parsed {
        hotkeys,
        inventory: vk_from_name(&s.inventory_key),
        close_keys: s.close_panel_keys.iter().filter_map(|k| vk_from_name(k)).collect(),
        chat: vk_from_name(&s.chat_key),
        hide_on_inventory: s.hide_on_inventory,
        zone_closes: s.zone_change_closes_panels,
        only_focused: s.only_when_game_focused,
        click_through: s.click_through,
    }
}

const VK_SHIFTS: [u32; 3] = [0x10, 0xA0, 0xA1];
const VK_CTRLS: [u32; 3] = [0x11, 0xA2, 0xA3];
const VK_ALTS: [u32; 3] = [0x12, 0xA4, 0xA5];
const VK_ESCAPE: u32 = 0x1B;

pub fn start(app: AppHandle, settings: Arc<RwLock<Settings>>, on_settings_changed: impl Fn() + Send + 'static) -> InputHandle {
    let (tx, rx) = channel::<Msg>();
    let _ = TX.set(tx.clone());
    let initial = settings.read().unwrap().click_through;
    let state = Arc::new(Mutex::new(OverlayState {
        visible: true,
        focus: Focus::Other,
        inventory_open: false,
        user_hidden: false,
        click_through: initial,
    }));
    let game_hwnd = Arc::new(Mutex::new(0isize));

    // Hook thread: owns both hooks and pumps messages for them.
    std::thread::Builder::new()
        .name("input-hooks".into())
        .spawn(|| unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0);
            let fg = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(foreground_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if kb.is_null() || fg.is_null() {
                eprintln!("input hooks failed: keyboard={:?} foreground={:?}", kb, fg);
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
        })
        .expect("spawn hook thread");

    let st = state.clone();
    let gh = game_hwnd.clone();
    std::thread::Builder::new()
        .name("input-logic".into())
        .spawn(move || {
            let mut cfg = parse(&settings.read().unwrap());
            let mut pressed: HashSet<u32> = HashSet::new();
            let mut chat_open = false;
            let mut fg_hwnd = unsafe { GetForegroundWindow() } as isize;
            let mut focus = classify(fg_hwnd);
            if focus == Focus::Game {
                *gh.lock().unwrap() = fg_hwnd;
            }
            let apply = |st: &Arc<Mutex<OverlayState>>, cfg: &Parsed, app: &AppHandle| {
                let mut s = st.lock().unwrap();
                let visible = !s.user_hidden
                    && !(cfg.hide_on_inventory && s.inventory_open)
                    && (!cfg.only_focused || s.focus != Focus::Other);
                s.visible = visible;
                s.click_through = cfg.click_through;
                let snapshot = s.clone();
                drop(s);
                if let Some(w) = app.get_webview_window("overlay") {
                    let _ = w.set_ignore_cursor_events(!visible || cfg.click_through);
                }
                let _ = app.emit("overlay:state", snapshot);
            };
            st.lock().unwrap().focus = focus;
            apply(&st, &cfg, &app);

            loop {
                let msg = match rx.recv_timeout(Duration::from_millis(1000)) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                let mut changed = false;
                match msg {
                    // Safety net in case a foreground event was missed.
                    None => {
                        let h = unsafe { GetForegroundWindow() } as isize;
                        if h != fg_hwnd {
                            fg_hwnd = h;
                            let f = classify(h);
                            if f != focus {
                                focus = f;
                                changed = true;
                            }
                            if f == Focus::Game {
                                *gh.lock().unwrap() = h;
                            }
                        }
                    }
                    Some(Msg::Foreground(h)) => {
                        fg_hwnd = h;
                        // Drop keys whose key-up we never saw (e.g. Alt+Tab, lock screen).
                        pressed.retain(|k| unsafe { GetAsyncKeyState(*k as i32) } < 0);
                        let f = classify(h);
                        if f == Focus::Game {
                            *gh.lock().unwrap() = h;
                        }
                        if f != focus {
                            if f == Focus::Other {
                                chat_open = false;
                            }
                            focus = f;
                            changed = true;
                        }
                    }
                    Some(Msg::Key { vk, down }) => {
                        if !down {
                            pressed.remove(&vk);
                            continue;
                        }
                        if !pressed.insert(vk) {
                            continue; // auto-repeat
                        }
                        if focus == Focus::Other {
                            continue;
                        }
                        let ctrl = VK_CTRLS.iter().any(|k| pressed.contains(k));
                        let alt = VK_ALTS.iter().any(|k| pressed.contains(k));
                        let shift = VK_SHIFTS.iter().any(|k| pressed.contains(k));
                        let hit = cfg
                            .hotkeys
                            .iter()
                            .find(|(c, _)| c.vk == vk && c.ctrl == ctrl && c.alt == alt && c.shift == shift)
                            .map(|(_, a)| *a);
                        if let Some(action) = hit {
                            match action {
                                Action::ToggleOverlay => {
                                    let mut s = st.lock().unwrap();
                                    s.user_hidden = !s.user_hidden;
                                    changed = true;
                                }
                                Action::ToggleClickThrough => {
                                    cfg.click_through = !cfg.click_through;
                                    settings.write().unwrap().click_through = cfg.click_through;
                                    on_settings_changed();
                                    changed = true;
                                }
                                _ => {}
                            }
                            let _ = app.emit("hotkey", action.event_name());
                        } else if focus == Focus::Game {
                            if chat_open {
                                if Some(vk) == cfg.chat || vk == VK_ESCAPE {
                                    chat_open = false;
                                }
                            } else if Some(vk) == cfg.chat {
                                chat_open = true;
                            } else if !ctrl && !alt && Some(vk) == cfg.inventory {
                                let mut s = st.lock().unwrap();
                                s.inventory_open = !s.inventory_open;
                                changed = true;
                            } else if cfg.close_keys.contains(&vk) {
                                let mut s = st.lock().unwrap();
                                if s.inventory_open {
                                    s.inventory_open = false;
                                    changed = true;
                                }
                            }
                        }
                    }
                    Some(Msg::ZoneChanged) => {
                        if cfg.zone_closes {
                            chat_open = false;
                            let mut s = st.lock().unwrap();
                            if s.inventory_open {
                                s.inventory_open = false;
                                changed = true;
                            }
                        }
                    }
                    Some(Msg::SetHidden(h)) => {
                        let mut s = st.lock().unwrap();
                        s.user_hidden = h.unwrap_or(!s.user_hidden);
                        changed = true;
                    }
                    Some(Msg::ConfigChanged) => {
                        cfg = parse(&settings.read().unwrap());
                        changed = true;
                    }
                }
                if changed {
                    st.lock().unwrap().focus = focus;
                    apply(&st, &cfg, &app);
                }
            }
        })
        .expect("spawn input thread");

    InputHandle { tx, state, game_hwnd }
}
