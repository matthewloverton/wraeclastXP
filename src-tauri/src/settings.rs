//! Settings, profiles and progress persistence. Everything lives as JSON in the
//! app config dir (%APPDATA%\com.wraeclastxp.app). The frontend owns the shape of
//! profiles, progress and the `ui` block; Rust only reads what it needs.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hotkeys {
    pub next_zone: String,
    pub prev_zone: String,
    pub step_done: String,
    pub step_undo: String,
    pub toggle_overlay: String,
    pub toggle_click_through: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            next_zone: "Alt+Right".into(),
            prev_zone: "Alt+Left".into(),
            step_done: "Alt+Down".into(),
            step_undo: "Alt+Up".into(),
            toggle_overlay: "Alt+H".into(),
            toggle_click_through: "Alt+L".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Explicit path to PoE2's Client.txt. Empty = auto-detect.
    pub client_log: String,
    pub hotkeys: Hotkeys,
    /// The in-game key bound to "Inventory".
    pub inventory_key: String,
    /// Keys that close every open panel in game (default Space + Escape).
    pub close_panel_keys: Vec<String>,
    /// The in-game key that opens chat; keys typed in chat are ignored.
    pub chat_key: String,
    pub hide_on_inventory: bool,
    /// Treat a zone change as closing the inventory.
    pub zone_change_closes_panels: bool,
    /// Only draw the overlay while PoE2 (or one of our windows) is focused.
    pub only_when_game_focused: bool,
    /// Mouse passes through the overlay; drive it with hotkeys only.
    pub click_through: bool,
    /// Overlay top-left in physical pixels. None = default spot under the minimap.
    pub overlay_pos: Option<(i32, i32)>,
    /// Frontend-only settings (scale, opacity, filters...).
    pub ui: Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            client_log: String::new(),
            hotkeys: Hotkeys::default(),
            inventory_key: "I".into(),
            close_panel_keys: vec!["Space".into(), "Escape".into()],
            chat_key: "Enter".into(),
            hide_on_inventory: true,
            zone_change_closes_panels: true,
            only_when_game_focused: true,
            click_through: false,
            overlay_pos: None,
            ui: Value::Object(Default::default()),
        }
    }
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(root.join("profiles"));
        let _ = fs::create_dir_all(root.join("guides"));
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn load_settings(&self) -> Settings {
        read_json(&self.root.join("settings.json")).unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        write_json(&self.root.join("settings.json"), s)
    }

    pub fn load_progress(&self) -> Value {
        read_json(&self.root.join("progress.json")).unwrap_or(Value::Null)
    }

    pub fn save_progress(&self, v: &Value) -> Result<(), String> {
        write_json(&self.root.join("progress.json"), v)
    }

    pub fn list_profiles(&self) -> Vec<Value> {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(self.root.join("profiles")) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("json") {
                    if let Some(v) = read_json::<Value>(&p) {
                        out.push(v);
                    }
                }
            }
        }
        out
    }

    pub fn save_profile(&self, v: &Value) -> Result<(), String> {
        let id = profile_id(v)?;
        write_json(&self.root.join("profiles").join(format!("{id}.json")), v)
    }

    pub fn delete_profile(&self, id: &str) -> Result<(), String> {
        let id = safe_id(id)?;
        let p = self.root.join("profiles").join(format!("{id}.json"));
        if p.exists() {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn load_guide(&self, id: &str) -> Option<String> {
        let id = safe_id(id).ok()?;
        fs::read_to_string(self.root.join("guides").join(format!("{id}.json"))).ok()
    }

    pub fn save_guide(&self, id: &str, json: &str) -> Result<(), String> {
        let id = safe_id(id)?;
        serde_json::from_str::<Value>(json).map_err(|e| format!("guide is not valid JSON: {e}"))?;
        let p = self.root.join("guides").join(format!("{id}.json"));
        fs::write(p, json).map_err(|e| e.to_string())
    }

    pub fn delete_guide(&self, id: &str) -> Result<(), String> {
        let id = safe_id(id)?;
        let p = self.root.join("guides").join(format!("{id}.json"));
        if p.exists() {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn profile_id(v: &Value) -> Result<String, String> {
    let id = v.get("id").and_then(|x| x.as_str()).ok_or("profile has no id")?;
    safe_id(id).map(|s| s.to_string())
}

/// Ids become file names, so keep them to a boring alphabet.
fn safe_id(id: &str) -> Result<&str, String> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(id)
    } else {
        Err(format!("invalid id: {id:?}"))
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(p: &Path) -> Option<T> {
    let s = fs::read_to_string(p).ok()?;
    serde_json::from_str(&s).ok()
}

/// Write via a temp file + rename so a crash mid-write never leaves half a file.
fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<(), String> {
    let s = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, s).map_err(|e| e.to_string())?;
    fs::rename(&tmp, p).map_err(|e| e.to_string())
}
