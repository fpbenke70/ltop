// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors

//! Key overview, opened with m, h, ? or F1 (btop's help menu).

use super::App;
use crate::draw::{self, create_box, fit, mv, BoxSpec};

const KEYS: &[(&str, &str)] = &[
    ("m, h, ?, F1", "Show this help"),
    ("q, Ctrl-C", "Quit"),
    ("1 2 3 4 5", "Toggle cpu, mem, net, proc, gpu box"),
    ("+ / -", "Update interval +/- 500 ms"),
    ("Up, Down", "Select host"),
    ("PgUp, PgDn", "Jump 10 hosts"),
    ("Home, End", "First, last host"),
    ("Enter", "Show / hide host details"),
    ("Esc", "Close details, clear selection"),
    ("Left, Right", "Change sort column"),
    ("r", "Reverse sort"),
    ("e", "Tree view (group hosts)"),
    ("f, /", "Filter hosts by name or group"),
    ("Delete", "Clear filter"),
    ("b, n", "Previous / next network source"),
];

pub fn draw(app: &App) -> String {
    let t = &app.theme;
    let w = 60.min(app.w - 4);
    let h = (KEYS.len() as i32 + 7).min(app.h - 2);
    let x = (app.w - w) / 2 + 1;
    let y = (app.h - h) / 2 + 1;
    let mut out = create_box(
        t,
        &BoxSpec {
            x,
            y,
            w,
            h,
            line_color: t.c("hi_fg"),
            fill: true,
            title: "help",
            title2: "",
            num: 0,
        },
        app.cfg.general.rounded_corners,
    );
    let head = format!(
        "ltop {} – the landscape in btop's clothes",
        env!("CARGO_PKG_VERSION")
    );
    out.push_str(&format!(
        "{}{}{}{}{}",
        mv(y + 1, x + 2),
        t.c("title"),
        draw::BOLD,
        draw::cut(&head, (w - 4) as usize),
        draw::UNBOLD
    ));
    for (i, (k, d)) in KEYS.iter().enumerate() {
        let yy = y + 4 + i as i32;
        if yy > y + h - 3 {
            break;
        }
        out.push_str(&format!(
            "{}{}{}{}{}",
            mv(yy, x + 2),
            t.c("hi_fg"),
            fit(k, 14),
            t.c("main_fg"),
            draw::cut(d, (w - 18) as usize)
        ));
    }
    out.push_str(&format!(
        "{}{}{}",
        mv(y + 2, x + 2),
        t.c("graph_text"),
        draw::cut(
            &format!("theme {}, {}", t.name, app.cfg.general.prometheus_url),
            (w - 4) as usize
        )
    ));
    out.push_str(&format!(
        "{}{}{}",
        mv(y + h - 2, x + 2),
        t.c("graph_text"),
        draw::cut(
            "Read-only: ltop never changes a host. Any key closes.",
            (w - 4) as usize
        )
    ));
    out
}
