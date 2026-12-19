// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// The proc box after btop's Proc::draw (Apache-2.0, see NOTICE). btop lists
// processes of one machine; ltop lists the hosts of the landscape, with the
// same selection, sorting, filter, tree view and detail panel.

use super::{App, Rect, Row, Sort};
use crate::collect::{Host, Kind, Status};
use crate::draw::{
    self, create_box, fit, graph, humanize, meter, mv, rjust, sec_to_dhms, title_button, BoxSpec,
    GraphSpec,
};

struct Cols {
    name: usize,
    group: usize,
    uptime: usize,
    load: usize,
    temp: usize,
    net: usize,
    mem: usize,
    graph: usize,
    cpu: usize,
}

fn columns(w: i32) -> Cols {
    let w = (w - 2).max(10) as usize;
    let mut c = Cols {
        name: 0,
        group: 12,
        uptime: 10,
        load: 7,
        temp: 6,
        net: 8,
        mem: 6,
        graph: 5,
        cpu: 6,
    };
    let fixed =
        |c: &Cols| c.group + c.uptime + c.load + c.temp + 2 * c.net + c.mem + c.graph + c.cpu;
    // drop columns from the left of the priority list until the name has room
    for drop in ["uptime", "group", "net", "temp", "load", "graph"] {
        if w >= fixed(&c) + 14 {
            break;
        }
        match drop {
            "uptime" => c.uptime = 0,
            "group" => c.group = 0,
            "net" => c.net = 0,
            "temp" => c.temp = 0,
            "load" => c.load = 0,
            _ => c.graph = 0,
        }
    }
    c.name = w.saturating_sub(fixed(&c)).max(8);
    c
}

fn host_line(app: &App, h: &Host, prefix: &str, c: &Cols, selected: bool) -> String {
    let t = &app.theme;
    let up = h.status == Status::Up;
    let base = if selected {
        format!("{}{}", t.b("selected_bg"), t.c("selected_fg"))
    } else if up {
        t.c("main_fg").to_string()
    } else {
        t.c("inactive_fg").to_string()
    };
    let colored = |grad: &str, v: f64, text: String| -> String {
        if selected || !up {
            text
        } else {
            format!("{}{}{}", t.g(grad, v.round() as i64), text, base)
        }
    };
    let opt = |v: Option<f64>, f: &dyn Fn(f64) -> String| v.map(f).unwrap_or_else(|| "-".into());
    let mut s = base.clone();
    s.push_str(&fit(&format!("{prefix}{}", h.name), c.name));
    if c.group > 0 {
        let g = if h.kind == Kind::Device && h.group.is_empty() {
            "device".to_string()
        } else {
            h.group.clone()
        };
        s.push_str(&fit(&format!(" {g}"), c.group));
    }
    if c.uptime > 0 {
        s.push_str(&rjust(
            &opt(h.uptime.filter(|_| up), &sec_to_dhms),
            c.uptime,
        ));
    }
    if c.load > 0 {
        s.push_str(&rjust(
            &opt(h.load[0].filter(|_| up), &|v| format!("{v:.2}")),
            c.load,
        ));
    }
    if c.temp > 0 {
        let text = rjust(
            &opt(h.temp.filter(|_| up), &|v| format!("{v:.0}°C")),
            c.temp,
        );
        s.push_str(&match h.temp {
            Some(v) => colored("temp", v, text),
            None => text,
        });
    }
    if c.net > 0 {
        let f = |v: f64| humanize(v, true, true, false);
        s.push_str(&rjust(&opt(h.rx.filter(|_| up), &f), c.net));
        s.push_str(&rjust(&opt(h.tx.filter(|_| up), &f), c.net));
    }
    let mem_text = rjust(
        &opt(h.mem_pct.filter(|_| up), &|v| format!("{v:.0}")),
        c.mem,
    );
    s.push_str(&match h.mem_pct {
        Some(v) if up => colored("process", v, mem_text),
        _ => mem_text,
    });
    if c.graph > 0 {
        s.push(' ');
        let hist: Vec<i64> = app
            .hist
            .host_cpu
            .get(&h.name)
            .map(|d| d.iter().copied().collect())
            .unwrap_or_default();
        if up && !selected {
            s.push_str(&graph(
                t,
                &GraphSpec {
                    width: (c.graph - 1) as i32,
                    height: 1,
                    gradient: "cpu",
                    symbol: app.symbol,
                    invert: false,
                    no_zero: false,
                    max_value: 0,
                },
                &hist,
            ));
            s.push_str(&base);
        } else {
            s.push_str(&" ".repeat(c.graph - 1));
        }
    }
    let cpu_text = if up {
        rjust(&opt(h.cpu, &|v| format!("{v:.1}")), c.cpu)
    } else {
        rjust(h.status.label(), c.cpu)
    };
    s.push_str(&match h.cpu {
        Some(v) if up => colored("process", v, cpu_text),
        _ => cpu_text,
    });
    s
}

fn detail(app: &App, h: &Host, r: Rect) -> String {
    let t = &app.theme;
    let box_c = t.c("proc_box");
    let mut out = create_box(
        t,
        &BoxSpec {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            line_color: box_c,
            fill: true,
            title: &h.name,
            title2: "",
            num: 0,
        },
        app.cfg.general.rounded_corners,
    );
    out.push_str(&format!(
        "{}{}",
        mv(r.y, r.x + r.w - 12),
        title_button(t, box_c, "close ↵", 0, false)
    ));
    let gw = (r.w / 3).clamp(10, 50);
    let gh = r.h - 2;
    let hist: Vec<i64> = app
        .hist
        .host_cpu
        .get(&h.name)
        .map(|d| d.iter().copied().collect())
        .unwrap_or_default();
    out.push_str(&mv(r.y + 1, r.x + 1));
    out.push_str(&graph(
        t,
        &GraphSpec {
            width: gw,
            height: gh,
            gradient: "cpu",
            symbol: app.symbol,
            invert: false,
            no_zero: false,
            max_value: 0,
        },
        &hist,
    ));
    let cpu = h
        .cpu
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "-".into());
    out.push_str(&format!(
        "{}{}{}CPU {cpu}{}",
        mv(r.y + 1, r.x + 2),
        t.c("title"),
        draw::BOLD,
        draw::UNBOLD
    ));

    let x = r.x + gw + 3;
    let w = (r.w - gw - 5).max(10) as usize;
    let f2 = |v: Option<f64>| v.map(|x| format!("{x:.2}")).unwrap_or_else(|| "-".into());
    let st_color = match h.status {
        Status::Up => t.c("proc_misc"),
        Status::Sleep => t.c("graph_text"),
        Status::Down => t.c("hi_fg"),
    };
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "{}Status: {st_color}{:<6}{}  Group: {}{:<10}{}  Kind: {}{}",
        t.c("main_fg"),
        h.status.label(),
        t.c("main_fg"),
        t.c("title"),
        if h.group.is_empty() { "-" } else { &h.group },
        t.c("main_fg"),
        t.c("title"),
        if h.kind == Kind::Node {
            "node"
        } else {
            "device"
        }
    ));
    lines.push(format!(
        "{}Uptime: {}{:<12}{}  Kernel: {}{}",
        t.c("main_fg"),
        t.c("title"),
        h.uptime.map(sec_to_dhms).unwrap_or_else(|| "-".into()),
        t.c("main_fg"),
        t.c("title"),
        h.kernel.clone().unwrap_or_else(|| "-".into())
    ));
    lines.push(format!(
        "{}Cores: {}{:<4}{}  Load: {}{} {} {}{}  Temp: {}",
        t.c("main_fg"),
        t.c("title"),
        h.cores.map(|c| c.to_string()).unwrap_or_else(|| "-".into()),
        t.c("main_fg"),
        t.c("title"),
        f2(h.load[0]),
        f2(h.load[1]),
        f2(h.load[2]),
        t.c("main_fg"),
        h.temp
            .map(|v| format!("{}{v:.0}°C", t.g("temp", v.round() as i64)))
            .unwrap_or_else(|| "-".into()),
    ));
    let mem_pct = h.mem_pct.unwrap_or(0.0).round() as i64;
    let mem_abs = match (h.mem_used, h.mem_total) {
        (Some(u), Some(tot)) => format!(
            "{} / {}",
            humanize(u, false, false, false),
            humanize(tot, false, false, false)
        ),
        _ => String::new(),
    };
    lines.push(format!(
        "{}Mem:   {} {}{:>4}%  {}{}",
        t.c("main_fg"),
        meter(t, 15, "used", mem_pct, false),
        t.c("title"),
        mem_pct,
        t.c("main_fg"),
        mem_abs
    ));
    let hr = |v: Option<f64>| {
        v.map(|x| humanize(x, false, true, false))
            .unwrap_or_else(|| "-".into())
    };
    lines.push(format!(
        "{}Net:   {}{} {}{}  {}{} {}{}  Disk: r {}  w {}",
        t.c("main_fg"),
        t.g("download", 100),
        draw::DOWN,
        hr(h.rx),
        t.c("main_fg"),
        t.g("upload", 100),
        draw::UP,
        hr(h.tx),
        t.c("main_fg"),
        hr(h.disk_read),
        hr(h.disk_write)
    ));
    let gpus: Vec<String> = app
        .snap
        .gpus
        .iter()
        .filter(|g| g.host == h.name)
        .map(|g| {
            format!(
                "{} {:.0}%",
                g.name.replace("NVIDIA ", "").replace("Tesla ", ""),
                g.util.unwrap_or(0.0)
            )
        })
        .collect();
    if !gpus.is_empty() {
        lines.push(format!(
            "{}GPU:   {}{}",
            t.c("main_fg"),
            t.c("title"),
            gpus.join("  ")
        ));
    }
    let fs: Vec<String> = app
        .snap
        .fs
        .iter()
        .filter(|f| f.host == h.name)
        .map(|f| {
            format!(
                "{} {:.0}%",
                f.mount,
                if f.size > 0.0 {
                    f.used * 100.0 / f.size
                } else {
                    0.0
                }
            )
        })
        .collect();
    if !fs.is_empty() {
        lines.push(format!(
            "{}Disks: {}{}",
            t.c("main_fg"),
            t.c("title"),
            fs.join("  ")
        ));
    }
    for (i, line) in lines.iter().take(gh as usize).enumerate() {
        out.push_str(&mv(r.y + 1 + i as i32, x));
        out.push_str(&cut_ansi(line, w));
    }
    out
}

/// Cut a string with colour codes to `w` visible cells.
fn cut_ansi(s: &str, w: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            out.push(c);
            for c2 in chars.by_ref() {
                out.push(c2);
                if c2.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if n < w {
            out.push(c);
            n += 1;
        }
    }
    out
}

pub fn draw(app: &App, r: Rect) -> String {
    let t = &app.theme;
    let box_c = t.c("proc_box");
    let rounded = app.cfg.general.rounded_corners;
    let mut out = String::new();
    let mut list = r;
    if let Some(name) = &app.detail {
        if let Some(h) = app.snap.hosts.iter().find(|h| &h.name == name) {
            if r.h >= 18 {
                let d = Rect {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: 8,
                };
                out.push_str(&detail(app, h, d));
                list = Rect {
                    x: r.x,
                    y: r.y + 8,
                    w: r.w,
                    h: r.h - 8,
                };
            }
        }
    }
    out.push_str(&create_box(
        t,
        &BoxSpec {
            x: list.x,
            y: list.y,
            w: list.w,
            h: list.h,
            line_color: box_c,
            fill: true,
            title: "proc",
            title2: "",
            num: 4,
        },
        rounded,
    ));

    // Buttons on the top border, as in btop.
    let filter = if app.filter_edit {
        format!("f {}█", app.filter)
    } else if app.filter.is_empty() {
        "filter".to_string()
    } else {
        format!("f {}", app.filter)
    };
    out.push_str(&mv(list.y, list.x + 10));
    out.push_str(&title_button(
        t,
        box_c,
        &draw::cut(&filter, (list.w / 3).max(6) as usize),
        1,
        false,
    ));
    let sort = format!("{} {} {}", draw::LEFT, app.sort.name(), draw::RIGHT);
    let mut bx = list.x + list.w - 2 - sort.chars().count() as i32 - 1;
    out.push_str(&format!(
        "{}{box_c}{}{}{}{} {}{}{} {}{}{box_c}{}",
        mv(list.y, bx),
        draw::TITLE_LEFT,
        draw::BOLD,
        t.c("hi_fg"),
        draw::LEFT,
        t.c("title"),
        app.sort.name(),
        t.c("hi_fg"),
        draw::RIGHT,
        draw::UNBOLD,
        draw::TITLE_RIGHT
    ));
    // r and e are the keys, as in btop; active switches are bold
    for (label, key, active) in [("reverse", 0, app.reverse), ("tree", 3, app.tree)] {
        bx -= label.len() as i32 + 2;
        out.push_str(&mv(list.y, bx));
        out.push_str(&draw::key_button(t, box_c, label, key, active));
    }

    // Header.
    let c = columns(list.w);
    let x = list.x + 1;
    let mut head = fit("Host:", c.name);
    if c.group > 0 {
        head.push_str(&fit(" Group:", c.group));
    }
    if c.uptime > 0 {
        head.push_str(&rjust("Uptime:", c.uptime));
    }
    if c.load > 0 {
        head.push_str(&rjust("Load", c.load));
    }
    if c.temp > 0 {
        head.push_str(&rjust("Temp", c.temp));
    }
    if c.net > 0 {
        head.push_str(&rjust("Net↓", c.net));
        head.push_str(&rjust("Net↑", c.net));
    }
    head.push_str(&rjust("Mem%", c.mem));
    if c.graph > 0 {
        head.push_str(&" ".repeat(c.graph));
    }
    head.push_str(&rjust("Cpu%", c.cpu));
    // mark the sort column
    let mark = match app.sort {
        Sort::Host => "Host:",
        Sort::Group => "Group:",
        Sort::Uptime => "Uptime:",
        Sort::Load => "Load",
        Sort::Temp => "Temp",
        Sort::Net => "Net↓",
        Sort::Mem => "Mem%",
        Sort::Cpu => "Cpu%",
    };
    let head = head.replacen(
        mark,
        &format!("{}{}{}{}", t.c("hi_fg"), mark, t.c("title"), draw::BOLD),
        1,
    );
    out.push_str(&format!(
        "{}{}{}{}{}",
        mv(list.y + 1, x),
        t.c("title"),
        draw::BOLD,
        head,
        draw::UNBOLD
    ));

    // Rows.
    let rows = app.rows();
    let visible = (list.h - 3).max(0) as usize;
    let sel = app.selected.filter(|&s| s < rows.len());
    let mut start = app.scroll.min(rows.len().saturating_sub(visible));
    if let Some(s) = sel {
        if s < start {
            start = s;
        } else if s >= start + visible {
            start = s + 1 - visible;
        }
    }
    for (i, row) in rows.iter().enumerate().skip(start).take(visible) {
        let y = list.y + 2 + (i - start) as i32;
        out.push_str(&mv(y, x));
        let selected = sel == Some(i);
        match row {
            Row::Host { idx, prefix } => {
                let line = host_line(app, &app.snap.hosts[*idx], prefix, &c, selected);
                out.push_str(&line);
                out.push_str(t.reset());
            }
            Row::Group { name, count } => {
                let text = fit(&format!("{} ({count})", name), (list.w - 2) as usize);
                if selected {
                    out.push_str(&format!(
                        "{}{}{}{}",
                        t.b("selected_bg"),
                        t.c("selected_fg"),
                        draw::BOLD,
                        text
                    ));
                } else {
                    out.push_str(&format!("{}{}{}", t.c("proc_misc"), draw::BOLD, text));
                }
                out.push_str(draw::UNBOLD);
                out.push_str(t.reset());
            }
        }
    }

    // Bottom border: select / info hints and the position counter.
    let by = list.y + list.h - 1;
    out.push_str(&format!(
        "{}{box_c}{}{}{}↑{} select {}↓{box_c}{}",
        mv(by, list.x + 2),
        draw::TITLE_LEFT_DOWN,
        draw::BOLD,
        t.c("hi_fg"),
        t.c("title"),
        t.c("hi_fg"),
        draw::TITLE_RIGHT_DOWN
    ));
    out.push_str(&format!(
        "{}{box_c}{}{}info {}↵{box_c}{}{}",
        mv(by, list.x + 16),
        draw::TITLE_LEFT_DOWN,
        t.c("title"),
        t.c("hi_fg"),
        draw::TITLE_RIGHT_DOWN,
        draw::UNBOLD
    ));
    let hosts_n = rows
        .iter()
        .filter(|r| matches!(r, Row::Host { .. }))
        .count();
    let counter = format!(
        "{}/{}",
        sel.map(|s| s + 1).unwrap_or(0),
        rows.len().max(hosts_n)
    );
    out.push_str(&format!(
        "{}{box_c}{}{}{}{box_c}{}",
        mv(by, list.x + list.w - counter.len() as i32 - 4),
        draw::TITLE_LEFT_DOWN,
        t.c("title"),
        counter,
        draw::TITLE_RIGHT_DOWN
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_fit_the_box() {
        for w in [40, 60, 80, 120, 200] {
            let c = columns(w);
            let total =
                c.name + c.group + c.uptime + c.load + c.temp + 2 * c.net + c.mem + c.graph + c.cpu;
            assert!(total <= (w - 2).max(10) as usize + 8, "width {w}: {total}");
            assert!(c.name >= 8);
        }
    }

    #[test]
    fn ansi_cut_keeps_codes() {
        assert_eq!(cut_ansi("\x1b[1mabcdef", 3), "\x1b[1mabc");
    }
}
