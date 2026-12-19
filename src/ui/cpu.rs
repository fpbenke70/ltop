// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// The cpu box after btop's Cpu::draw (Apache-2.0, see NOTICE): a large graph of
// the total on the left, an inner box on the right with one meter per "core".
// In ltop a core is a host of the landscape.

use super::{App, Rect};
use crate::collect::Status;
use crate::draw::{
    self, create_box, fit, graph, meter, mv, rjust, title_button, BoxSpec, GraphSpec,
};

fn temp_text(t: &crate::theme::Theme, temp: Option<f64>, w: usize) -> String {
    match temp {
        Some(v) if w > 0 => format!(
            "{}{}",
            t.g("temp", v.round() as i64),
            rjust(&format!("{:.0}°C", v), w)
        ),
        _ => " ".repeat(w),
    }
}

/// Narrowest host column: 6 characters of name, a blank and the percentage.
const MIN_COL: i32 = 11;

struct Geometry {
    cols: i32,
    name_w: i32,
    temp_w: i32,
    meter_w: i32,
    avail_rows: i32,
}

impl Geometry {
    fn shows_all(&self, n: i32) -> bool {
        self.cols * self.avail_rows >= n
    }
}

/// Columns and widths of the host list: shrink meters, temperatures, then names.
fn geometry(n: i32, rows: i32, max_b: i32, full_name: i32, show_temp: bool) -> Geometry {
    let avail_rows = rows.max(1);
    let mut cols = ((n + avail_rows - 1) / avail_rows).max(1);
    // btop keeps core meters short so the graph gets the room
    let mut name_w = full_name;
    let mut temp_w = if show_temp { 5 } else { 0 };
    let mut meter_w;
    loop {
        let per_col = (max_b - 2 - (cols - 1)) / cols;
        meter_w = (per_col - name_w - 1 - 4 - temp_w - 1).min(6);
        if meter_w >= 3 {
            break;
        }
        meter_w = 0;
        if name_w + 5 + temp_w <= per_col {
            break;
        }
        if temp_w > 0 {
            temp_w = 0;
        } else if name_w > 6 {
            name_w -= 1;
        } else {
            cols = (cols - 1).max(1);
            if cols == 1 {
                break;
            }
        }
    }
    Geometry {
        cols,
        name_w,
        temp_w,
        meter_w,
        avail_rows,
    }
}

/// Height the cpu box needs to list every host, like btop grows for many cores.
pub fn needed_height(app: &App, w: i32) -> i32 {
    let n = app.snap.hosts.len().max(1) as i32;
    let max_b = w - w / 3;
    let cols = ((max_b - 2) / (MIN_COL + 1)).max(1);
    let gpu = if app.shown.gpu {
        0
    } else {
        app.snap.gpus.len() as i32
    };
    (n + cols - 1) / cols + 4 + 2 + gpu
}

pub fn draw(app: &App, r: Rect) -> String {
    let t = &app.theme;
    let s = &app.snap;
    let cfg = &app.cfg.general;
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
            title: "cpu",
            title2: "",
            num: 1,
        },
        cfg.rounded_corners,
    );

    // Top border: menu, clock in the middle, power and update interval on the right.
    out.push_str(&mv(r.y, r.x + 9));
    out.push_str(&title_button(t, box_c, "menu", 1, false));
    let clock = chrono::Local::now().format("%H:%M:%S").to_string();
    out.push_str(&mv(r.y, r.x + r.w / 2 - clock.len() as i32 / 2 - 1));
    out.push_str(&format!(
        "{box_c}{}{}{}{}{}{box_c}{}",
        draw::TITLE_LEFT,
        draw::BOLD,
        t.c("title"),
        clock,
        draw::UNBOLD,
        draw::TITLE_RIGHT
    ));
    let interval = format!("- {}ms +", app.update_ms);
    let ix = r.x + r.w - interval.chars().count() as i32 - 3;
    out.push_str(&mv(r.y, ix));
    out.push_str(&format!(
        "{box_c}{}{}{}-{} {}ms {}+{}{box_c}{}",
        draw::TITLE_LEFT,
        draw::BOLD,
        t.c("hi_fg"),
        t.c("title"),
        app.update_ms,
        t.c("hi_fg"),
        draw::UNBOLD,
        draw::TITLE_RIGHT
    ));
    // Power, like btop's battery indicator.
    let p = &s.power;
    let mut power = String::new();
    let mut power_w = 0;
    if let Some(w) = p.watts {
        let txt = format!("PWR {:.0}W", w);
        power_w += txt.chars().count();
        power.push_str(&format!("{}{txt}", t.c("title")));
    }
    if let Some(pv) = p.pv {
        let txt = format!(" PV {:.0}W", pv);
        power_w += txt.chars().count();
        power.push_str(&format!("{}{txt}", t.c("title")));
    }
    if let Some(soc) = p.soc {
        let dir = match p.battery_watts {
            Some(b) if b > 5.0 => draw::DOWN,
            Some(b) if b < -5.0 => draw::UP,
            _ => " ",
        };
        let txt = format!(" BAT{dir} {:.0}% ", soc);
        power_w += txt.chars().count() + 10;
        power.push_str(&format!(
            "{}{txt}{}",
            t.c("title"),
            meter(t, 10, "cpu", soc.round() as i64, true)
        ));
    }
    if power_w > 0 && (power_w as i32) + 40 < r.w / 2 {
        out.push_str(&mv(r.y, ix - power_w as i32 - 2));
        out.push_str(&format!(
            "{box_c}{}{}{box_c}{}",
            draw::TITLE_LEFT,
            power,
            draw::TITLE_RIGHT
        ));
    }

    // Inner box geometry, after btop's calcSizes for the cpu box.
    let hosts = &s.hosts;
    let n = hosts.len().max(1) as i32;
    let max_b = r.w - r.w / 3;
    let show_temp = cfg.show_temps && hosts.iter().any(|h| h.temp.is_some());
    let full_name = hosts
        .iter()
        .map(|h| h.name.chars().count())
        .max()
        .unwrap_or(6)
        .clamp(6, 12) as i32;
    let gpus = if app.shown.gpu {
        0
    } else {
        s.gpus.len() as i32
    };
    // GPU lines give way when the hosts need their rows to keep readable names
    let with_gpu = geometry(n, r.h - 2 - 4 - gpus, max_b, full_name, show_temp);
    let without = geometry(n, r.h - 2 - 4, max_b, full_name, show_temp);
    let use_gpu = gpus > 0 && with_gpu.shows_all(n) && with_gpu.name_w >= without.name_w;
    let (g, gpu_lines) = if use_gpu || gpus == 0 {
        (with_gpu, gpus)
    } else {
        (without, 0)
    };
    let Geometry {
        cols,
        name_w,
        temp_w,
        meter_w,
        avail_rows,
    } = g;
    let col_w = name_w + 1 + if meter_w > 0 { meter_w + 1 } else { 0 } + 4 + temp_w;
    let b_w = (cols * col_w + (cols - 1) + 2).max(30).min(r.w - 4);
    let rows_per_col = ((n + cols - 1) / cols).min(avail_rows);
    let b_h = (rows_per_col + 4 + gpu_lines).min(r.h - 2);
    let b_x = r.x + r.w - b_w - 1;
    let b_y = r.y + ((r.h - 2) as f64 / 2.0).ceil() as i32 - (b_h as f64 / 2.0).ceil() as i32 + 1;
    let up = hosts.iter().filter(|h| h.status == Status::Up).count();
    let b_title = draw::cut(
        &format!("{} {}/{} up", cfg.name, up, hosts.len()),
        (b_w - 5) as usize,
    );
    out.push_str(&create_box(
        t,
        &BoxSpec {
            x: b_x,
            y: b_y,
            w: b_w,
            h: b_h,
            line_color: "",
            fill: false,
            title: &b_title,
            title2: "",
            num: 0,
        },
        cfg.rounded_corners,
    ));

    // Graphs: landscape cpu on top, GPU (or memory) below, inverted.
    let gx = r.x + 1;
    let gw = b_x - r.x - 2;
    let gh = r.h - 2;
    let (lower_data, lower_label) = if !s.gpus.is_empty() {
        (&app.hist.gpu_total, "gpu")
    } else {
        (&app.hist.mem_used, "mem")
    };
    let up_h = if gh >= 6 { (gh + 1) / 2 } else { gh };
    let low_h = gh - up_h;
    let data: Vec<i64> = app.hist.cpu_total.iter().copied().collect();
    out.push_str(&mv(r.y + 1, gx));
    out.push_str(&graph(
        t,
        &GraphSpec {
            width: gw,
            height: up_h,
            gradient: "cpu",
            symbol: app.symbol,
            invert: false,
            no_zero: false,
            max_value: 0,
        },
        &data,
    ));
    if low_h > 0 {
        let data: Vec<i64> = lower_data.iter().copied().collect();
        out.push_str(&mv(r.y + 1 + up_h, gx));
        out.push_str(&graph(
            t,
            &GraphSpec {
                width: gw,
                height: low_h,
                gradient: "cpu",
                symbol: app.symbol,
                invert: true,
                no_zero: false,
                max_value: 0,
            },
            &data,
        ));
        out.push_str(&format!(
            "{}{}{}",
            mv(r.y + r.h - 2, gx),
            t.c("graph_text"),
            lower_label
        ));
    }
    out.push_str(&format!("{}{}cpu", mv(r.y + 1, gx), t.c("graph_text")));

    if !s.ok {
        let msg = s.error.clone().unwrap_or_else(|| "no data".into());
        let line1 = "Prometheus not reachable";
        let y = r.y + r.h / 2 - 1;
        out.push_str(&format!(
            "{}{}{}{}{}",
            mv(y, gx + ((gw - line1.len() as i32) / 2).max(0)),
            t.c("hi_fg"),
            draw::BOLD,
            line1,
            draw::UNBOLD
        ));
        let m = draw::cut(&msg, (gw - 2).max(0) as usize);
        out.push_str(&format!(
            "{}{}{}",
            mv(y + 1, gx + ((gw - m.chars().count() as i32) / 2).max(0)),
            t.c("main_fg"),
            m
        ));
    }

    // Inner box: total line, one line per host, GPUs, load.
    let inner_w = b_w - 2;
    let cx = b_x + 1;
    let mut y = b_y + 1;
    let total = s.cpu_total.unwrap_or(0.0).round() as i64;
    let max_temp = hosts
        .iter()
        .filter(|h| h.status == Status::Up)
        .filter_map(|h| h.temp)
        .fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))));
    let tot_meter = inner_w - name_w - 1 - 4 - temp_w - 1;
    out.push_str(&format!(
        "{}{}{}{}{} {}{}{}{}",
        mv(y, cx),
        t.c("main_fg"),
        draw::BOLD,
        fit("Total", name_w as usize),
        draw::UNBOLD,
        meter(t, tot_meter.max(0), "cpu", total, false),
        t.g("cpu", total),
        rjust(&format!("{total}%"), 5),
        temp_text(t, max_temp, temp_w as usize)
    ));
    y += 1;
    for (i, h) in hosts.iter().enumerate() {
        let i = i as i32;
        if i >= rows_per_col * cols {
            break;
        }
        let (col, row) = (i / rows_per_col, i % rows_per_col);
        let x = cx + col * (col_w + 1);
        out.push_str(&mv(y + row, x));
        let name = fit(&h.name, name_w as usize);
        if h.status != Status::Up {
            let rest = (col_w - name_w - 1) as usize;
            let word = if rest >= 5 {
                h.status.label()
            } else if h.status == Status::Sleep {
                "zz"
            } else {
                "off"
            };
            out.push_str(&format!(
                "{}{} {}",
                t.c("inactive_fg"),
                name,
                rjust(word, rest)
            ));
            continue;
        }
        let v = h.cpu.unwrap_or(0.0).round() as i64;
        out.push_str(&format!("{}{} ", t.c("main_fg"), name));
        if meter_w > 0 {
            out.push_str(&meter(t, meter_w, "cpu", v, false));
            out.push(' ');
        }
        let pct = if h.cpu.is_some() {
            format!("{v}%")
        } else {
            "-".into()
        };
        out.push_str(&format!("{}{}", t.g("cpu", v), rjust(&pct, 4)));
        out.push_str(&temp_text(t, h.temp, temp_w as usize));
    }
    y += rows_per_col;
    if gpu_lines > 0 {
        for g in &s.gpus {
            if y >= b_y + b_h - 2 {
                break;
            }
            let v = g.util.unwrap_or(0.0).round() as i64;
            let pw = g.power.map(|p| format!(" {:.0}W", p)).unwrap_or_default();
            let mw = inner_w - name_w - 1 - 4 - temp_w - 1 - pw.chars().count() as i32;
            let label = fit(
                &g.name.replace("NVIDIA ", "").replace("Tesla ", ""),
                name_w as usize,
            );
            out.push_str(&format!(
                "{}{}{} {}{}{}{}{}{}",
                mv(y, cx),
                t.c("main_fg"),
                label,
                meter(t, mw.max(0), "cpu", v, false),
                t.g("cpu", v),
                rjust(&format!("{v}%"), 5),
                temp_text(t, g.temp, temp_w as usize),
                t.c("main_fg"),
                pw
            ));
            y += 1;
        }
    }
    // Load: summed over all hosts, as "the landscape's load".
    let mut load = [0.0f64; 3];
    for h in hosts.iter().filter(|h| h.status == Status::Up) {
        for (k, l) in h.load.iter().enumerate() {
            load[k] += l.unwrap_or(0.0);
        }
    }
    let load_line = format!("Load AVG:{:>7.2}{:>7.2}{:>7.2}", load[0], load[1], load[2]);
    out.push_str(&format!(
        "{}{}{}",
        mv(b_y + b_h - 2, cx),
        t.c("main_fg"),
        draw::cut(&load_line, inner_w.max(0) as usize)
    ));
    let cores = format!("{} cores", s.cores_total);
    if load_line.len() as i32 + cores.len() as i32 + 1 < inner_w {
        out.push_str(&format!(
            "{}{}{}",
            mv(b_y + b_h - 2, cx + inner_w - cores.len() as i32),
            t.c("graph_text"),
            cores
        ));
    }
    out
}
