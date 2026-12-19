// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// Colour handling follows btop's Theme module (Copyright 2021 Aristocratos,
// Apache-2.0): same keys, same default colours, same 101-step gradients and the
// same theme file format, so btop themes can be loaded unchanged. See NOTICE.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub type Rgb = (u8, u8, u8);

/// btop's built-in "Default" theme.
pub const DEFAULT_THEME: &[(&str, &str)] = &[
    ("main_bg", "#00"),
    ("main_fg", "#cc"),
    ("title", "#ee"),
    ("hi_fg", "#b54040"),
    ("selected_bg", "#6a2f2f"),
    ("selected_fg", "#ee"),
    ("inactive_fg", "#40"),
    ("graph_text", "#60"),
    ("meter_bg", "#40"),
    ("proc_misc", "#0de756"),
    ("cpu_box", "#556d59"),
    ("mem_box", "#6c6c4b"),
    ("net_box", "#5c588d"),
    ("proc_box", "#805252"),
    ("div_line", "#30"),
    ("temp_start", "#4897d4"),
    ("temp_mid", "#5474e8"),
    ("temp_end", "#ff40b6"),
    ("cpu_start", "#77ca9b"),
    ("cpu_mid", "#cbc06c"),
    ("cpu_end", "#dc4c4c"),
    ("free_start", "#384f21"),
    ("free_mid", "#b5e685"),
    ("free_end", "#dcff85"),
    ("cached_start", "#163350"),
    ("cached_mid", "#74e6fc"),
    ("cached_end", "#26c5ff"),
    ("available_start", "#4e3f0e"),
    ("available_mid", "#ffd77a"),
    ("available_end", "#ffb814"),
    ("used_start", "#592b26"),
    ("used_mid", "#d9626d"),
    ("used_end", "#ff4769"),
    ("download_start", "#291f75"),
    ("download_mid", "#4f43a3"),
    ("download_end", "#b0a9de"),
    ("upload_start", "#620665"),
    ("upload_mid", "#7d4180"),
    ("upload_end", "#dcafde"),
    ("process_start", "#80d0a3"),
    ("process_mid", "#dcd179"),
    ("process_end", "#d45454"),
];

const GRADIENTS: &[&str] = &[
    "temp",
    "cpu",
    "free",
    "cached",
    "available",
    "used",
    "download",
    "upload",
    "process",
];

/// Parse a btop colour value: "#rrggbb", "#gg" (grey) or "r g b" (decimal).
pub fn parse_color(value: &str) -> Option<Rgb> {
    let v = value.trim().trim_matches('"').trim();
    if v.is_empty() {
        return None;
    }
    if let Some(hex) = v.strip_prefix('#') {
        let byte = |s: &str| u8::from_str_radix(s, 16).ok();
        return match hex.len() {
            2 => byte(hex).map(|g| (g, g, g)),
            6 => Some((byte(&hex[0..2])?, byte(&hex[2..4])?, byte(&hex[4..6])?)),
            _ => None,
        };
    }
    let parts: Vec<u8> = v
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect();
    if parts.len() == 3 {
        Some((parts[0], parts[1], parts[2]))
    } else {
        None
    }
}

/// btop's truecolor to 256-colour approximation.
pub fn to_256(c: Rgb) -> u8 {
    let (r, g, b) = (c.0 as u32, c.1 as u32, c.2 as u32);
    if r / 11 == g / 11 && g / 11 == b / 11 {
        (232 + (r / 11).min(23)) as u8
    } else {
        let q = |v: u32| (v as f64 / 51.0).round() as u32;
        (16 + 36 * q(r) + 6 * q(g) + q(b)) as u8
    }
}

fn escape(c: Option<Rgb>, truecolor: bool, depth: u8) -> String {
    match c {
        None => format!("\x1b[{}m", if depth == 38 { 39 } else { 49 }),
        Some(rgb) if truecolor => format!("\x1b[{};2;{};{};{}m", depth, rgb.0, rgb.1, rgb.2),
        Some(rgb) => format!("\x1b[{};5;{}m", depth, to_256(rgb)),
    }
}

/// 101 colours from start over mid to end, as btop builds its gradients.
pub fn gradient(start: Rgb, mid: Option<Rgb>, end: Rgb) -> Vec<Rgb> {
    let lerp = |a: Rgb, b: Rgb, t: f64| -> Rgb {
        let f = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
        (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
    };
    (0..=100)
        .map(|i| match mid {
            Some(m) if i <= 50 => lerp(start, m, i as f64 / 50.0),
            Some(m) => lerp(m, end, (i - 50) as f64 / 50.0),
            None => lerp(start, end, i as f64 / 100.0),
        })
        .collect()
}

pub struct Theme {
    pub name: String,
    fg: HashMap<String, String>,
    bg: HashMap<String, String>,
    grads: HashMap<String, Vec<String>>,
    reset: String,
}

impl Theme {
    pub fn new(name: &str, overrides: &HashMap<String, String>, truecolor: bool) -> Theme {
        let mut raw: HashMap<String, Option<Rgb>> = DEFAULT_THEME
            .iter()
            .map(|(k, v)| (k.to_string(), parse_color(v)))
            .collect();
        for (k, v) in overrides {
            raw.insert(k.clone(), parse_color(v));
        }
        let mut fg = HashMap::new();
        let mut bg = HashMap::new();
        for (k, v) in &raw {
            fg.insert(k.clone(), escape(*v, truecolor, 38));
            bg.insert(k.clone(), escape(*v, truecolor, 48));
        }
        let mut grads = HashMap::new();
        for g in GRADIENTS {
            let get = |s: &str| raw.get(&format!("{g}_{s}")).copied().flatten();
            let start = get("start").unwrap_or((0x80, 0x80, 0x80));
            let end = get("end").unwrap_or(start);
            let steps = gradient(start, get("mid"), end)
                .into_iter()
                .map(|c| escape(Some(c), truecolor, 38))
                .collect();
            grads.insert(g.to_string(), steps);
        }
        // btop resets to the main colours, not to the terminal defaults.
        let reset = format!(
            "\x1b[0m{}{}",
            fg.get("main_fg").cloned().unwrap_or_default(),
            bg.get("main_bg").cloned().unwrap_or_default()
        );
        Theme {
            name: name.to_string(),
            fg,
            bg,
            grads,
            reset,
        }
    }

    /// Foreground escape for a theme key.
    pub fn c(&self, key: &str) -> &str {
        self.fg.get(key).map(String::as_str).unwrap_or("")
    }

    /// Background escape for a theme key.
    pub fn b(&self, key: &str) -> &str {
        self.bg.get(key).map(String::as_str).unwrap_or("")
    }

    /// Gradient colour 0..=100.
    pub fn g(&self, name: &str, pos: i64) -> &str {
        let idx = pos.clamp(0, 100) as usize;
        self.grads.get(name).map(|v| v[idx].as_str()).unwrap_or("")
    }

    /// Reset to the main colours.
    pub fn reset(&self) -> &str {
        &self.reset
    }
}

/// Read `theme[key]="value"` lines of a btop theme file.
pub fn parse_theme_file(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("theme[") else {
            continue;
        };
        let Some((key, value)) = rest.split_once("]=") else {
            continue;
        };
        out.insert(
            key.trim().to_string(),
            value.trim().trim_matches('"').to_string(),
        );
    }
    out
}

/// Look a theme up by path or by name in the usual ltop and btop theme folders.
pub fn find_theme(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.eq_ignore_ascii_case("default") {
        return None;
    }
    let direct = Path::new(name);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let file = if name.ends_with(".theme") {
        name.to_string()
    } else {
        format!("{name}.theme")
    };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(cfg) = crate::config::config_dir() {
        dirs.push(cfg.join("ltop").join("themes"));
        dirs.push(cfg.join("btop").join("themes"));
    }
    for d in ["/usr/local/share/btop/themes", "/usr/share/btop/themes"] {
        dirs.push(PathBuf::from(d));
    }
    dirs.into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

pub fn load(name: &str, truecolor: bool) -> Result<Theme, String> {
    match find_theme(name) {
        None if name.is_empty() || name.eq_ignore_ascii_case("default") => {
            Ok(Theme::new("Default", &HashMap::new(), truecolor))
        }
        None => Err(format!("theme '{name}' not found")),
        Some(path) => {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("theme {}: {e}", path.display()))?;
            Ok(Theme::new(name, &parse_theme_file(&text), truecolor))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_parse_like_btop() {
        assert_eq!(parse_color("#cc"), Some((0xcc, 0xcc, 0xcc)));
        assert_eq!(parse_color("#b54040"), Some((0xb5, 0x40, 0x40)));
        assert_eq!(parse_color("\"10 20 30\""), Some((10, 20, 30)));
        assert_eq!(parse_color(""), None);
    }

    #[test]
    fn gradient_has_101_steps_and_hits_the_ends() {
        let g = gradient((0, 0, 0), Some((100, 100, 100)), (200, 0, 0));
        assert_eq!(g.len(), 101);
        assert_eq!(g[0], (0, 0, 0));
        assert_eq!(g[50], (100, 100, 100));
        assert_eq!(g[100], (200, 0, 0));
    }

    #[test]
    fn theme_files_are_read() {
        let t = parse_theme_file("# c\ntheme[main_bg]=\"#101010\"\ntheme[cpu_box]=\"#ff0000\"\n");
        assert_eq!(t.get("cpu_box").map(String::as_str), Some("#ff0000"));
        let theme = Theme::new("x", &t, true);
        assert_eq!(theme.c("cpu_box"), "\x1b[38;2;255;0;0m");
        assert_eq!(theme.b("main_bg"), "\x1b[48;2;16;16;16m");
    }

    #[test]
    fn grey_maps_to_the_grey_ramp() {
        assert_eq!(to_256((0x40, 0x40, 0x40)), 237);
        assert_eq!(to_256((255, 0, 0)), 196);
    }
}
