//! Parse human key names ("Alt+Right", "I", "Space") into Win32 virtual-key codes.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Combo {
    pub vk: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

pub fn parse_combo(s: &str) -> Option<Combo> {
    let mut c = Combo::default();
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => c.ctrl = true,
            "alt" => c.alt = true,
            "shift" => c.shift = true,
            _ => key = Some(vk_from_name(part)?),
        }
    }
    c.vk = key?;
    Some(c)
}

pub fn vk_from_name(name: &str) -> Option<u32> {
    let n = name.to_ascii_lowercase();
    if n.len() == 1 {
        let ch = n.as_bytes()[0];
        return match ch {
            b'a'..=b'z' => Some((ch - b'a' + 0x41) as u32),
            b'0'..=b'9' => Some((ch - b'0' + 0x30) as u32),
            b'`' => Some(0xC0),
            b'-' => Some(0xBD),
            b'=' => Some(0xBB),
            b'[' => Some(0xDB),
            b']' => Some(0xDD),
            b'\\' => Some(0xDC),
            b';' => Some(0xBA),
            b'\'' => Some(0xDE),
            b',' => Some(0xBC),
            b'.' => Some(0xBE),
            b'/' => Some(0xBF),
            _ => None,
        };
    }
    if let Some(num) = n.strip_prefix('f').and_then(|d| d.parse::<u32>().ok()) {
        if (1..=24).contains(&num) {
            return Some(0x70 + num - 1);
        }
    }
    if let Some(num) = n.strip_prefix("numpad").and_then(|d| d.parse::<u32>().ok()) {
        if num <= 9 {
            return Some(0x60 + num);
        }
    }
    Some(match n.as_str() {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "space" => 0x20,
        "enter" | "return" => 0x0D,
        "escape" | "esc" => 0x1B,
        "tab" => 0x09,
        "backspace" => 0x08,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "capslock" => 0x14,
        "pause" => 0x13,
        "backquote" => 0xC0,
        "minus" => 0xBD,
        "equal" => 0xBB,
        "bracketleft" => 0xDB,
        "bracketright" => 0xDD,
        "backslash" => 0xDC,
        "semicolon" => 0xBA,
        "quote" => 0xDE,
        "comma" => 0xBC,
        "period" => 0xBE,
        "slash" => 0xBF,
        "numpadadd" => 0x6B,
        "numpadsubtract" => 0x6D,
        "numpadmultiply" => 0x6A,
        "numpaddivide" => 0x6F,
        "numpaddecimal" => 0x6E,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        assert_eq!(
            parse_combo("Alt+Right"),
            Some(Combo { vk: 0x27, alt: true, ..Default::default() })
        );
        assert_eq!(parse_combo("I").unwrap().vk, 0x49);
        assert_eq!(parse_combo("ctrl+shift+F12").unwrap(), Combo { vk: 0x7B, ctrl: true, shift: true, alt: false });
        assert_eq!(parse_combo("Alt+"), None);
        assert_eq!(parse_combo("Alt+Nope"), None);
    }
}
