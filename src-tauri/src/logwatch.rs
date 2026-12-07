//! Tails PoE2's Client.txt. PoE2 does not log "You have entered X"; a zone
//! change is a `Generating level N area "ID"` line followed by
//! `[SCENE] Set Source [Name]`. Opening the Atlas also logs a Set Source with no
//! Generating line before it, so only the pair counts as entering a zone.

use serde::Serialize;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AreaEvent {
    pub id: String,
    pub level: u32,
    pub name: String,
    pub time: String,
}

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelEvent {
    pub name: String,
    pub class: String,
    pub level: u32,
    pub time: String,
}

#[derive(Debug, PartialEq)]
pub enum LogEvent {
    Area(AreaEvent),
    Level(LevelEvent),
}

#[derive(Default)]
pub struct Parser {
    pending: Option<(String, u32)>,
}

impl Parser {
    pub fn feed(&mut self, line: &str) -> Option<LogEvent> {
        let line = line.trim_end();
        let time = line.get(..19).unwrap_or("").to_string();
        // Message starts after the "[INFO Client 123] " block.
        let open = line.find(" [")?;
        let close = line[open..].find("] ")? + open;
        let msg = &line[close + 2..];

        if let Some(rest) = msg.strip_prefix("Generating level ") {
            let (lvl, rest) = rest.split_once(' ')?;
            let level = lvl.parse().ok()?;
            let rest = rest.strip_prefix("area \"")?;
            let id = &rest[..rest.find('"')?];
            self.pending = Some((id.to_string(), level));
            return None;
        }
        if let Some(rest) = msg.strip_prefix("[SCENE] Set Source [") {
            let name = rest.strip_suffix(']')?.trim();
            if name.is_empty() || name == "(null)" || name == "(unknown)" {
                return None;
            }
            let (id, level) = self.pending.take()?;
            return Some(LogEvent::Area(AreaEvent { id, level, name: name.to_string(), time }));
        }
        // System messages are ": text"; chat lines carry a sender before the colon.
        if let Some(rest) = msg.strip_prefix(": ") {
            let (who, lvl) = rest.rsplit_once(" is now level ")?;
            let level = lvl.trim().parse().ok()?;
            let (name, class) = who.split_once(" (")?;
            let class = class.strip_suffix(')')?;
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return None;
            }
            return Some(LogEvent::Level(LevelEvent {
                name: name.to_string(),
                class: class.to_string(),
                level,
                time,
            }));
        }
        None
    }
}

/// Last zone + character seen near the end of the log, used at startup.
#[derive(Clone, Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub area: Option<AreaEvent>,
    pub character: Option<LevelEvent>,
    /// The log was written to in the last 15 minutes (game probably running).
    pub fresh: bool,
}

const SNAPSHOT_BYTES: u64 = 4 * 1024 * 1024;

pub fn snapshot(path: &Path) -> std::io::Result<(Snapshot, u64)> {
    let mut f = File::open(path)?;
    let meta = f.metadata()?;
    let len = meta.len();
    let start = len.saturating_sub(SNAPSHOT_BYTES);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.read_to_end(&mut buf)?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines = text.lines();
    if start > 0 {
        lines.next(); // partial line
    }
    let mut p = Parser::default();
    let mut snap = Snapshot::default();
    for l in lines {
        match p.feed(l) {
            Some(LogEvent::Area(a)) => snap.area = Some(a),
            Some(LogEvent::Level(c)) => snap.character = Some(c),
            None => {}
        }
    }
    snap.fresh = meta
        .modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())
        .map(|d| d < Duration::from_secs(15 * 60))
        .unwrap_or(false);
    Ok((snap, len))
}

/// Where Client.txt usually lives. Returns existing files, most recently written first.
pub fn detect_paths() -> Vec<PathBuf> {
    const REL: &str = r"steamapps\common\Path of Exile 2\logs\Client.txt";
    let mut c: Vec<PathBuf> = vec![
        r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt".into(),
        r"C:\Program Files\Grinding Gear Games\Path of Exile 2\logs\Client.txt".into(),
    ];
    let steam_roots = [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"];
    for root in steam_roots {
        c.push(Path::new(root).join(REL));
        let vdf = Path::new(root).join(r"steamapps\libraryfolders.vdf");
        if let Ok(s) = std::fs::read_to_string(vdf) {
            for line in s.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("\"path\"") {
                    let p = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    c.push(Path::new(&p).join(REL));
                }
            }
        }
    }
    for d in b'C'..=b'Z' {
        let drive = format!("{}:\\", d as char);
        c.push(Path::new(&drive).join("SteamLibrary").join(REL));
        c.push(Path::new(&drive).join(r"Games\Path of Exile 2\logs\Client.txt"));
        c.push(Path::new(&drive).join(r"Path of Exile 2\logs\Client.txt"));
    }
    let mut found: Vec<(PathBuf, SystemTime)> = Vec::new();
    for p in c {
        if let Ok(m) = std::fs::metadata(&p) {
            if m.is_file() && !found.iter().any(|(q, _)| q == &p) {
                found.push((p, m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1));
    found.into_iter().map(|(p, _)| p).collect()
}

#[derive(Clone, Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LogStatus {
    pub path: Option<String>,
    pub error: Option<String>,
}

/// Shared handle: set `wanted` and the tail thread switches files on its next tick.
#[derive(Clone)]
pub struct LogHandle {
    wanted: Arc<Mutex<Option<PathBuf>>>,
    pub status: Arc<Mutex<LogStatus>>,
}

impl LogHandle {
    pub fn set_path(&self, p: Option<PathBuf>) {
        *self.wanted.lock().unwrap() = p;
    }
}

/// Spawn the tail thread. `on_snapshot` fires whenever a file is (re)opened,
/// `on_event` for every new zone / level-up line.
pub fn spawn(
    initial: Option<PathBuf>,
    on_snapshot: impl Fn(Snapshot) + Send + 'static,
    on_event: impl Fn(LogEvent) + Send + 'static,
    on_status: impl Fn(LogStatus) + Send + 'static,
) -> LogHandle {
    let handle = LogHandle {
        wanted: Arc::new(Mutex::new(initial)),
        status: Arc::new(Mutex::new(LogStatus::default())),
    };
    let h = handle.clone();
    std::thread::Builder::new()
        .name("client-log".into())
        .spawn(move || {
            let mut current: Option<PathBuf> = None;
            let mut offset = 0u64;
            let mut parser = Parser::default();
            let mut carry = String::new();
            let mut last_err: Option<String> = None;
            loop {
                let wanted = h.wanted.lock().unwrap().clone();
                if wanted != current {
                    current = wanted.clone();
                    carry.clear();
                    parser = Parser::default();
                    let st = match &current {
                        None => LogStatus { path: None, error: Some("Client.txt not found".into()) },
                        Some(p) => match snapshot(p) {
                            Ok((snap, len)) => {
                                offset = len;
                                on_snapshot(snap);
                                LogStatus { path: Some(p.display().to_string()), error: None }
                            }
                            Err(e) => LogStatus { path: Some(p.display().to_string()), error: Some(e.to_string()) },
                        },
                    };
                    last_err = st.error.clone();
                    *h.status.lock().unwrap() = st.clone();
                    on_status(st);
                }
                if let Some(p) = &current {
                    match read_new(p, &mut offset, &mut carry) {
                        Ok(lines) => {
                            if last_err.take().is_some() {
                                let st = LogStatus { path: Some(p.display().to_string()), error: None };
                                *h.status.lock().unwrap() = st.clone();
                                on_status(st);
                            }
                            for l in lines {
                                if let Some(ev) = parser.feed(&l) {
                                    on_event(ev);
                                }
                            }
                        }
                        Err(e) => {
                            let msg = e.to_string();
                            if last_err.as_deref() != Some(&msg) {
                                last_err = Some(msg.clone());
                                let st = LogStatus { path: Some(p.display().to_string()), error: Some(msg) };
                                *h.status.lock().unwrap() = st.clone();
                                on_status(st);
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        })
        .expect("spawn log thread");
    handle
}

fn read_new(p: &Path, offset: &mut u64, carry: &mut String) -> std::io::Result<Vec<String>> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    if len < *offset {
        // File was truncated or replaced; start over from the top.
        *offset = 0;
        carry.clear();
    }
    if len == *offset {
        return Ok(Vec::new());
    }
    f.seek(SeekFrom::Start(*offset))?;
    let mut buf = Vec::with_capacity((len - *offset) as usize);
    f.take(len - *offset).read_to_end(&mut buf)?;
    *offset += buf.len() as u64;
    carry.push_str(&String::from_utf8_lossy(&buf));
    let mut out = Vec::new();
    while let Some(i) = carry.find('\n') {
        let line: String = carry.drain(..=i).collect();
        out.push(line);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zone_pair() {
        let mut p = Parser::default();
        assert_eq!(p.feed(r#"2026/05/31 10:54:04 662450921 2caa233f [DEBUG Client 24536] Generating level 37 area "G3_6_1" with seed 1506597659"#), None);
        assert_eq!(p.feed("2026/05/31 10:54:05 662450922 7fbd1225 [INFO Client 24536] [SCENE] Set Source [(null)]"), None);
        let ev = p.feed("2026/05/31 10:54:05 662450922 7fbd1225 [INFO Client 24536] [SCENE] Set Source [Jiquani's Machinarium]");
        assert_eq!(
            ev,
            Some(LogEvent::Area(AreaEvent {
                id: "G3_6_1".into(),
                level: 37,
                name: "Jiquani's Machinarium".into(),
                time: "2026/05/31 10:54:05".into()
            }))
        );
        // Opening the Atlas logs a scene with no Generating line: not a zone change.
        assert_eq!(p.feed("2026/06/09 22:23:18 525749953 7fbd1225 [INFO Client 17888] [SCENE] Set Source [Atlas]"), None);
    }

    #[test]
    fn parses_level_up_and_ignores_chat() {
        let mut p = Parser::default();
        let ev = p.feed("2026/06/02 13:37:30 68672781 3ef23347 [INFO Client 17956] : Some_Char (Martial Artist) is now level 92");
        assert_eq!(
            ev,
            Some(LogEvent::Level(LevelEvent {
                name: "Some_Char".into(),
                class: "Martial Artist".into(),
                level: 92,
                time: "2026/06/02 13:37:30".into()
            }))
        );
        assert_eq!(p.feed("2026/06/02 13:37:30 68672781 3ef23347 [INFO Client 17956] #Troll: Foo (Monk) is now level 99"), None);
        assert_eq!(p.feed("2026/06/02 13:37:30 68672781 3ef23347 [INFO Client 17956] : Two Words (Monk) is now level 9"), None);
    }
}
