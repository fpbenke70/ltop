// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// The net box after btop's Net::draw (Apache-2.0, see NOTICE): download graph
// on top, upload graph inverted below, an inner box with rate, top and total.
// Instead of network interfaces, b/n switch between network sources: the
// configured uplinks, the sum over all hosts, and every single host.

use super::{App, Rect};
use crate::draw::{self, create_box, graph, humanize, mv, BoxSpec, GraphSpec};

pub fn draw(app: &App, r: Rect) -> String {
    let t = &app.theme;
    let s = &app.snap;
    let box_c = t.c("net_box");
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
            title: "net",
            title2: "",
            num: 3,
        },
        rounded,
    );
    let name = if s.nets.iter().any(|n| n.name == app.net_sel) {
        app.net_sel.clone()
    } else {
        s.nets.first().map(|n| n.name.clone()).unwrap_or_default()
    };
    let rate = s.nets.iter().find(|n| n.name == name);

    // Interface selector: ┐‹b name n›┌
    let label = draw::cut(&name, 16);
    let lw = label.chars().count() as i32;
    out.push_str(&format!(
        "{}{box_c}{}{}{}{}b {}{}{} n{}{}{box_c}{}",
        mv(r.y, r.x + r.w - lw - 9),
        draw::TITLE_LEFT,
        draw::BOLD,
        t.c("hi_fg"),
        draw::LEFT,
        t.c("title"),
        label,
        t.c("hi_fg"),
        draw::RIGHT,
        draw::UNBOLD,
        draw::TITLE_RIGHT
    ));

    let b_w = if r.w > 45 { 27 } else { 19 };
    let b_h = if r.h > 10 {
        9 - if r.h <= 12 { 2 } else { 0 }
    } else {
        r.h - 2
    };
    let b_x = r.x + r.w - b_w - 1;
    let b_y = r.y + (r.h - 2) / 2 - b_h / 2 + 1;
    out.push_str(&create_box(
        t,
        &BoxSpec {
            x: b_x,
            y: b_y,
            w: b_w,
            h: b_h,
            line_color: "",
            fill: false,
            title: "download",
            title2: "upload",
            num: 0,
        },
        rounded,
    ));

    let gw = r.w - b_w - 3;
    let gh = r.h - 2;
    let up_h = (gh + 1) / 2;
    let down_h = gh - up_h;
    let empty = Default::default();
    let rx_hist = app.hist.net_rx.get(&name).unwrap_or(&empty);
    let tx_hist = app.hist.net_tx.get(&name).unwrap_or(&empty);
    let window = (gw.max(1) * 2) as usize;
    let auto_max = |h: &std::collections::VecDeque<i64>| {
        h.iter()
            .rev()
            .take(window)
            .copied()
            .max()
            .unwrap_or(0)
            .max(10 * 1024)
    };
    let (rx_max, tx_max) = (auto_max(rx_hist), auto_max(tx_hist));
    for (dir, hist, max, y, h, invert) in [
        ("download", rx_hist, rx_max, r.y + 1, up_h, false),
        ("upload", tx_hist, tx_max, r.y + 1 + up_h, down_h, true),
    ] {
        if h < 1 {
            continue;
        }
        let data: Vec<i64> = hist.iter().copied().collect();
        out.push_str(&mv(y, r.x + 1));
        out.push_str(&graph(
            t,
            &GraphSpec {
                width: gw,
                height: h,
                gradient: dir,
                symbol: app.symbol,
                invert,
                no_zero: true,
                max_value: max,
            },
            &data,
        ));
        let label_y = if invert { y + h - 1 } else { y };
        out.push_str(&format!(
            "{}{}{}",
            mv(label_y, r.x + 1),
            t.c("graph_text"),
            humanize(max as f64, true, true, false)
        ));
    }

    // Inner box text: rate (bits), top, total; download from the top, upload below.
    let rows = ((b_h - 2) / 2).clamp(1, 3);
    let iw = (b_w - 2) as usize;
    let top_rx = app.hist.net_top_rx.get(&name).copied().unwrap_or(0.0);
    let top_tx = app.hist.net_top_tx.get(&name).copied().unwrap_or(0.0);
    let tot_rx = app.hist.net_total_rx.get(&name).copied().unwrap_or(0.0);
    let tot_tx = app.hist.net_total_tx.get(&name).copied().unwrap_or(0.0);
    for (k, (sym, grad, now, top, total)) in [
        (
            draw::DOWN,
            "download",
            rate.map(|n| n.rx).unwrap_or(0.0),
            top_rx,
            tot_rx,
        ),
        (
            draw::UP,
            "upload",
            rate.map(|n| n.tx).unwrap_or(0.0),
            top_tx,
            tot_tx,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y0 = b_y + 1 + k as i32 * rows + if k == 1 && b_h > 2 * rows + 2 { 1 } else { 0 };
        let lines = [
            format!(
                "{} {:<11}{}",
                sym,
                humanize(now, false, true, false),
                if iw > 22 {
                    format!("({})", humanize(now, false, true, true))
                } else {
                    String::new()
                }
            ),
            format!("{} Top:   {}", sym, humanize(top, false, true, false)),
            format!("{} Total: {}", sym, humanize(total, false, false, false)),
        ];
        for (i, line) in lines.iter().take(rows as usize).enumerate() {
            out.push_str(&format!(
                "{}{}{}{}",
                mv(y0 + i as i32, b_x + 1),
                t.g(grad, 100),
                if i == 0 { draw::BOLD } else { "" },
                draw::cut(line, iw)
            ));
            out.push_str(draw::UNBOLD);
        }
    }
    out
}
