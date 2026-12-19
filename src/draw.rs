// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// Drawing primitives ported from btop's Draw namespace (btop_draw.cpp,
// Copyright 2021 Aristocratos, Apache-2.0): box outlines, titles, meters,
// braille/block/tty graphs and the number humanizer. See NOTICE.

use crate::theme::Theme;

pub const H_LINE: &str = "─";
pub const V_LINE: &str = "│";
pub const LEFT_UP: &str = "┌";
pub const RIGHT_UP: &str = "┐";
pub const LEFT_DOWN: &str = "└";
pub const RIGHT_DOWN: &str = "┘";
pub const ROUND_LEFT_UP: &str = "╭";
pub const ROUND_RIGHT_UP: &str = "╮";
pub const ROUND_LEFT_DOWN: &str = "╰";
pub const ROUND_RIGHT_DOWN: &str = "╯";
pub const TITLE_LEFT: &str = "┐";
pub const TITLE_RIGHT: &str = "┌";
pub const TITLE_LEFT_DOWN: &str = "┘";
pub const TITLE_RIGHT_DOWN: &str = "└";
pub const DIV_UP: &str = "┬";
pub const DIV_DOWN: &str = "┴";
pub const METER: &str = "■";
pub const UP: &str = "▲";
pub const DOWN: &str = "▼";
pub const LEFT: &str = "‹";
pub const RIGHT: &str = "›";
pub const SUPERSCRIPT: [&str; 10] = ["⁰", "¹", "²", "³", "⁴", "⁵", "⁶", "⁷", "⁸", "⁹"];

pub const BOLD: &str = "\x1b[1m";
pub const UNBOLD: &str = "\x1b[22m";

const BRAILLE_UP: [&str; 25] = [
    " ", "⢀", "⢠", "⢰", "⢸", "⡀", "⣀", "⣠", "⣰", "⣸", "⡄", "⣄", "⣤", "⣴", "⣼", "⡆", "⣆", "⣦", "⣶",
    "⣾", "⡇", "⣇", "⣧", "⣷", "⣿",
];
const BRAILLE_DOWN: [&str; 25] = [
    " ", "⠈", "⠘", "⠸", "⢸", "⠁", "⠉", "⠙", "⠹", "⢹", "⠃", "⠋", "⠛", "⠻", "⢻", "⠇", "⠏", "⠟", "⠿",
    "⢿", "⡇", "⡏", "⡟", "⡿", "⣿",
];
const BLOCK_UP: [&str; 25] = [
    " ", "▗", "▗", "▐", "▐", "▖", "▄", "▄", "▟", "▟", "▖", "▄", "▄", "▟", "▟", "▌", "▙", "▙", "█",
    "█", "▌", "▙", "▙", "█", "█",
];
const BLOCK_DOWN: [&str; 25] = [
    " ", "▝", "▝", "▐", "▐", "▘", "▀", "▀", "▜", "▜", "▘", "▀", "▀", "▜", "▜", "▌", "▛", "▛", "█",
    "█", "▌", "▛", "▛", "█", "█",
];
const TTY_UP: [&str; 25] = [
    " ", "░", "░", "▒", "▒", "░", "░", "▒", "▒", "█", "░", "▒", "▒", "▒", "█", "▒", "▒", "▒", "█",
    "█", "▒", "█", "█", "█", "█",
];
const TTY_DOWN: [&str; 25] = [
    " ", "░", "░", "▒", "▒", "░", "░", "▒", "▒", "█", "░", "▒", "▒", "▒", "█", "▒", "▒", "▒", "█",
    "█", "▒", "█", "█", "█", "█",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphSymbol {
    Braille,
    Block,
    Tty,
}

impl GraphSymbol {
    pub fn parse(s: &str) -> GraphSymbol {
        match s {
            "block" => GraphSymbol::Block,
            "tty" => GraphSymbol::Tty,
            _ => GraphSymbol::Braille,
        }
    }

    fn table(self, invert: bool) -> &'static [&'static str; 25] {
        match (self, invert) {
            (GraphSymbol::Braille, false) => &BRAILLE_UP,
            (GraphSymbol::Braille, true) => &BRAILLE_DOWN,
            (GraphSymbol::Block, false) => &BLOCK_UP,
            (GraphSymbol::Block, true) => &BLOCK_DOWN,
            (GraphSymbol::Tty, false) => &TTY_UP,
            (GraphSymbol::Tty, true) => &TTY_DOWN,
        }
    }
}

/// Cursor movements, 1-based like btop's Mv namespace.
pub fn mv(line: i32, col: i32) -> String {
    format!("\x1b[{};{}f", line.max(1), col.max(1))
}
pub fn mv_r(n: i32) -> String {
    if n > 0 {
        format!("\x1b[{n}C")
    } else {
        String::new()
    }
}
pub fn mv_l(n: i32) -> String {
    if n > 0 {
        format!("\x1b[{n}D")
    } else {
        String::new()
    }
}
pub fn mv_d(n: i32) -> String {
    if n > 0 {
        format!("\x1b[{n}B")
    } else {
        String::new()
    }
}

/// Number of terminal cells of a string without escape sequences.
pub fn width(s: &str) -> usize {
    let mut n = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c2 in chars.by_ref() {
                if c2.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            n += 1;
        }
    }
    n
}

/// Cut or pad (right) plain text to exactly `w` cells.
pub fn fit(s: &str, w: usize) -> String {
    let count = s.chars().count();
    if count > w {
        s.chars().take(w).collect()
    } else {
        format!("{s}{}", " ".repeat(w - count))
    }
}

/// Cut plain text to at most `w` cells.
pub fn cut(s: &str, w: usize) -> String {
    s.chars().take(w).collect()
}

/// Right-align plain text in `w` cells, cutting from the left if too long.
pub fn rjust(s: &str, w: usize) -> String {
    let count = s.chars().count();
    if count >= w {
        s.chars().skip(count - w).collect()
    } else {
        format!("{}{s}", " ".repeat(w - count))
    }
}

pub struct BoxSpec<'a> {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub line_color: &'a str,
    pub fill: bool,
    pub title: &'a str,
    pub title2: &'a str,
    pub num: usize,
}

/// btop's createBox: outline, optional fill, numbered title on top, second title at the bottom.
pub fn create_box(t: &Theme, b: &BoxSpec, rounded: bool) -> String {
    if b.w < 2 || b.h < 2 {
        return String::new();
    }
    let line_color = if b.line_color.is_empty() {
        t.c("div_line")
    } else {
        b.line_color
    };
    let (lu, ru, ld, rd) = if rounded {
        (
            ROUND_LEFT_UP,
            ROUND_RIGHT_UP,
            ROUND_LEFT_DOWN,
            ROUND_RIGHT_DOWN,
        )
    } else {
        (LEFT_UP, RIGHT_UP, LEFT_DOWN, RIGHT_DOWN)
    };
    let mut out = String::with_capacity((b.w * b.h) as usize * 2);
    out.push_str(t.reset());
    out.push_str(line_color);
    for row in [b.y, b.y + b.h - 1] {
        out.push_str(&mv(row, b.x));
        out.push_str(&H_LINE.repeat((b.w - 1) as usize));
    }
    for row in (b.y + 1)..(b.y + b.h - 1) {
        out.push_str(&mv(row, b.x));
        out.push_str(V_LINE);
        if b.fill {
            out.push_str(&" ".repeat((b.w - 2) as usize));
        } else {
            out.push_str(&mv_r(b.w - 2));
        }
        out.push_str(V_LINE);
    }
    out.push_str(&format!(
        "{}{lu}{}{ru}{}{ld}{}{rd}",
        mv(b.y, b.x),
        mv(b.y, b.x + b.w - 1),
        mv(b.y + b.h - 1, b.x),
        mv(b.y + b.h - 1, b.x + b.w - 1)
    ));
    if !b.title.is_empty() {
        let numbering = if b.num == 0 {
            String::new()
        } else {
            format!("{}{}", t.c("hi_fg"), SUPERSCRIPT[b.num.min(9)])
        };
        out.push_str(&format!(
            "{}{TITLE_LEFT}{BOLD}{numbering}{}{}{UNBOLD}{line_color}{TITLE_RIGHT}",
            mv(b.y, b.x + 2),
            t.c("title"),
            b.title
        ));
    }
    if !b.title2.is_empty() {
        out.push_str(&format!(
            "{}{TITLE_LEFT_DOWN}{BOLD}{}{}{UNBOLD}{line_color}{TITLE_RIGHT_DOWN}",
            mv(b.y + b.h - 1, b.x + 2),
            t.c("title"),
            b.title2
        ));
    }
    out.push_str(t.reset());
    out
}

/// A small title button on a box border: ┐text┌, highlighting the first `hi` characters as key hint.
pub fn title_button(t: &Theme, box_color: &str, text: &str, hi: usize, bottom: bool) -> String {
    let (l, r) = if bottom {
        (TITLE_LEFT_DOWN, TITLE_RIGHT_DOWN)
    } else {
        (TITLE_LEFT, TITLE_RIGHT)
    };
    let head: String = text.chars().take(hi).collect();
    let tail: String = text.chars().skip(hi).collect();
    format!(
        "{box_color}{l}{BOLD}{}{head}{UNBOLD}{}{tail}{box_color}{r}",
        t.c("hi_fg"),
        t.c("title")
    )
}

/// A title button whose key letter (at char position `key`) is highlighted; bold when active.
pub fn key_button(t: &Theme, box_color: &str, text: &str, key: usize, active: bool) -> String {
    let mut out = format!("{box_color}{TITLE_LEFT}{}", if active { BOLD } else { "" });
    for (i, ch) in text.chars().enumerate() {
        out.push_str(if i == key { t.c("hi_fg") } else { t.c("title") });
        out.push(ch);
    }
    out.push_str(&format!("{UNBOLD}{box_color}{TITLE_RIGHT}"));
    out
}

/// btop's Meter: `width` squares coloured along a gradient up to `value` percent.
pub fn meter(t: &Theme, width: i32, gradient: &str, value: i64, invert: bool) -> String {
    if width < 1 {
        return String::new();
    }
    let value = value.clamp(0, 100);
    let mut out = String::new();
    for i in 1..=width {
        let y = (i as f64 * 100.0 / width as f64).round() as i64;
        if value >= y {
            out.push_str(t.g(gradient, if invert { 100 - y } else { y }));
            out.push_str(METER);
        } else {
            out.push_str(t.c("meter_bg"));
            out.push_str(&METER.repeat((width + 1 - i) as usize));
            break;
        }
    }
    out.push_str(t.reset());
    out
}

pub struct GraphSpec<'a> {
    pub width: i32,
    pub height: i32,
    pub gradient: &'a str,
    pub symbol: GraphSymbol,
    pub invert: bool,
    pub no_zero: bool,
    /// Values are scaled to percent of this maximum; 0 means they already are percent.
    pub max_value: i64,
}

/// btop's Graph, rendered statelessly from the newest `2 * width` values (one braille
/// character holds two samples). The cursor must sit at the top-left cell; rows are
/// joined with relative moves, as in btop.
pub fn graph(t: &Theme, g: &GraphSpec, data: &[i64]) -> String {
    if g.width < 1 || g.height < 1 {
        return String::new();
    }
    let tty = g.symbol == GraphSymbol::Tty;
    let per_cell = if tty { 1 } else { 2 };
    let want = (g.width * per_cell) as usize;
    let mut values: Vec<i64> = data[data.len().saturating_sub(want)..]
        .iter()
        .map(|&v| {
            if g.max_value > 0 {
                (v * 100 / g.max_value).clamp(0, 100)
            } else {
                v.clamp(0, 100)
            }
        })
        .collect();
    if !tty && values.len() % 2 == 1 {
        values.insert(0, 0);
    }
    let cells = values.len() / per_cell as usize;
    let pad = (g.width as usize).saturating_sub(cells);
    let table = g.symbol.table(g.invert);
    let mod_ = if g.height == 1 { 0.3 } else { 0.1 };
    let mut rows: Vec<String> = vec![String::new(); g.height as usize];
    for row in rows.iter_mut() {
        row.push_str(&" ".repeat(pad));
    }
    for c in 0..cells {
        let (left, right) = if tty {
            (values[c], values[c])
        } else {
            (values[2 * c], values[2 * c + 1])
        };
        for horizon in 0..g.height {
            let cur_high = if g.height > 1 {
                (100.0 * (g.height - horizon) as f64 / g.height as f64).round() as i64
            } else {
                100
            };
            let cur_low = if g.height > 1 {
                (100.0 * (g.height - (horizon + 1)) as f64 / g.height as f64).round() as i64
            } else {
                0
            };
            let clamp_min = if g.no_zero && horizon == g.height - 1 {
                1
            } else {
                0
            };
            let level = |value: i64| -> usize {
                if value >= cur_high {
                    4
                } else if value <= cur_low {
                    clamp_min
                } else {
                    (((value - cur_low) as f64 * 4.0 / (cur_high - cur_low) as f64 + mod_).round()
                        as i64)
                        .clamp(clamp_min as i64, 4) as usize
                }
            };
            let (a, b) = (level(left), level(right));
            let row = &mut rows[horizon as usize];
            if g.height == 1 {
                if a + b == 0 {
                    row.push(' ');
                } else {
                    row.push_str(t.g(g.gradient, left.max(right)));
                    row.push_str(table[a * 5 + b]);
                }
            } else {
                row.push_str(table[a * 5 + b]);
            }
        }
    }
    let mut out = String::new();
    if g.height == 1 {
        out.push_str(&rows[0]);
    } else {
        for i in 1..=g.height {
            if i > 1 {
                out.push_str(&mv_d(1));
                out.push_str(&mv_l(g.width));
            }
            let color_pos = if g.invert {
                (i * 100 / g.height) as i64
            } else {
                (100 - (i - 1) * 100 / g.height) as i64
            };
            out.push_str(t.g(g.gradient, color_pos));
            let idx = if g.invert { g.height - i } else { i - 1 };
            out.push_str(&rows[idx as usize]);
        }
    }
    out.push_str(t.reset());
    out
}

/// btop's floating_humanizer: bytes (or bits) with binary units, three significant digits.
pub fn humanize(value: f64, shorten: bool, per_second: bool, bits: bool) -> String {
    const BYTE: [&str; 7] = ["Byte", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    const BIT: [&str; 7] = ["bit", "Kib", "Mib", "Gib", "Tib", "Pib", "Eib"];
    let mut v = if bits { value * 8.0 } else { value };
    if !v.is_finite() || v < 0.0 {
        v = 0.0;
    }
    let step = if bits { 1000.0 } else { 1024.0 };
    let mut idx = 0;
    while v >= 1000.0 && idx < 6 {
        v /= step;
        idx += 1;
    }
    let units = if bits { &BIT } else { &BYTE };
    let num = if idx == 0 {
        format!("{}", v.round() as i64)
    } else if shorten {
        if v < 10.0 {
            format!("{v:.1}")
        } else {
            format!("{}", v.round() as i64)
        }
    } else if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{}", v.round() as i64)
    };
    let unit = if shorten {
        units[idx].chars().next().unwrap_or('B').to_string()
    } else {
        units[idx].to_string()
    };
    let suffix = match (per_second, bits) {
        (false, _) => "",
        (true, true) => "ps",
        (true, false) => "/s",
    };
    if shorten {
        format!("{num}{unit}{suffix}")
    } else {
        format!("{num} {unit}{suffix}")
    }
}

/// Uptime in btop's style: "12d 03:04" or "03:04:05".
pub fn sec_to_dhms(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (d, h, m, sec) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}:{m:02}")
    } else {
        format!("{h:02}:{m:02}:{sec:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn plain() -> Theme {
        Theme::new("t", &HashMap::new(), true)
    }

    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars();
        while let Some(c) = it.next() {
            if c == '\x1b' {
                for c2 in it.by_ref() {
                    if c2.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn humanizer_matches_btop_style() {
        assert_eq!(humanize(512.0, false, false, false), "512 Byte");
        assert_eq!(humanize(1536.0, false, false, false), "1.50 KiB");
        assert_eq!(humanize(1536.0, true, false, false), "1.5K");
        assert_eq!(humanize(52_428_800.0, false, true, false), "50.0 MiB/s");
        assert_eq!(humanize(125_000.0, false, true, true), "1.00 Mibps");
    }

    #[test]
    fn meter_fills_proportionally() {
        let t = plain();
        let m = strip(&meter(&t, 10, "cpu", 50, false));
        assert_eq!(m.chars().count(), 10);
        assert_eq!(width(&meter(&t, 10, "cpu", 100, false)), 10);
    }

    #[test]
    fn full_braille_graph_is_solid() {
        let t = plain();
        let spec = GraphSpec {
            width: 3,
            height: 1,
            gradient: "cpu",
            symbol: GraphSymbol::Braille,
            invert: false,
            no_zero: false,
            max_value: 0,
        };
        assert_eq!(strip(&graph(&t, &spec, &[100; 6])), "⣿⣿⣿");
        assert_eq!(strip(&graph(&t, &spec, &[0; 6])), "   ");
        // fewer samples than cells: left padded
        assert_eq!(strip(&graph(&t, &spec, &[100, 100])), "  ⣿");
    }

    #[test]
    fn graph_rows_have_the_requested_width() {
        let t = plain();
        let spec = GraphSpec {
            width: 7,
            height: 3,
            gradient: "cpu",
            symbol: GraphSymbol::Block,
            invert: true,
            no_zero: true,
            max_value: 1000,
        };
        let out = graph(&t, &spec, &[0, 250, 500, 1000, 2000]);
        assert_eq!(width(&out), 21);
    }

    #[test]
    fn text_helpers() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 3), "abc");
        assert_eq!(rjust("42", 4), "  42");
        assert_eq!(sec_to_dhms(90061.0), "1d 01:01");
        assert_eq!(sec_to_dhms(3725.0), "01:02:05");
        assert_eq!(width("\x1b[1mab\x1b[0m"), 2);
    }
}
