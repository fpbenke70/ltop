// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors
//
// ltop is free software: you can redistribute it and/or modify it under the
// terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. ltop is distributed in the hope that it will be useful, but WITHOUT
// ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
// FOR A PARTICULAR PURPOSE. See the GNU General Public License for details.
//
// The main loop mirrors btop.cpp: a collector thread (btop's Runner) feeds
// snapshots, the main thread draws and handles input.

mod collect;
mod config;
mod demo;
mod draw;
mod prom;
mod theme;
mod ui;

use collect::{History, Queries, Snapshot};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::{cursor, execute, terminal};
use prom::Source;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: ltop [options]

Resource monitor for a whole landscape of hosts, in the look of btop,
with all data taken from Prometheus.

options:
  -c, --config FILE     config file (default ~/.config/ltop/ltop.toml, /etc/ltop/ltop.toml)
  -u, --url URL         Prometheus base URL (overrides the config)
  -i, --interval MS     update interval in milliseconds
  -t, --theme NAME      theme name or file; btop themes work unchanged
  -l, --low-color       256 colours instead of truecolor
      --tty             tty-friendly graph symbols
      --demo            show an invented landscape instead of Prometheus
                        (no setup needed; for trying ltop and for screenshots)
      --check           query once, print what was found and exit
      --snapshot WxH    draw one frame of the given size to stdout and exit
      --keys LIST       with --snapshot: press these keys first, comma separated
                        (e.g. e,down,down,enter; names: enter esc up down left
                        right pgup pgdn home end f1, else single characters)
      --write-config    print a commented example config and exit
  -v, --version         print version and exit
  -h, --help            print this help and exit
";

struct Args {
    config: Option<String>,
    url: Option<String>,
    interval: Option<u64>,
    theme: Option<String>,
    low_color: bool,
    tty: bool,
    demo: bool,
    check: bool,
    snapshot: Option<(i32, i32)>,
    keys: Option<String>,
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut a = Args {
        config: None,
        url: None,
        interval: None,
        theme: None,
        low_color: false,
        tty: false,
        demo: false,
        check: false,
        snapshot: None,
        keys: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-c" | "--config" => a.config = Some(value(&arg)?),
            "-u" | "--url" => a.url = Some(value(&arg)?),
            "-i" | "--interval" => {
                a.interval = Some(
                    value(&arg)?
                        .parse()
                        .map_err(|_| "interval must be a number")?,
                )
            }
            "-t" | "--theme" => a.theme = Some(value(&arg)?),
            "-l" | "--low-color" => a.low_color = true,
            "--tty" => a.tty = true,
            "--demo" => a.demo = true,
            "--check" => a.check = true,
            "--snapshot" => {
                let v = value(&arg)?;
                let (w, h) = v.split_once('x').ok_or("--snapshot needs WIDTHxHEIGHT")?;
                a.snapshot = Some((
                    w.parse().map_err(|_| "bad width")?,
                    h.parse().map_err(|_| "bad height")?,
                ));
            }
            "--keys" => a.keys = Some(value(&arg)?),
            "--write-config" => {
                print!("{}", config::EXAMPLE);
                return Ok(None);
            }
            "-v" | "--version" => {
                println!("ltop {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(None);
            }
            other => return Err(format!("unknown option {other}, see ltop --help")),
        }
    }
    Ok(Some(a))
}

fn source(cfg: &config::Config) -> Result<prom::Prometheus, String> {
    let g = &cfg.general;
    let token = if g.bearer_token_file.is_empty() {
        None
    } else {
        let t = std::fs::read_to_string(&g.bearer_token_file)
            .map_err(|e| format!("{}: {e}", g.bearer_token_file))?;
        Some(t.trim().to_string())
    };
    Ok(prom::Prometheus::new(
        &g.prometheus_url,
        g.timeout_ms,
        token,
    ))
}

enum Msg {
    History(Box<History>),
    Snap(Box<Snapshot>),
}

fn main() {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return,
        Err(e) => {
            eprintln!("ltop: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(args) {
        eprintln!("ltop: {e}");
        std::process::exit(1);
    }
}

fn run(args: Args) -> Result<(), String> {
    let (mut cfg, _path) = config::load(args.config.as_deref())?;
    if let Some(u) = args.url {
        cfg.general.prometheus_url = u;
    }
    if let Some(i) = args.interval {
        cfg.general.update_ms = i.max(500);
    }
    if let Some(t) = args.theme {
        cfg.general.theme = t;
    }
    if args.low_color {
        cfg.general.truecolor = false;
    }
    if args.tty {
        cfg.general.graph_symbol = "tty".into();
    }
    let theme = theme::load(&cfg.general.theme, cfg.general.truecolor)?;
    let src: Box<dyn Source> = if args.demo {
        cfg = demo::config(&cfg);
        Box::new(demo::Demo::new(&cfg))
    } else {
        Box::new(source(&cfg)?)
    };
    let queries = Queries::new(&cfg);

    if args.check {
        let origin = if args.demo {
            "demo (invented landscape)".to_string()
        } else {
            format!("Prometheus {}", cfg.general.prometheus_url)
        };
        return check(&*src, &cfg, &queries, &origin);
    }

    if let Some((w, h)) = args.snapshot {
        let mut app = ui::App::new(cfg.clone(), theme);
        if cfg.general.backfill {
            app.hist.backfill(&*src, &cfg, &queries, 600);
        }
        app.update(collect::collect(&*src, &cfg, &queries));
        app.w = w;
        app.h = h;
        for k in args
            .keys
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter(|k| !k.is_empty())
        {
            app.handle_key(key_event(k)?);
        }
        let mut out = std::io::stdout();
        out.write_all(app.render().as_bytes())
            .map_err(|e| e.to_string())?;
        out.write_all(format!("\x1b[0m\x1b[{};1f\n", h).as_bytes())
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    interactive(cfg, theme, src, queries)
}

fn key_event(name: &str) -> Result<event::KeyEvent, String> {
    use event::KeyCode as K;
    let code = match name {
        "enter" => K::Enter,
        "esc" => K::Esc,
        "up" => K::Up,
        "down" => K::Down,
        "left" => K::Left,
        "right" => K::Right,
        "pgup" => K::PageUp,
        "pgdn" => K::PageDown,
        "home" => K::Home,
        "end" => K::End,
        "f1" => K::F(1),
        "del" => K::Delete,
        c if c.chars().count() == 1 => K::Char(c.chars().next().unwrap_or(' ')),
        other => return Err(format!("unknown key {other}")),
    };
    Ok(event::KeyEvent::new(code, event::KeyModifiers::NONE))
}

fn check(src: &dyn Source, cfg: &config::Config, q: &Queries, origin: &str) -> Result<(), String> {
    let s = collect::collect(src, cfg, q);
    if !s.ok {
        return Err(s.error.unwrap_or_else(|| "Prometheus not reachable".into()));
    }
    use std::fmt::Write as _;
    let mut o = String::new();
    let _ = writeln!(o, "{origin}: ok");
    let _ = writeln!(
        o,
        "hosts: {} ({} up), cores: {}, cpu: {:.1} %",
        s.hosts.len(),
        s.hosts
            .iter()
            .filter(|h| h.status == collect::Status::Up)
            .count(),
        s.cores_total,
        s.cpu_total.unwrap_or(0.0)
    );
    for h in &s.hosts {
        let _ = writeln!(
            o,
            "  {:<16} {:<5} {:<8} {:<12} cpu {:>5} mem {:>5}",
            h.name,
            h.status.label(),
            if h.kind == collect::Kind::Node {
                "node"
            } else {
                "device"
            },
            draw::cut(&h.group, 12),
            h.cpu
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "-".into()),
            h.mem_pct
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "-".into()),
        );
    }
    let _ = writeln!(
        o,
        "memory: {} of {}, filesystems: {}, gpus: {}",
        draw::humanize(s.mem.used, false, false, false),
        draw::humanize(s.mem.total, false, false, false),
        s.fs.len(),
        s.gpus.len()
    );
    for n in &s.nets {
        let _ = writeln!(
            o,
            "  net {:<16} rx {:>12} tx {:>12}",
            n.name,
            draw::humanize(n.rx, false, true, false),
            draw::humanize(n.tx, false, true, false)
        );
    }
    let p = &s.power;
    let _ = writeln!(
        o,
        "power: {:?} W, pv: {:?} W, battery: {:?} %",
        p.watts, p.pv, p.soc
    );
    if let Some(e) = s.error {
        let _ = writeln!(o, "warning: {e}");
    }
    let _ = std::io::stdout().write_all(o.as_bytes());
    Ok(())
}

struct Terminal;

impl Terminal {
    fn enter() -> Result<Terminal, String> {
        terminal::enable_raw_mode().map_err(|e| e.to_string())?;
        execute!(
            std::io::stdout(),
            terminal::EnterAlternateScreen,
            cursor::Hide
        )
        .map_err(|e| e.to_string())?;
        Ok(Terminal)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(
            std::io::stdout(),
            cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn interactive(
    cfg: config::Config,
    theme: theme::Theme,
    src: Box<dyn Source>,
    queries: Queries,
) -> Result<(), String> {
    // Restore the terminal before a panic message is printed.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(
            std::io::stdout(),
            cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
        default_hook(info);
    }));

    let interval = Arc::new(AtomicU64::new(cfg.general.update_ms));
    let wake = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<Msg>();
    {
        let cfg = cfg.clone();
        let (interval, wake, stop) = (interval.clone(), wake.clone(), stop.clone());
        std::thread::spawn(move || {
            if cfg.general.backfill {
                let mut h = History::default();
                h.backfill(&*src, &cfg, &queries, 600);
                if tx.send(Msg::History(Box::new(h))).is_err() {
                    return;
                }
            }
            while !stop.load(Ordering::Relaxed) {
                let started = Instant::now();
                if tx
                    .send(Msg::Snap(Box::new(collect::collect(&*src, &cfg, &queries))))
                    .is_err()
                {
                    return;
                }
                loop {
                    let wait = Duration::from_millis(interval.load(Ordering::Relaxed));
                    if stop.load(Ordering::Relaxed)
                        || wake.swap(false, Ordering::Relaxed)
                        || started.elapsed() >= wait
                    {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
    }

    let mut app = ui::App::new(cfg, theme);
    let _term = Terminal::enter()?;
    let (w, h) = terminal::size().map_err(|e| e.to_string())?;
    app.w = w as i32;
    app.h = h as i32;
    let mut out = std::io::stdout();
    let mut dirty = true;
    let mut last_draw = Instant::now();
    loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::History(hist) => app.hist = *hist,
                Msg::Snap(s) => app.update(*s),
            }
            dirty = true;
        }
        // the clock ticks every second, as in btop
        if dirty || last_draw.elapsed() >= Duration::from_secs(1) {
            out.write_all(app.render().as_bytes())
                .map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            dirty = false;
            last_draw = Instant::now();
        }
        if event::poll(Duration::from_millis(100)).map_err(|e| e.to_string())? {
            match event::read().map_err(|e| e.to_string())? {
                Event::Key(k) if k.kind != KeyEventKind::Release => match app.handle_key(k) {
                    ui::Action::Quit => break,
                    ui::Action::Interval => {
                        interval.store(app.update_ms, Ordering::Relaxed);
                        wake.store(true, Ordering::Relaxed);
                        dirty = true;
                    }
                    ui::Action::Redraw => dirty = true,
                    ui::Action::None => {}
                },
                Event::Resize(w, h) => {
                    app.w = w as i32;
                    app.h = h as i32;
                    dirty = true;
                }
                _ => {}
            }
        }
    }
    stop.store(true, Ordering::Relaxed);
    Ok(())
}
