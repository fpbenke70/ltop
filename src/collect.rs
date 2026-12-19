// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors

//! Collect one snapshot of the whole landscape from Prometheus.
//!
//! This plays the part of btop's per-OS `btop_collect.cpp`: where btop reads
//! /proc for one machine, ltop asks Prometheus for every host at once.

use crate::config::Config;
use crate::prom::{Labels, Sample, Source};
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Node,
    Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Up,
    Sleep,
    Down,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Up => "up",
            Status::Sleep => "sleep",
            Status::Down => "down",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Host {
    pub name: String,
    pub group: String,
    pub kind: Kind,
    pub status: Status,
    pub cpu: Option<f64>,
    pub cores: Option<u32>,
    pub load: [Option<f64>; 3],
    pub mem_total: Option<f64>,
    pub mem_used: Option<f64>,
    pub mem_pct: Option<f64>,
    pub swap_total: Option<f64>,
    pub swap_used: Option<f64>,
    pub temp: Option<f64>,
    pub rx: Option<f64>,
    pub tx: Option<f64>,
    pub disk_read: Option<f64>,
    pub disk_write: Option<f64>,
    pub uptime: Option<f64>,
    pub kernel: Option<String>,
}

impl Host {
    fn new(name: &str, kind: Kind) -> Host {
        Host {
            name: name.to_string(),
            group: String::new(),
            kind,
            status: Status::Up,
            cpu: None,
            cores: None,
            load: [None; 3],
            mem_total: None,
            mem_used: None,
            mem_pct: None,
            swap_total: None,
            swap_used: None,
            temp: None,
            rx: None,
            tx: None,
            disk_read: None,
            disk_write: None,
            uptime: None,
            kernel: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Fs {
    pub host: String,
    pub mount: String,
    pub size: f64,
    pub used: f64,
}

#[derive(Debug, Clone)]
pub struct Gpu {
    pub key: String,
    pub host: String,
    pub name: String,
    pub util: Option<f64>,
    pub mem_used: Option<f64>,
    pub mem_total: Option<f64>,
    pub temp: Option<f64>,
    pub power: Option<f64>,
    pub power_limit: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct NetRate {
    pub name: String,
    pub rx: f64,
    pub tx: f64,
}

#[derive(Debug, Clone, Default)]
pub struct PowerInfo {
    pub watts: Option<f64>,
    pub pv: Option<f64>,
    pub soc: Option<f64>,
    pub battery_watts: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct MemTotals {
    pub total: f64,
    pub used: f64,
    pub available: f64,
    pub free: f64,
    pub cached: Option<f64>,
    pub swap_total: f64,
    pub swap_used: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub time: f64,
    pub ok: bool,
    pub error: Option<String>,
    pub hosts: Vec<Host>,
    pub fs: Vec<Fs>,
    pub gpus: Vec<Gpu>,
    pub nets: Vec<NetRate>,
    pub power: PowerInfo,
    pub mem: MemTotals,
    pub cpu_total: Option<f64>,
    pub cores_total: u32,
}

pub const ALL_HOSTS: &str = "all hosts";

type GpuSetter = fn(&mut Gpu, f64);

/// Join label matchers into a selector: sel(&["mode=\"idle\"", "job=\"x\""]) = {mode="idle",job="x"}.
pub fn sel(parts: &[&str]) -> String {
    let p: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|s| !s.trim().is_empty())
        .collect();
    format!("{{{}}}", p.join(","))
}

pub struct Queries {
    pub up: String,
    pub cpu: String,
    pub cpu_total: String,
    pub cores: String,
    pub load: [String; 3],
    pub mem_total: String,
    pub mem_avail: String,
    pub mem_free: String,
    pub mem_cached: String,
    pub swap_total: String,
    pub swap_free: String,
    pub rx: String,
    pub tx: String,
    pub disk_read: String,
    pub disk_write: String,
    pub temp: String,
    pub boot: String,
    pub uname: String,
    pub fs_size: String,
    pub fs_avail: String,
    pub mem_used_pct: String,
    pub mem_free_pct: String,
    pub mem_cached_pct: String,
    pub swap_used_pct: String,
    pub rx_all: String,
    pub tx_all: String,
}

impl Queries {
    pub fn new(cfg: &Config) -> Queries {
        let s = cfg.node.selector.as_str();
        let l = cfg.general.host_label.as_str();
        let w = cfg.general.rate_window.as_str();
        let base = sel(&[s]);
        let idle = sel(&["mode=\"idle\"", s]);
        let netx = format!("device!~\"{}\"", cfg.node.net_device_exclude);
        let net = sel(&[s, &netx]);
        let fsx = format!("fstype!~\"{}\"", cfg.node.fs_type_exclude);
        let fs = sel(&[s, &fsx]);
        let mt = format!("sum(node_memory_MemTotal_bytes{base})");
        Queries {
            up: format!("up{base}"),
            cpu: format!("100 * (1 - avg by ({l}) (rate(node_cpu_seconds_total{idle}[{w}])))"),
            cpu_total: format!(
                "100 * (1 - sum(rate(node_cpu_seconds_total{idle}[{w}])) / count(node_cpu_seconds_total{idle}))"
            ),
            cores: format!("count by ({l}) (node_cpu_seconds_total{idle})"),
            load: [
                format!("node_load1{base}"),
                format!("node_load5{base}"),
                format!("node_load15{base}"),
            ],
            mem_total: format!("node_memory_MemTotal_bytes{base}"),
            mem_avail: format!("node_memory_MemAvailable_bytes{base}"),
            mem_free: format!("node_memory_MemFree_bytes{base}"),
            mem_cached: format!("node_memory_Cached_bytes{base}"),
            swap_total: format!("node_memory_SwapTotal_bytes{base}"),
            swap_free: format!("node_memory_SwapFree_bytes{base}"),
            rx: format!("sum by ({l}) (rate(node_network_receive_bytes_total{net}[{w}]))"),
            tx: format!("sum by ({l}) (rate(node_network_transmit_bytes_total{net}[{w}]))"),
            disk_read: format!("sum by ({l}) (rate(node_disk_read_bytes_total{base}[{w}]))"),
            disk_write: format!("sum by ({l}) (rate(node_disk_written_bytes_total{base}[{w}]))"),
            temp: format!("max by ({l}) (node_hwmon_temp_celsius{base})"),
            boot: format!("node_boot_time_seconds{base}"),
            uname: format!("node_uname_info{base}"),
            fs_size: format!("node_filesystem_size_bytes{fs}"),
            fs_avail: format!("node_filesystem_avail_bytes{fs}"),
            mem_used_pct: format!("100 * (1 - sum(node_memory_MemAvailable_bytes{base}) / {mt})"),
            mem_free_pct: format!("100 * sum(node_memory_MemFree_bytes{base}) / {mt}"),
            mem_cached_pct: format!("100 * sum(node_memory_Cached_bytes{base}) / {mt}"),
            swap_used_pct: format!(
                "100 * (1 - sum(node_memory_SwapFree_bytes{base}) / sum(node_memory_SwapTotal_bytes{base}))"
            ),
            rx_all: format!("sum(rate(node_network_receive_bytes_total{net}[{w}]))"),
            tx_all: format!("sum(rate(node_network_transmit_bytes_total{net}[{w}]))"),
        }
    }
}

/// Name of the host a series belongs to: the configured label, else the instance without port.
pub fn host_of(labels: &Labels, host_label: &str) -> Option<String> {
    if let Some(h) = labels.get(host_label) {
        if !h.is_empty() {
            return Some(h.clone());
        }
    }
    let inst = labels.get("instance")?;
    // keep IPv6 literals intact: [::1]:9100 -> [::1]
    let name = match inst.rfind(':') {
        Some(i) if !inst.ends_with(']') && inst[..i].matches(':').count() == 0 => &inst[..i],
        Some(i) if inst.starts_with('[') => &inst[..i],
        _ => inst.as_str(),
    };
    Some(name.to_string())
}

struct Runner<'a> {
    src: &'a dyn Source,
    label: &'a str,
    error: Option<String>,
}

impl Runner<'_> {
    fn run(&mut self, q: &str) -> Vec<Sample> {
        if q.trim().is_empty() {
            return Vec::new();
        }
        match self.src.query(q) {
            Ok(v) => v,
            Err(e) => {
                if self.error.is_none() {
                    self.error = Some(format!("{e} ({})", crate::draw::cut(q, 60)));
                }
                Vec::new()
            }
        }
    }

    fn by_host(&mut self, q: &str) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for s in self.run(q) {
            if let Some(h) = host_of(&s.labels, self.label) {
                *m.entry(h).or_insert(0.0) += s.value;
            }
        }
        m
    }

    fn sum(&mut self, q: &str) -> Option<f64> {
        let v = self.run(q);
        if v.is_empty() {
            None
        } else {
            Some(v.iter().map(|s| s.value).sum())
        }
    }
}

pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn collect(src: &dyn Source, cfg: &Config, q: &Queries) -> Snapshot {
    let label = cfg.general.host_label.as_str();
    let mut r = Runner {
        src,
        label,
        error: None,
    };
    let mut snap = Snapshot {
        time: now(),
        ..Default::default()
    };

    // Prometheus itself must answer the up query, everything else is optional.
    let up = match src.query(&q.up) {
        Ok(v) => v,
        Err(e) => {
            snap.ok = false;
            snap.error = Some(format!("Prometheus: {e}"));
            return snap;
        }
    };
    snap.ok = true;

    let mut hosts: BTreeMap<String, Host> = BTreeMap::new();
    for s in &up {
        let Some(name) = host_of(&s.labels, label) else {
            continue;
        };
        let h = hosts
            .entry(name.clone())
            .or_insert_with(|| Host::new(&name, Kind::Node));
        h.status = if s.value >= 1.0 {
            Status::Up
        } else {
            Status::Down
        };
        if let Some(g) = s.labels.get(&cfg.node.group_label) {
            h.group = g.clone();
        }
    }

    macro_rules! fill {
        ($query:expr, $field:ident) => {
            for (k, v) in r.by_host($query) {
                if let Some(h) = hosts.get_mut(&k) {
                    h.$field = Some(v);
                }
            }
        };
    }
    fill!(&q.cpu, cpu);
    fill!(&q.mem_total, mem_total);
    fill!(&q.swap_total, swap_total);
    fill!(&q.rx, rx);
    fill!(&q.tx, tx);
    fill!(&q.disk_read, disk_read);
    fill!(&q.disk_write, disk_write);
    fill!(&q.temp, temp);
    for (k, v) in r.by_host(&q.cores) {
        if let Some(h) = hosts.get_mut(&k) {
            h.cores = Some(v as u32);
        }
    }
    for i in 0..3 {
        for (k, v) in r.by_host(&q.load[i]) {
            if let Some(h) = hosts.get_mut(&k) {
                h.load[i] = Some(v);
            }
        }
    }
    let now = snap.time;
    for (k, v) in r.by_host(&q.boot) {
        if let Some(h) = hosts.get_mut(&k) {
            h.uptime = Some(now - v);
        }
    }
    for s in r.run(&q.uname) {
        if let (Some(k), Some(rel)) = (host_of(&s.labels, label), s.labels.get("release")) {
            if let Some(h) = hosts.get_mut(&k) {
                h.kernel = Some(rel.clone());
            }
        }
    }

    // Memory per host and in total.
    let avail = r.by_host(&q.mem_avail);
    let free = r.by_host(&q.mem_free);
    let cached = r.by_host(&q.mem_cached);
    let swap_free = r.by_host(&q.swap_free);
    let mut mem = MemTotals::default();
    let mut have_cached = false;
    for h in hosts.values_mut() {
        if h.status != Status::Up {
            continue;
        }
        let Some(total) = h.mem_total else { continue };
        let a = avail.get(&h.name).copied().unwrap_or(total);
        h.mem_used = Some(total - a);
        h.mem_pct = (total > 0.0).then(|| (total - a) * 100.0 / total);
        mem.total += total;
        mem.available += a;
        mem.used += total - a;
        mem.free += free.get(&h.name).copied().unwrap_or(0.0);
        if let Some(c) = cached.get(&h.name) {
            have_cached = true;
            *mem.cached.get_or_insert(0.0) += c;
        }
        if let Some(st) = h.swap_total {
            let sf = swap_free.get(&h.name).copied().unwrap_or(st);
            h.swap_used = Some(st - sf);
            mem.swap_total += st;
            mem.swap_used += st - sf;
        }
    }
    if !have_cached {
        mem.cached = None;
    }
    snap.mem = mem;

    // Filesystems: one entry per device, under its shortest mount point.
    let fs_key = |s: &Sample| {
        (
            host_of(&s.labels, label).unwrap_or_default(),
            s.labels.get("device").cloned().unwrap_or_default(),
            s.labels.get("mountpoint").cloned().unwrap_or_default(),
        )
    };
    let avail_fs: HashMap<_, f64> = r
        .run(&q.fs_avail)
        .iter()
        .map(|s| (fs_key(s), s.value))
        .collect();
    let mut best: BTreeMap<(String, String), Fs> = BTreeMap::new();
    let min = cfg.general.fs_min_gib * 1024.0 * 1024.0 * 1024.0;
    for s in r.run(&q.fs_size) {
        let key = fs_key(&s);
        if s.value < min {
            continue;
        }
        let used = s.value - avail_fs.get(&key).copied().unwrap_or(s.value);
        let (host, dev, mount) = key;
        let entry = best.entry((host.clone(), dev)).or_insert(Fs {
            host,
            mount: mount.clone(),
            size: s.value,
            used,
        });
        if mount.len() < entry.mount.len() {
            entry.mount = mount;
        }
    }
    snap.fs = best.into_values().collect();

    // Devices without node_exporter.
    let d = &cfg.devices;
    let dev_group: HashMap<String, String> = if d.group_label.is_empty() {
        HashMap::new()
    } else {
        let mut m = HashMap::new();
        for qq in [&d.cpu, &d.mem] {
            for s in r.run(qq) {
                if let (Some(h), Some(g)) =
                    (host_of(&s.labels, label), s.labels.get(&d.group_label))
                {
                    m.insert(h, g.clone());
                }
            }
        }
        m
    };
    let touch = |hosts: &mut BTreeMap<String, Host>, name: &str| {
        if !hosts.contains_key(name) {
            let mut h = Host::new(name, Kind::Device);
            h.group = dev_group.get(name).cloned().unwrap_or_default();
            hosts.insert(name.to_string(), h);
        }
    };
    for (k, v) in r.by_host(&d.cpu) {
        touch(&mut hosts, &k);
        if let Some(h) = hosts.get_mut(&k) {
            if h.kind == Kind::Device {
                h.cpu = Some(v);
            }
        }
    }
    for (k, v) in r.by_host(&d.mem) {
        touch(&mut hosts, &k);
        if let Some(h) = hosts.get_mut(&k) {
            if h.kind == Kind::Device {
                h.mem_pct = Some(v);
            }
        }
    }
    for (k, v) in r.by_host(&d.rx) {
        if let Some(h) = hosts.get_mut(&k) {
            if h.kind == Kind::Device {
                h.rx = Some(v);
            }
        }
    }
    for (k, v) in r.by_host(&d.tx) {
        if let Some(h) = hosts.get_mut(&k) {
            if h.kind == Kind::Device {
                h.tx = Some(v);
            }
        }
    }
    if !d.fs_size.is_empty() {
        let mount_of = |s: &Sample| s.labels.get(&d.fs_mount_label).cloned().unwrap_or_default();
        let used: HashMap<(String, String), f64> = r
            .run(&d.fs_used)
            .iter()
            .filter_map(|s| Some(((host_of(&s.labels, label)?, mount_of(s)), s.value)))
            .collect();
        for s in r.run(&d.fs_size) {
            let Some(h) = host_of(&s.labels, label) else {
                continue;
            };
            if s.value < min {
                continue;
            }
            let m = mount_of(&s);
            let u = used.get(&(h.clone(), m.clone())).copied().unwrap_or(0.0);
            snap.fs.push(Fs {
                host: h,
                mount: m,
                size: s.value,
                used: u,
            });
        }
    }

    // Hosts switched off on purpose.
    if !cfg.sleep.query.is_empty() {
        for s in r.run(&cfg.sleep.query) {
            let Some(name) = s.labels.get(&cfg.sleep.label).cloned() else {
                continue;
            };
            let h = hosts
                .entry(name.clone())
                .or_insert_with(|| Host::new(&name, Kind::Node));
            if h.status != Status::Up {
                h.status = Status::Sleep;
            }
        }
    }

    // GPUs.
    let g = &cfg.gpu;
    if !g.util.is_empty() {
        let key_of = |s: &Sample| {
            let h = host_of(&s.labels, label).unwrap_or_default();
            let id = s.labels.get(&g.id_label).cloned().unwrap_or_default();
            format!("{h}/{id}")
        };
        let mut gpus: BTreeMap<String, Gpu> = BTreeMap::new();
        for s in r.run(&g.util) {
            let key = key_of(&s);
            gpus.insert(
                key.clone(),
                Gpu {
                    key,
                    host: host_of(&s.labels, label).unwrap_or_default(),
                    name: s
                        .labels
                        .get(&g.name_label)
                        .cloned()
                        .unwrap_or_else(|| "GPU".into()),
                    util: Some(s.value),
                    mem_used: None,
                    mem_total: None,
                    temp: None,
                    power: None,
                    power_limit: None,
                },
            );
        }
        let fields: [(&String, GpuSetter); 5] = [
            (&g.mem_used, |x, v| x.mem_used = Some(v)),
            (&g.mem_total, |x, v| x.mem_total = Some(v)),
            (&g.temp, |x, v| x.temp = Some(v)),
            (&g.power, |x, v| x.power = Some(v)),
            (&g.power_limit, |x, v| x.power_limit = Some(v)),
        ];
        for (query, set) in fields {
            for s in r.run(query) {
                if let Some(x) = gpus.get_mut(&key_of(&s)) {
                    set(x, s.value);
                }
            }
        }
        snap.gpus = gpus.into_values().collect();
    }

    // Power.
    let p = &cfg.power;
    snap.power = PowerInfo {
        watts: r.sum(&p.watts),
        pv: r.sum(&p.pv),
        soc: r.sum(&p.battery_soc),
        battery_watts: r.sum(&p.battery_watts),
    };

    // Network sources: configured ones, the sum over all hosts, then every host.
    for n in &cfg.net {
        let rx = r.sum(&n.rx).unwrap_or(0.0);
        let tx = r.sum(&n.tx).unwrap_or(0.0);
        snap.nets.push(NetRate {
            name: n.name.clone(),
            rx,
            tx,
        });
    }

    let mut list: Vec<Host> = hosts.into_values().collect();
    let node_up = |h: &&Host| h.kind == Kind::Node && h.status == Status::Up;
    let rx_all: f64 = list.iter().filter(node_up).filter_map(|h| h.rx).sum();
    let tx_all: f64 = list.iter().filter(node_up).filter_map(|h| h.tx).sum();
    snap.nets.push(NetRate {
        name: ALL_HOSTS.into(),
        rx: rx_all,
        tx: tx_all,
    });
    for h in &list {
        if h.rx.is_some() || h.tx.is_some() {
            snap.nets.push(NetRate {
                name: h.name.clone(),
                rx: h.rx.unwrap_or(0.0),
                tx: h.tx.unwrap_or(0.0),
            });
        }
    }

    // Landscape CPU, weighted by cores like btop's total over all cores.
    let (mut busy, mut cores) = (0.0, 0u32);
    for h in list.iter().filter(node_up) {
        if let (Some(c), Some(n)) = (h.cpu, h.cores) {
            busy += c * n as f64;
            cores += n;
        }
    }
    snap.cores_total = cores;
    snap.cpu_total = (cores > 0).then(|| busy / cores as f64);

    list.sort_by(|a, b| a.name.cmp(&b.name));
    snap.hosts = list;
    snap.error = r.error;
    snap
}

const HIST_MAX: usize = 1200;

fn push(d: &mut VecDeque<i64>, v: i64) {
    d.push_back(v);
    while d.len() > HIST_MAX {
        d.pop_front();
    }
}

/// Graph history, like btop's deques in each collector.
#[derive(Debug, Default)]
pub struct History {
    pub cpu_total: VecDeque<i64>,
    pub gpu_total: VecDeque<i64>,
    pub host_cpu: HashMap<String, VecDeque<i64>>,
    pub mem_used: VecDeque<i64>,
    pub mem_available: VecDeque<i64>,
    pub mem_cached: VecDeque<i64>,
    pub mem_free: VecDeque<i64>,
    pub swap_used: VecDeque<i64>,
    pub net_rx: HashMap<String, VecDeque<i64>>,
    pub net_tx: HashMap<String, VecDeque<i64>>,
    pub net_top_rx: HashMap<String, f64>,
    pub net_top_tx: HashMap<String, f64>,
    pub net_total_rx: HashMap<String, f64>,
    pub net_total_tx: HashMap<String, f64>,
    pub gpu: HashMap<String, VecDeque<i64>>,
    pub last_time: f64,
}

fn pct(part: f64, total: f64) -> i64 {
    if total > 0.0 {
        (part * 100.0 / total).round() as i64
    } else {
        0
    }
}

impl History {
    pub fn add(&mut self, s: &Snapshot) {
        if !s.ok {
            return;
        }
        let dt = if self.last_time > 0.0 {
            (s.time - self.last_time).clamp(0.0, 3600.0)
        } else {
            0.0
        };
        self.last_time = s.time;
        push(
            &mut self.cpu_total,
            s.cpu_total.unwrap_or(0.0).round() as i64,
        );
        for h in &s.hosts {
            let v = if h.status == Status::Up {
                h.cpu.unwrap_or(0.0).round() as i64
            } else {
                0
            };
            push(self.host_cpu.entry(h.name.clone()).or_default(), v);
        }
        let m = &s.mem;
        push(&mut self.mem_used, pct(m.used, m.total));
        push(&mut self.mem_available, pct(m.available, m.total));
        push(&mut self.mem_free, pct(m.free, m.total));
        push(&mut self.mem_cached, pct(m.cached.unwrap_or(0.0), m.total));
        push(&mut self.swap_used, pct(m.swap_used, m.swap_total));
        for n in &s.nets {
            push(
                self.net_rx.entry(n.name.clone()).or_default(),
                n.rx.round() as i64,
            );
            push(
                self.net_tx.entry(n.name.clone()).or_default(),
                n.tx.round() as i64,
            );
            let top = self.net_top_rx.entry(n.name.clone()).or_default();
            *top = top.max(n.rx);
            let top = self.net_top_tx.entry(n.name.clone()).or_default();
            *top = top.max(n.tx);
            *self.net_total_rx.entry(n.name.clone()).or_default() += n.rx * dt;
            *self.net_total_tx.entry(n.name.clone()).or_default() += n.tx * dt;
        }
        let mut sum = 0.0;
        for g in &s.gpus {
            let u = g.util.unwrap_or(0.0);
            sum += u;
            push(self.gpu.entry(g.key.clone()).or_default(), u.round() as i64);
        }
        if !s.gpus.is_empty() {
            push(
                &mut self.gpu_total,
                (sum / s.gpus.len() as f64).round() as i64,
            );
        }
    }

    /// Fill the graphs from Prometheus history so they are not empty at start.
    pub fn backfill(&mut self, src: &dyn Source, cfg: &Config, q: &Queries, points: usize) {
        let step = (cfg.general.update_ms as f64 / 1000.0).max(1.0);
        let end = now();
        let start = end - step * points as f64;
        let label = cfg.general.host_label.as_str();
        let range = |query: &str| -> Vec<crate::prom::Series> {
            if query.is_empty() {
                return Vec::new();
            }
            src.query_range(query, start, end, step).unwrap_or_default()
        };
        let single = |query: &str| -> Vec<i64> {
            range(query)
                .into_iter()
                .next()
                .map(|s| s.points.iter().map(|p| p.1.round() as i64).collect())
                .unwrap_or_default()
        };
        let fill = |d: &mut VecDeque<i64>, v: Vec<i64>| {
            if d.is_empty() {
                d.extend(v);
            }
        };
        fill(&mut self.cpu_total, single(&q.cpu_total));
        fill(&mut self.mem_used, single(&q.mem_used_pct));
        fill(
            &mut self.mem_available,
            single(&q.mem_used_pct)
                .into_iter()
                .map(|v| 100 - v)
                .collect(),
        );
        fill(&mut self.mem_free, single(&q.mem_free_pct));
        fill(&mut self.mem_cached, single(&q.mem_cached_pct));
        fill(&mut self.swap_used, single(&q.swap_used_pct));
        for query in [&q.cpu, &cfg.devices.cpu] {
            for s in range(query) {
                if let Some(h) = host_of(&s.labels, label) {
                    let v = s.points.iter().map(|p| p.1.round() as i64).collect();
                    fill(self.host_cpu.entry(h).or_default(), v);
                }
            }
        }
        let mut net = |name: &str, rx: &str, tx: &str| {
            fill(self.net_rx.entry(name.to_string()).or_default(), single(rx));
            fill(self.net_tx.entry(name.to_string()).or_default(), single(tx));
        };
        for n in &cfg.net {
            let (rx, tx) = (format!("sum({})", n.rx), format!("sum({})", n.tx));
            net(
                &n.name,
                if n.rx.is_empty() { "" } else { &rx },
                if n.tx.is_empty() { "" } else { &tx },
            );
        }
        net(ALL_HOSTS, &q.rx_all, &q.tx_all);
        for (query, map) in [(&q.rx, &mut self.net_rx), (&q.tx, &mut self.net_tx)] {
            for s in range(query) {
                if let Some(h) = host_of(&s.labels, label) {
                    let v = s.points.iter().map(|p| p.1.round() as i64).collect();
                    fill(map.entry(h).or_default(), v);
                }
            }
        }
        if !cfg.gpu.util.is_empty() {
            let mut per_time: BTreeMap<i64, (f64, u32)> = BTreeMap::new();
            for s in range(&cfg.gpu.util) {
                let h = host_of(&s.labels, label).unwrap_or_default();
                let id = s.labels.get(&cfg.gpu.id_label).cloned().unwrap_or_default();
                for p in &s.points {
                    let e = per_time.entry(p.0 as i64).or_default();
                    e.0 += p.1;
                    e.1 += 1;
                }
                let v = s.points.iter().map(|p| p.1.round() as i64).collect();
                fill(self.gpu.entry(format!("{h}/{id}")).or_default(), v);
            }
            fill(
                &mut self.gpu_total,
                per_time
                    .values()
                    .map(|(s, n)| (s / *n as f64).round() as i64)
                    .collect(),
            );
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::prom::Series;

    /// Answers queries from a table: first entry whose key is a substring of the query.
    pub type Rows = Vec<(Vec<(&'static str, &'static str)>, f64)>;

    pub struct Fake(pub Vec<(&'static str, Rows)>);

    impl Source for Fake {
        fn query(&self, q: &str) -> Result<Vec<Sample>, String> {
            for (key, rows) in &self.0 {
                if q.contains(key) {
                    return Ok(rows
                        .iter()
                        .map(|(l, v)| Sample {
                            labels: l
                                .iter()
                                .map(|(a, b)| (a.to_string(), b.to_string()))
                                .collect(),
                            value: *v,
                        })
                        .collect());
                }
            }
            Ok(Vec::new())
        }
        fn query_range(&self, _: &str, _: f64, _: f64, _: f64) -> Result<Vec<Series>, String> {
            Ok(Vec::new())
        }
    }

    pub fn fake() -> Fake {
        let a = vec![("host", "alpha"), ("role", "ai")];
        let b = vec![("host", "beta"), ("role", "web")];
        let c = vec![("host", "gamma"), ("role", "web")];
        Fake(vec![
            (
                "up{",
                vec![(a.clone(), 1.0), (b.clone(), 1.0), (c.clone(), 0.0)],
            ),
            (
                "avg by (host) (rate(node_cpu",
                vec![(a.clone(), 50.0), (b.clone(), 10.0)],
            ),
            (
                "count by (host) (node_cpu",
                vec![(a.clone(), 12.0), (b.clone(), 4.0)],
            ),
            (
                "node_memory_MemTotal",
                vec![(a.clone(), 1000.0), (b.clone(), 100.0)],
            ),
            (
                "node_memory_MemAvailable",
                vec![(a.clone(), 400.0), (b.clone(), 50.0)],
            ),
            (
                "node_network_receive",
                vec![(a.clone(), 2000.0), (b.clone(), 1000.0)],
            ),
            (
                "snmp_cpu",
                vec![(vec![("host", "switch"), ("grp", "Netz")], 7.0)],
            ),
            ("bmc_off", vec![(vec![("server", "gamma")], 1.0)]),
            (
                "gpu_util",
                vec![(vec![("host", "alpha"), ("gpu", "0"), ("name", "T4")], 30.0)],
            ),
        ])
    }

    pub fn fake_cfg() -> Config {
        let mut cfg = Config::default();
        cfg.general.host_label = "host".into();
        cfg.node.group_label = "role".into();
        cfg.devices.cpu = "snmp_cpu".into();
        cfg.devices.group_label = "grp".into();
        cfg.sleep.query = "bmc_off".into();
        cfg.sleep.label = "server".into();
        cfg.gpu = crate::config::Gpu {
            util: "gpu_util".into(),
            mem_used: String::new(),
            mem_total: String::new(),
            temp: String::new(),
            power: String::new(),
            power_limit: String::new(),
            id_label: "gpu".into(),
            name_label: "name".into(),
        };
        cfg
    }

    #[test]
    fn selectors_join_cleanly() {
        assert_eq!(sel(&["a=\"1\"", "", "b=\"2\""]), "{a=\"1\",b=\"2\"}");
        assert_eq!(sel(&[""]), "{}");
    }

    #[test]
    fn host_names_fall_back_to_instance() {
        let mut l = Labels::new();
        l.insert("instance".into(), "10.0.0.1:9100".into());
        assert_eq!(host_of(&l, "host").unwrap(), "10.0.0.1");
        l.insert("instance".into(), "[::1]:9100".into());
        assert_eq!(host_of(&l, "host").unwrap(), "[::1]");
        l.insert("host".into(), "alpha".into());
        assert_eq!(host_of(&l, "host").unwrap(), "alpha");
    }

    #[test]
    fn snapshot_combines_nodes_devices_and_sleepers() {
        let cfg = fake_cfg();
        let s = collect(&fake(), &cfg, &Queries::new(&cfg));
        assert!(s.ok);
        let names: Vec<&str> = s.hosts.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["alpha", "beta", "gamma", "switch"]);
        let gamma = &s.hosts[2];
        assert_eq!(gamma.status, Status::Sleep);
        let switch = &s.hosts[3];
        assert_eq!(switch.kind, Kind::Device);
        assert_eq!(switch.group, "Netz");
        // (50*12 + 10*4) / 16 = 40
        assert_eq!(s.cpu_total.unwrap().round(), 40.0);
        assert_eq!(s.mem.total, 1100.0);
        assert_eq!(s.mem.used, 650.0);
        assert_eq!(s.hosts[0].mem_pct.unwrap().round(), 60.0);
        let all = s.nets.iter().find(|n| n.name == ALL_HOSTS).unwrap();
        assert_eq!(all.rx, 3000.0);
        assert_eq!(s.gpus.len(), 1);
        assert_eq!(s.gpus[0].name, "T4");
    }

    #[test]
    fn history_tracks_totals() {
        let cfg = fake_cfg();
        let s = collect(&fake(), &cfg, &Queries::new(&cfg));
        let mut h = History::default();
        h.add(&s);
        h.add(&s);
        assert_eq!(h.cpu_total.len(), 2);
        assert_eq!(h.mem_used.back(), Some(&59));
        assert_eq!(h.gpu_total.back(), Some(&30));
        assert_eq!(h.net_top_rx[ALL_HOSTS], 3000.0);
    }
}
