// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// Screen layout and key handling. The box arrangement and the key map follow
// btop (btop_draw.cpp calcSizes, btop_input.cpp; Copyright 2021 Aristocratos,
// Apache-2.0). See NOTICE.

mod cpu;
mod gpu;
mod help;
mod mem;
mod net;
mod proc_box;

use crate::collect::{History, Host, Kind, Snapshot, Status};
use crate::config::Config;
use crate::draw::{self, mv, GraphSymbol};
use crate::theme::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub cpu: Option<Rect>,
    pub gpu: Option<Rect>,
    pub mem: Option<Rect>,
    pub net: Option<Rect>,
    pub proc: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Host,
    Group,
    Uptime,
    Load,
    Temp,
    Net,
    Mem,
    Cpu,
}

pub const SORTS: [Sort; 8] = [
    Sort::Host,
    Sort::Group,
    Sort::Uptime,
    Sort::Load,
    Sort::Temp,
    Sort::Net,
    Sort::Mem,
    Sort::Cpu,
];

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Host => "host",
            Sort::Group => "group",
            Sort::Uptime => "uptime",
            Sort::Load => "load",
            Sort::Temp => "temp",
            Sort::Net => "net",
            Sort::Mem => "mem",
            Sort::Cpu => "cpu",
        }
    }

    pub fn parse(s: &str) -> Sort {
        SORTS
            .iter()
            .copied()
            .find(|x| x.name() == s)
            .unwrap_or(Sort::Cpu)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub cpu: bool,
    pub mem: bool,
    pub net: bool,
    pub proc: bool,
    pub gpu: bool,
}

/// A line of the proc box: a host, or a group header in tree view.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Host { idx: usize, prefix: String },
    Group { name: String, count: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Quit,
    Interval,
}

pub struct App {
    pub cfg: Config,
    pub theme: Theme,
    pub symbol: GraphSymbol,
    pub snap: Snapshot,
    pub hist: History,
    pub w: i32,
    pub h: i32,
    pub shown: Shown,
    pub sort: Sort,
    pub reverse: bool,
    pub tree: bool,
    pub filter: String,
    pub filter_edit: bool,
    /// Selected row in the proc box (index into `rows()`), none like btop's 0.
    pub selected: Option<usize>,
    pub scroll: usize,
    pub detail: Option<String>,
    pub net_sel: String,
    pub help: bool,
    pub update_ms: u64,
}

impl App {
    pub fn new(cfg: Config, theme: Theme) -> App {
        let boxes = cfg.general.shown_boxes.clone();
        let has = |b: &str| boxes.split_whitespace().any(|x| x == b);
        App {
            symbol: GraphSymbol::parse(&cfg.general.graph_symbol),
            sort: Sort::parse(&cfg.general.proc_sorting),
            reverse: cfg.general.proc_reversed,
            tree: cfg.general.proc_tree,
            update_ms: cfg.general.update_ms,
            net_sel: cfg
                .net
                .first()
                .map(|n| n.name.clone())
                .unwrap_or_else(|| crate::collect::ALL_HOSTS.into()),
            shown: Shown {
                cpu: has("cpu"),
                mem: has("mem"),
                net: has("net"),
                proc: has("proc"),
                gpu: has("gpu"),
            },
            cfg,
            theme,
            snap: Snapshot::default(),
            hist: History::default(),
            w: 80,
            h: 24,
            filter: String::new(),
            filter_edit: false,
            selected: None,
            scroll: 0,
            detail: None,
            help: false,
        }
    }

    pub fn update(&mut self, snap: Snapshot) {
        self.hist.add(&snap);
        if snap.ok || self.snap.hosts.is_empty() {
            self.snap = snap;
        } else {
            // keep the last good data on screen, show the error
            self.snap.ok = false;
            self.snap.error = snap.error;
        }
    }

    /// btop's calcSizes: cpu on top, mem and net stacked left, proc right.
    pub fn layout(&self) -> Layout {
        let (w, h) = (self.w, self.h);
        let mut l = Layout::default();
        let s = self.shown;
        let below = s.mem || s.net || s.proc;
        let gpu_rows = self.snap.gpus.len() as i32;
        let gpu_shown = s.gpu && gpu_rows > 0;
        let mut top = 0;
        if s.cpu {
            let ch = if below {
                ((h as f64 * 32.0 / 100.0).ceil() as i32)
                    .max(8)
                    .max(cpu::needed_height(self, w).min(h / 2))
            } else if gpu_shown {
                h - (gpu_rows + 2)
            } else {
                h
            };
            l.cpu = Some(Rect {
                x: 1,
                y: 1,
                w,
                h: ch,
            });
            top = ch;
        }
        if gpu_shown {
            let gh = if below || !s.cpu {
                (gpu_rows + 2).min(h - top)
            } else {
                h - top
            };
            let gh = if !below && !s.cpu { h } else { gh };
            l.gpu = Some(Rect {
                x: 1,
                y: top + 1,
                w,
                h: gh,
            });
            top += gh;
        }
        let rest = h - top;
        if rest < 3 || !below {
            return l;
        }
        let left_w = if s.proc && (s.mem || s.net) {
            (w as f64 * 45.0 / 100.0).round() as i32
        } else {
            w
        };
        if s.mem || s.net {
            let net_h = if s.mem && s.net {
                ((h as f64 * 28.0 / 100.0).round() as i32).clamp(6, rest - 4)
            } else if s.net {
                rest
            } else {
                0
            };
            let mem_h = rest - net_h;
            if s.mem {
                l.mem = Some(Rect {
                    x: 1,
                    y: top + 1,
                    w: left_w,
                    h: mem_h,
                });
            }
            if s.net {
                l.net = Some(Rect {
                    x: 1,
                    y: top + 1 + mem_h,
                    w: left_w,
                    h: net_h,
                });
            }
        }
        if s.proc {
            let x = if s.mem || s.net { left_w + 1 } else { 1 };
            l.proc = Some(Rect {
                x,
                y: top + 1,
                w: w - x + 1,
                h: rest,
            });
        }
        l
    }

    pub fn host_visible(&self, h: &Host) -> bool {
        if self.filter.is_empty() {
            return true;
        }
        let f = self.filter.to_lowercase();
        h.name.to_lowercase().contains(&f) || h.group.to_lowercase().contains(&f)
    }

    fn sort_key(&self, h: &Host) -> f64 {
        let up = h.status == Status::Up;
        let v = match self.sort {
            Sort::Uptime => h.uptime,
            Sort::Load => h.load[0],
            Sort::Temp => h.temp,
            Sort::Net => Some(h.rx.unwrap_or(0.0) + h.tx.unwrap_or(0.0)),
            Sort::Mem => h.mem_pct,
            Sort::Cpu => h.cpu,
            Sort::Host | Sort::Group => None,
        };
        if up {
            v.unwrap_or(-1.0)
        } else {
            -2.0
        }
    }

    /// Visible lines of the proc box in display order.
    pub fn rows(&self) -> Vec<Row> {
        let hosts = &self.snap.hosts;
        let mut idx: Vec<usize> = (0..hosts.len())
            .filter(|&i| self.host_visible(&hosts[i]))
            .collect();
        idx.sort_by(|&a, &b| {
            let (ha, hb) = (&hosts[a], &hosts[b]);
            let ord = match self.sort {
                Sort::Host => ha.name.cmp(&hb.name),
                Sort::Group => ha.group.cmp(&hb.group).then(ha.name.cmp(&hb.name)),
                // numbers: largest first, like btop
                _ => self
                    .sort_key(hb)
                    .partial_cmp(&self.sort_key(ha))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(ha.name.cmp(&hb.name)),
            };
            if self.reverse {
                ord.reverse()
            } else {
                ord
            }
        });
        if !self.tree {
            return idx
                .into_iter()
                .map(|i| Row::Host {
                    idx: i,
                    prefix: String::new(),
                })
                .collect();
        }
        let mut groups: Vec<String> = Vec::new();
        for &i in &idx {
            let g = group_name(&hosts[i]);
            if !groups.contains(&g) {
                groups.push(g);
            }
        }
        groups.sort();
        let mut rows = Vec::new();
        for g in groups {
            let members: Vec<usize> = idx
                .iter()
                .copied()
                .filter(|&i| group_name(&hosts[i]) == g)
                .collect();
            rows.push(Row::Group {
                name: g,
                count: members.len(),
            });
            let n = members.len();
            for (k, i) in members.into_iter().enumerate() {
                let prefix = if k + 1 == n { "└─ " } else { "├─ " };
                rows.push(Row::Host {
                    idx: i,
                    prefix: prefix.into(),
                });
            }
        }
        rows
    }

    pub fn selected_host(&self) -> Option<&Host> {
        match self.rows().get(self.selected?)? {
            Row::Host { idx, .. } => self.snap.hosts.get(*idx),
            Row::Group { .. } => None,
        }
    }

    pub fn net_names(&self) -> Vec<String> {
        self.snap.nets.iter().map(|n| n.name.clone()).collect()
    }

    pub fn render(&mut self) -> String {
        let t = &self.theme;
        let mut out = String::with_capacity(64 * 1024);
        out.push_str("\x1b[?2026h");
        out.push_str(t.reset());
        out.push_str("\x1b[2J");
        if self.w < 80 || self.h < 24 {
            out.push_str(&self.too_small());
            out.push_str("\x1b[?2026l");
            return out;
        }
        let l = self.layout();
        if let Some(r) = l.cpu {
            out.push_str(&cpu::draw(self, r));
        }
        if let Some(r) = l.gpu {
            out.push_str(&gpu::draw(self, r));
        }
        if let Some(r) = l.mem {
            out.push_str(&mem::draw(self, r));
        }
        if let Some(r) = l.net {
            out.push_str(&net::draw(self, r));
        }
        if let Some(r) = l.proc {
            out.push_str(&proc_box::draw(self, r));
        }
        if self.help {
            out.push_str(&help::draw(self));
        }
        out.push_str(self.theme.reset());
        out.push_str("\x1b[?2026l");
        out
    }

    fn too_small(&self) -> String {
        let t = &self.theme;
        let lines = [
            format!(
                "{}{}Terminal size too small:{}",
                t.c("title"),
                draw::BOLD,
                draw::UNBOLD
            ),
            format!(
                "{}Width = {}{} {}Height = {}{}",
                t.c("main_fg"),
                if self.w < 80 {
                    t.c("hi_fg")
                } else {
                    t.c("proc_misc")
                },
                self.w,
                t.c("main_fg"),
                if self.h < 24 {
                    t.c("hi_fg")
                } else {
                    t.c("proc_misc")
                },
                self.h
            ),
            String::new(),
            format!(
                "{}{}Needed for current config:{}",
                t.c("title"),
                draw::BOLD,
                draw::UNBOLD
            ),
            format!("{}Width = 80 Height = 24", t.c("main_fg")),
        ];
        let mut out = String::new();
        let y0 = (self.h / 2 - 2).max(1);
        for (i, line) in lines.iter().enumerate() {
            let x = ((self.w - draw::width(line) as i32) / 2).max(1);
            out.push_str(&mv(y0 + i as i32, x));
            out.push_str(line);
        }
        out
    }

    fn move_sel(&mut self, delta: i64) {
        let n = self.rows().len();
        if n == 0 {
            self.selected = None;
            return;
        }
        let cur = self.selected.map(|s| s as i64).unwrap_or(-1);
        let next = (cur + delta).clamp(0, n as i64 - 1);
        self.selected = Some(next as usize);
    }

    pub fn handle_key(&mut self, k: KeyEvent) -> Action {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k.code, KeyCode::Char('c')) {
            return Action::Quit;
        }
        if self.filter_edit {
            match k.code {
                KeyCode::Enter | KeyCode::Esc => self.filter_edit = false,
                KeyCode::Backspace => {
                    self.filter.pop();
                }
                KeyCode::Char(c) => self.filter.push(c),
                _ => return Action::None,
            }
            self.selected = None;
            self.scroll = 0;
            return Action::Redraw;
        }
        if self.help {
            self.help = false;
            return if matches!(k.code, KeyCode::Char('q')) {
                Action::Quit
            } else {
                Action::Redraw
            };
        }
        match k.code {
            KeyCode::Char('q') => return Action::Quit,
            KeyCode::Esc => {
                if self.detail.is_some() {
                    self.detail = None;
                } else if self.selected.is_some() {
                    self.selected = None;
                } else {
                    self.help = true;
                }
            }
            KeyCode::Char('m') | KeyCode::Char('h') | KeyCode::Char('?') | KeyCode::F(1) => {
                self.help = true
            }
            KeyCode::Char('1') => self.shown.cpu = !self.shown.cpu,
            KeyCode::Char('2') => self.shown.mem = !self.shown.mem,
            KeyCode::Char('3') => self.shown.net = !self.shown.net,
            KeyCode::Char('4') => self.shown.proc = !self.shown.proc,
            KeyCode::Char('5') => self.shown.gpu = !self.shown.gpu,
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.update_ms = (self.update_ms + 500).min(86_400_000);
                return Action::Interval;
            }
            KeyCode::Char('-') => {
                self.update_ms = self.update_ms.saturating_sub(500).max(500);
                return Action::Interval;
            }
            KeyCode::Left | KeyCode::Right => {
                let i = SORTS.iter().position(|s| *s == self.sort).unwrap_or(0);
                let n = SORTS.len();
                let j = if k.code == KeyCode::Left {
                    (i + n - 1) % n
                } else {
                    (i + 1) % n
                };
                self.sort = SORTS[j];
            }
            KeyCode::Char('r') => self.reverse = !self.reverse,
            KeyCode::Char('e') => {
                self.tree = !self.tree;
                self.selected = None;
            }
            KeyCode::Char('f') | KeyCode::Char('/') => {
                self.filter_edit = true;
            }
            KeyCode::Delete => {
                self.filter.clear();
            }
            KeyCode::Up => self.move_sel(-1),
            KeyCode::Down => self.move_sel(1),
            KeyCode::PageUp => self.move_sel(-10),
            KeyCode::PageDown => self.move_sel(10),
            KeyCode::Home => self.move_sel(-100_000),
            KeyCode::End => self.move_sel(100_000),
            KeyCode::Enter => {
                if self.selected.is_none() {
                    self.move_sel(1);
                }
                let name = self.selected_host().map(|h| h.name.clone());
                if name.is_some() && name == self.detail {
                    self.detail = None;
                } else if name.is_some() {
                    self.detail = name;
                }
            }
            KeyCode::Char('b') | KeyCode::Char('n') => {
                let names = self.net_names();
                if !names.is_empty() {
                    let i = names.iter().position(|n| *n == self.net_sel).unwrap_or(0);
                    let n = names.len();
                    let j = if k.code == KeyCode::Char('b') {
                        (i + n - 1) % n
                    } else {
                        (i + 1) % n
                    };
                    self.net_sel = names[j].clone();
                }
            }
            _ => return Action::None,
        }
        Action::Redraw
    }
}

pub fn group_name(h: &Host) -> String {
    if !h.group.is_empty() {
        h.group.clone()
    } else if h.kind == Kind::Device {
        "devices".into()
    } else {
        "hosts".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::{collect, tests as ct, Queries};
    use crossterm::event::KeyEvent;
    use std::collections::HashMap;

    fn app(w: i32, h: i32) -> App {
        let cfg = ct::fake_cfg();
        let snap = collect(&ct::fake(), &cfg, &Queries::new(&cfg));
        let mut a = App::new(cfg, Theme::new("t", &HashMap::new(), true));
        a.update(snap.clone());
        a.update(snap);
        a.w = w;
        a.h = h;
        a
    }

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    #[test]
    fn layout_fills_the_terminal_like_btop() {
        let a = app(120, 40);
        let l = a.layout();
        let cpu = l.cpu.unwrap();
        let mem = l.mem.unwrap();
        let net = l.net.unwrap();
        let p = l.proc.unwrap();
        assert_eq!(cpu.h, 13);
        assert_eq!(mem.y, cpu.h + 1);
        assert_eq!(net.y + net.h - 1, 40);
        assert_eq!(mem.w + p.w, 120);
        assert_eq!(p.y + p.h - 1, 40);
    }

    #[test]
    fn every_frame_size_renders() {
        for (w, h) in [(80, 24), (100, 30), (160, 50), (250, 70), (60, 20)] {
            let mut a = app(w, h);
            a.shown.gpu = true;
            let out = a.render();
            assert!(out.len() > 100, "{w}x{h}");
        }
    }

    #[test]
    fn sorting_and_tree() {
        let mut a = app(120, 40);
        // cpu: alpha 50, beta 10, devices 7, gamma sleeping
        let names: Vec<String> = a
            .rows()
            .iter()
            .filter_map(|r| match r {
                Row::Host { idx, .. } => Some(a.snap.hosts[*idx].name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["alpha", "beta", "switch", "gamma"]);
        a.handle_key(key(KeyCode::Char('e')));
        let rows = a.rows();
        assert!(matches!(&rows[0], Row::Group { name, count: 1 } if name == "Netz"));
    }

    #[test]
    fn filter_and_detail() {
        let mut a = app(120, 40);
        a.handle_key(key(KeyCode::Char('f')));
        for c in "bet".chars() {
            a.handle_key(key(KeyCode::Char(c)));
        }
        a.handle_key(key(KeyCode::Enter));
        assert_eq!(a.rows().len(), 1);
        a.handle_key(key(KeyCode::Enter));
        assert_eq!(a.detail.as_deref(), Some("beta"));
        assert!(a.render().contains("beta"));
        assert_eq!(a.handle_key(key(KeyCode::Char('q'))), Action::Quit);
    }

    #[test]
    fn net_source_cycles() {
        let mut a = app(120, 40);
        assert_eq!(a.net_sel, crate::collect::ALL_HOSTS);
        a.handle_key(key(KeyCode::Char('n')));
        assert_eq!(a.net_sel, "alpha");
        a.handle_key(key(KeyCode::Char('b')));
        a.handle_key(key(KeyCode::Char('b')));
        assert_eq!(a.net_sel, "beta");
    }
}
