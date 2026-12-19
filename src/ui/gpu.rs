// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// The gpu box (key 5), after btop's Gpu::draw (Apache-2.0, see NOTICE), with
// one line per GPU of the landscape instead of one box per local GPU.

use super::{App, Rect};
use crate::draw::{self, create_box, fit, graph, humanize, meter, mv, rjust, BoxSpec, GraphSpec};

pub fn draw(app: &App, r: Rect) -> String {
    let t = &app.theme;
    let box_c = t.c("cpu_box");
    let mut out = create_box(
        t,
        &BoxSpec {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            line_color: box_c,
            fill: true,
            title: "gpu",
            title2: "",
            num: 5,
        },
        app.cfg.general.rounded_corners,
    );
    let w = r.w - 2;
    let name_w = 22;
    // name | util meter pct | graph | mem meter used/total | temp | power meter W
    let rest = w - name_w - 4 - 6 - 16 - 6 - 12;
    let mw = (rest / 4).clamp(3, 20);
    let gw = (rest - 3 * mw).max(0);
    for (i, g) in app.snap.gpus.iter().enumerate() {
        let y = r.y + 1 + i as i32;
        if y > r.y + r.h - 2 {
            break;
        }
        let util = g.util.unwrap_or(0.0).round() as i64;
        let mem_pct = match (g.mem_used, g.mem_total) {
            (Some(u), Some(tot)) if tot > 0.0 => (u * 100.0 / tot).round() as i64,
            _ => 0,
        };
        let mem_txt = match (g.mem_used, g.mem_total) {
            (Some(u), Some(tot)) => format!(
                "{}/{}",
                humanize(u, true, false, false),
                humanize(tot, true, false, false)
            ),
            _ => "-".into(),
        };
        let pwr_pct = match (g.power, g.power_limit) {
            (Some(p), Some(l)) if l > 0.0 => (p * 100.0 / l).round() as i64,
            _ => 0,
        };
        let hist: Vec<i64> = app
            .hist
            .gpu
            .get(&g.key)
            .map(|d| d.iter().copied().collect())
            .unwrap_or_default();
        out.push_str(&mv(y, r.x + 1));
        out.push_str(&format!(
            "{}{}{}",
            t.c("title"),
            fit(
                &format!("{} {}", g.host, g.name.replace("NVIDIA ", "")),
                name_w as usize
            ),
            meter(t, mw, "cpu", util, false)
        ));
        out.push_str(&format!(
            "{}{}",
            t.g("cpu", util),
            rjust(&format!("{util}%"), 5)
        ));
        out.push(' ');
        out.push_str(&graph(
            t,
            &GraphSpec {
                width: gw,
                height: 1,
                gradient: "cpu",
                symbol: app.symbol,
                invert: false,
                no_zero: false,
                max_value: 0,
            },
            &hist,
        ));
        out.push_str(&format!(
            " {}{}",
            meter(t, mw, "used", mem_pct, false),
            t.c("main_fg")
        ));
        out.push_str(&rjust(&mem_txt, 12));
        out.push_str(&match g.temp {
            Some(v) => format!(
                "{}{}",
                t.g("temp", v.round() as i64),
                rjust(&format!("{v:.0}°C"), 6)
            ),
            None => rjust("-", 6),
        });
        out.push(' ');
        out.push_str(&meter(t, mw, "cpu", pwr_pct, false));
        out.push_str(&format!(
            "{}{}",
            t.c("main_fg"),
            rjust(
                &g.power
                    .map(|p| format!("{p:.0}W"))
                    .unwrap_or_else(|| "-".into()),
                5
            )
        ));
        out.push_str(draw::UNBOLD);
    }
    out
}
