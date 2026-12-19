// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// The mem box after btop's Mem::draw (Apache-2.0, see NOTICE): memory of the
// whole landscape on the left, filesystems ("disks") right of a divider.

use super::{App, Rect};
use crate::draw::{
    self, create_box, cut, fit, graph, humanize, meter, mv, rjust, BoxSpec, GraphSpec,
};
use std::collections::VecDeque;

struct Item<'a> {
    name: &'a str,
    bytes: f64,
    pct: i64,
    grad: &'a str,
    hist: &'a VecDeque<i64>,
}

pub fn draw(app: &App, r: Rect) -> String {
    let t = &app.theme;
    let s = &app.snap;
    let box_c = t.c("mem_box");
    let rounded = app.cfg.general.rounded_corners;
    let mut out = create_box(
        t,
        &BoxSpec {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            line_color: box_c,
            fill: true,
            title: "mem",
            title2: "",
            num: 2,
        },
        rounded,
    );
    let show_disks = r.w >= 40;
    let (mem_w, disks_w) = if show_disks {
        let mut m = ((r.w - 3) as f64 / 2.0).ceil() as i32;
        m += m % 2;
        (m, r.w - m - 2)
    } else {
        (r.w - 1, 0)
    };
    let divider = r.x + mem_w;
    if show_disks {
        out.push_str(&format!("{}{}{}", mv(r.y, divider), box_c, draw::DIV_UP));
        out.push_str(&format!("{}{}", mv(r.y + r.h - 1, divider), draw::DIV_DOWN));
        for y in (r.y + 1)..(r.y + r.h - 1) {
            out.push_str(&format!("{}{}", mv(y, divider), draw::V_LINE));
        }
        out.push_str(&format!(
            "{}{}{}{}{}{}{}{}",
            mv(r.y, divider + 2),
            draw::TITLE_LEFT,
            draw::BOLD,
            t.c("title"),
            "disks",
            draw::UNBOLD,
            box_c,
            draw::TITLE_RIGHT
        ));
    }

    // Memory items.
    let m = &s.mem;
    let pct = |v: f64, total: f64| {
        if total > 0.0 {
            (v * 100.0 / total).round() as i64
        } else {
            0
        }
    };
    let mut items = vec![
        Item {
            name: "Used",
            bytes: m.used,
            pct: pct(m.used, m.total),
            grad: "used",
            hist: &app.hist.mem_used,
        },
        Item {
            name: "Available",
            bytes: m.available,
            pct: pct(m.available, m.total),
            grad: "available",
            hist: &app.hist.mem_available,
        },
    ];
    if let Some(c) = m.cached {
        items.push(Item {
            name: "Cached",
            bytes: c,
            pct: pct(c, m.total),
            grad: "cached",
            hist: &app.hist.mem_cached,
        });
    }
    items.push(Item {
        name: "Free",
        bytes: m.free,
        pct: pct(m.free, m.total),
        grad: "free",
        hist: &app.hist.mem_free,
    });
    if m.swap_total > 0.0 {
        items.push(Item {
            name: "Swap",
            bytes: m.swap_used,
            pct: pct(m.swap_used, m.swap_total),
            grad: "used",
            hist: &app.hist.swap_used,
        });
    }
    let x = r.x + 1;
    let w = mem_w - 2;
    let inner_h = r.h - 2;
    out.push_str(&format!(
        "{}{}{}{}{}{}{}",
        mv(r.y + 1, x + 1),
        t.c("title"),
        draw::BOLD,
        "Total:",
        rjust(
            &humanize(m.total, false, false, false),
            (w - 7).max(0) as usize
        ),
        draw::UNBOLD,
        t.reset()
    ));
    let two_lines = inner_h > items.len() as i32 * 2;
    let mut y = r.y + 2;
    for it in &items {
        if y > r.y + r.h - 2 {
            break;
        }
        let value = humanize(it.bytes, !two_lines, false, false);
        if two_lines {
            out.push_str(&format!(
                "{}{}{}{}",
                mv(y, x + 1),
                t.c("main_fg"),
                fit(&format!("{}:", it.name), 10),
                rjust(&value, (w - 11).max(0) as usize)
            ));
            y += 1;
            if y > r.y + r.h - 2 {
                break;
            }
            let gw = w - 6;
            out.push_str(&mv(y, x + 1));
            if app.cfg.general.mem_graphs {
                let data: Vec<i64> = it.hist.iter().copied().collect();
                out.push_str(&graph(
                    t,
                    &GraphSpec {
                        width: gw,
                        height: 1,
                        gradient: it.grad,
                        symbol: app.symbol,
                        invert: false,
                        no_zero: true,
                        max_value: 0,
                    },
                    &data,
                ));
            } else {
                out.push_str(&meter(t, gw, it.grad, it.pct, false));
            }
            out.push_str(&format!(
                "{}{}",
                t.c("main_fg"),
                rjust(&format!("{}%", it.pct), 5)
            ));
        } else {
            let label = fit(&format!("{}:", &it.name[..it.name.len().min(5)]), 6);
            let mw = w - 6 - 5 - 7;
            out.push_str(&format!(
                "{}{}{}{}{}{}",
                mv(y, x + 1),
                t.c("main_fg"),
                label,
                meter(t, mw.max(0), it.grad, it.pct, false),
                t.c("main_fg"),
                rjust(&format!("{}%", it.pct), 5)
            ));
            out.push_str(&rjust(&value, 7));
        }
        y += 1;
    }

    // Disks.
    if show_disks {
        let dx = divider + 1;
        let dw = disks_w - 1;
        let mut fs: Vec<&crate::collect::Fs> = s.fs.iter().collect();
        fs.sort_by(|a, b| a.host.cmp(&b.host).then(a.mount.cmp(&b.mount)));
        let rows = inner_h;
        let two = rows >= fs.len() as i32 * 2;
        let mut y = r.y + 1;
        let shown_n = if two { fs.len() } else { rows.max(0) as usize };
        for (i, f) in fs.iter().enumerate() {
            if i >= shown_n || y > r.y + r.h - 2 {
                break;
            }
            if i + 1 == shown_n && shown_n < fs.len() {
                out.push_str(&format!(
                    "{}{}+{} more",
                    mv(y, dx + 1),
                    t.c("graph_text"),
                    fs.len() - i
                ));
                break;
            }
            let used = if f.size > 0.0 {
                (f.used * 100.0 / f.size).round() as i64
            } else {
                0
            };
            let name = if f.mount.is_empty() {
                f.host.clone()
            } else {
                format!("{} {}", f.host, f.mount)
            };
            let size = humanize(f.size, true, false, false);
            if two {
                out.push_str(&format!(
                    "{}{}{}{}{}",
                    mv(y, dx + 1),
                    t.c("title"),
                    fit(&name, (dw - 1 - size.len() as i32 - 1).max(0) as usize),
                    t.c("main_fg"),
                    rjust(&size, size.len() + 1)
                ));
                y += 1;
                let mw = dw - 1 - 10;
                out.push_str(&format!(
                    "{}{}Used:{}{} {}",
                    mv(y, dx + 1),
                    t.c("main_fg"),
                    rjust(&format!("{used}%"), 5),
                    "",
                    meter(t, mw.max(0), "used", used, false)
                ));
            } else {
                let nw = ((dw - 1) / 2).max(4);
                let mw = dw - 1 - nw - 6;
                out.push_str(&format!(
                    "{}{}{}{}{}{}",
                    mv(y, dx + 1),
                    t.c("main_fg"),
                    fit(&cut(&name, (nw - 1) as usize), nw as usize),
                    meter(t, mw.max(0), "used", used, false),
                    t.c("main_fg"),
                    rjust(&format!("{used}%"), 5)
                ));
            }
            y += 1;
        }
    }
    out
}
