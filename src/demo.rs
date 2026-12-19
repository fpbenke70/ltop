// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors

//! Demo mode (`ltop --demo`): an invented landscape instead of Prometheus,
//! for screenshots and for trying ltop without a monitoring setup.
//!
//! The demo source answers exactly the queries that [`config`] puts into the
//! configuration. Every value is a smooth function of time plus deterministic
//! noise, so the graphs filled at start (range queries) and the live values
//! (instant queries) fit together, and the same moment always looks the same.

use crate::collect::{now, Queries};
use crate::config::{self, Config};
use crate::prom::{Labels, Sample, Series, Source};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::TAU;

const MIB: f64 = 1024.0 * 1024.0;
const GIB: f64 = 1024.0 * MIB;
const TIB: f64 = 1024.0 * GIB;

/// The display settings of `base` with every data source replaced by a
/// name the demo source answers.
pub fn config(base: &Config) -> Config {
    let mut c = base.clone();
    c.general.name = "demo".into();
    c.general.prometheus_url = "demo (invented data)".into();
    c.general.host_label = "host".into();
    c.general.rate_window = "1m".into();
    c.general.fs_min_gib = 1.0;
    c.node = config::Node {
        selector: r#"job="demo""#.into(),
        group_label: "role".into(),
        ..Default::default()
    };
    c.devices = config::Devices {
        cpu: "demo_device_cpu".into(),
        mem: "demo_device_mem".into(),
        group_label: "group".into(),
        fs_size: "demo_device_fs_size".into(),
        fs_used: "demo_device_fs_used".into(),
        fs_mount_label: "mount".into(),
        rx: "demo_device_rx".into(),
        tx: "demo_device_tx".into(),
    };
    c.gpu = config::Gpu {
        util: "demo_gpu_util".into(),
        mem_used: "demo_gpu_mem_used".into(),
        mem_total: "demo_gpu_mem_total".into(),
        temp: "demo_gpu_temp".into(),
        power: "demo_gpu_power".into(),
        power_limit: "demo_gpu_power_limit".into(),
        id_label: "gpu".into(),
        name_label: "name".into(),
    };
    c.power = config::Power {
        watts: "demo_power_watts".into(),
        pv: "demo_power_pv".into(),
        battery_soc: "demo_battery_soc".into(),
        battery_watts: "demo_battery_watts".into(),
    };
    c.sleep = config::Sleep {
        query: "demo_sleeping".into(),
        label: "host".into(),
    };
    c.net = vec![config::NetSource {
        name: "WAN".into(),
        rx: "demo_wan_rx".into(),
        tx: "demo_wan_tx".into(),
    }];
    c
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Up,
    Sleep,
    Down,
}

/// A server with node_exporter.
struct Node {
    name: &'static str,
    role: &'static str,
    state: State,
    cores: u32,
    mem_gib: f64,
    swap_gib: f64,
    /// CPU percent: base, amplitude, period in seconds.
    cpu: (f64, f64, f64),
    /// Used share of memory.
    mem: f64,
    /// Network bytes per second received and sent.
    net: (f64, f64),
    /// Disk bytes per second read and written.
    disk: (f64, f64),
    days_up: f64,
    kernel: &'static str,
    /// Device, mount point, size in GiB, used share.
    fs: &'static [(&'static str, &'static str, f64, f64)],
    gpus: &'static [&'static str],
}

/// A switch, firewall or NAS without node_exporter (SNMP in real life).
struct Device {
    name: &'static str,
    group: &'static str,
    cpu: (f64, f64, f64),
    mem: f64,
    net: (f64, f64),
    /// Mount, size in TiB, used share.
    fs: &'static [(&'static str, f64, f64)],
}

const K: &str = "6.12.43+deb13-amd64";
const ROOT: &str = "/dev/nvme0n1p2";

#[rustfmt::skip]
const NODES: &[Node] = &[
    Node { name: "web-01", role: "web", state: State::Up, cores: 8, mem_gib: 16.0, swap_gib: 2.0,
        cpu: (22.0, 10.0, 600.0), mem: 0.46, net: (2.4 * MIB, 6.5 * MIB), disk: (0.2 * MIB, 1.1 * MIB),
        days_up: 41.0, kernel: K, fs: &[(ROOT, "/", 230.0, 0.38)], gpus: &[] },
    Node { name: "web-02", role: "web", state: State::Up, cores: 8, mem_gib: 16.0, swap_gib: 2.0,
        cpu: (19.0, 9.0, 640.0), mem: 0.44, net: (2.1 * MIB, 5.9 * MIB), disk: (0.2 * MIB, 0.9 * MIB),
        days_up: 41.0, kernel: K, fs: &[(ROOT, "/", 230.0, 0.36)], gpus: &[] },
    Node { name: "app-01", role: "app", state: State::Up, cores: 16, mem_gib: 64.0, swap_gib: 4.0,
        cpu: (31.0, 12.0, 800.0), mem: 0.63, net: (3.8 * MIB, 2.6 * MIB), disk: (0.6 * MIB, 2.4 * MIB),
        days_up: 17.0, kernel: K, fs: &[(ROOT, "/", 450.0, 0.42)], gpus: &[] },
    Node { name: "app-02", role: "app", state: State::Up, cores: 16, mem_gib: 64.0, swap_gib: 4.0,
        cpu: (27.0, 12.0, 760.0), mem: 0.58, net: (3.5 * MIB, 2.4 * MIB), disk: (0.5 * MIB, 2.1 * MIB),
        days_up: 17.0, kernel: K, fs: &[(ROOT, "/", 450.0, 0.40)], gpus: &[] },
    Node { name: "legacy-01", role: "app", state: State::Down, cores: 4, mem_gib: 8.0, swap_gib: 2.0,
        cpu: (0.0, 0.0, 1.0), mem: 0.0, net: (0.0, 0.0), disk: (0.0, 0.0),
        days_up: 0.0, kernel: K, fs: &[], gpus: &[] },
    Node { name: "db-01", role: "db", state: State::Up, cores: 32, mem_gib: 256.0, swap_gib: 8.0,
        cpu: (38.0, 10.0, 1200.0), mem: 0.81, net: (5.2 * MIB, 7.9 * MIB), disk: (28.0 * MIB, 14.0 * MIB),
        days_up: 96.0, kernel: K,
        fs: &[(ROOT, "/", 450.0, 0.21), ("/dev/md0", "/var/lib/postgresql", 3600.0, 0.57)], gpus: &[] },
    Node { name: "db-02", role: "db", state: State::Up, cores: 32, mem_gib: 256.0, swap_gib: 8.0,
        cpu: (14.0, 5.0, 1100.0), mem: 0.78, net: (7.6 * MIB, 0.9 * MIB), disk: (9.0 * MIB, 13.0 * MIB),
        days_up: 96.0, kernel: K,
        fs: &[(ROOT, "/", 450.0, 0.20), ("/dev/md0", "/var/lib/postgresql", 3600.0, 0.56)], gpus: &[] },
    Node { name: "build-01", role: "ci", state: State::Up, cores: 24, mem_gib: 64.0, swap_gib: 8.0,
        cpu: (46.0, 36.0, 900.0), mem: 0.52, net: (9.5 * MIB, 1.2 * MIB), disk: (6.0 * MIB, 18.0 * MIB),
        days_up: 3.0, kernel: K, fs: &[(ROOT, "/", 900.0, 0.64)], gpus: &[] },
    Node { name: "gpu-01", role: "ai", state: State::Up, cores: 32, mem_gib: 192.0, swap_gib: 8.0,
        cpu: (26.0, 8.0, 700.0), mem: 0.69, net: (1.8 * MIB, 0.7 * MIB), disk: (35.0 * MIB, 1.5 * MIB),
        days_up: 12.0, kernel: K,
        fs: &[(ROOT, "/", 450.0, 0.30), ("/dev/nvme1n1", "/srv/models", 3600.0, 0.71)],
        gpus: &["NVIDIA L40S", "NVIDIA L40S"] },
    Node { name: "gpu-02", role: "ai", state: State::Sleep, cores: 32, mem_gib: 192.0, swap_gib: 8.0,
        cpu: (0.0, 0.0, 1.0), mem: 0.0, net: (0.0, 0.0), disk: (0.0, 0.0),
        days_up: 0.0, kernel: K, fs: &[], gpus: &[] },
    Node { name: "mon-01", role: "ops", state: State::Up, cores: 4, mem_gib: 16.0, swap_gib: 2.0,
        cpu: (9.0, 3.0, 500.0), mem: 0.55, net: (1.1 * MIB, 0.4 * MIB), disk: (0.3 * MIB, 3.2 * MIB),
        days_up: 58.0, kernel: K, fs: &[(ROOT, "/", 900.0, 0.47)], gpus: &[] },
    Node { name: "backup-01", role: "storage", state: State::Up, cores: 8, mem_gib: 32.0, swap_gib: 4.0,
        cpu: (6.0, 4.0, 1800.0), mem: 0.36, net: (12.0 * MIB, 0.3 * MIB), disk: (1.2 * MIB, 11.0 * MIB),
        days_up: 58.0, kernel: K,
        fs: &[(ROOT, "/", 230.0, 0.20), ("/dev/md1", "/srv/backup", 14900.0, 0.68)], gpus: &[] },
];

#[rustfmt::skip]
const DEVICES: &[Device] = &[
    Device { name: "core-sw1", group: "network", cpu: (7.0, 3.0, 900.0), mem: 34.0,
        net: (48.0 * MIB, 46.0 * MIB), fs: &[] },
    Device { name: "edge-fw", group: "network", cpu: (12.0, 6.0, 700.0), mem: 41.0,
        net: (14.0 * MIB, 3.6 * MIB), fs: &[] },
    Device { name: "nas-01", group: "storage", cpu: (11.0, 6.0, 1000.0), mem: 47.0,
        net: (22.0 * MIB, 18.0 * MIB), fs: &[("/volume1", 40.0, 0.62), ("/volume2", 20.0, 0.35)] },
];

/// Every series the demo can answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum M {
    Up,
    Cpu,
    CpuTotal,
    Cores,
    Load(usize),
    MemTotal,
    MemAvail,
    MemFree,
    MemCached,
    SwapTotal,
    SwapFree,
    Rx,
    Tx,
    DiskRead,
    DiskWrite,
    Temp,
    Boot,
    Uname,
    FsSize,
    FsAvail,
    MemUsedPct,
    MemFreePct,
    MemCachedPct,
    SwapUsedPct,
    RxAll,
    TxAll,
    DevCpu,
    DevMem,
    DevRx,
    DevTx,
    DevFsSize,
    DevFsUsed,
    Sleeping,
    GpuUtil,
    GpuMemUsed,
    GpuMemTotal,
    GpuTemp,
    GpuPower,
    GpuPowerLimit,
    Watts,
    Pv,
    Soc,
    BatteryWatts,
    WanRx,
    WanTx,
}

/// Deterministic value in [0, 1) for a name and a step.
fn hash(s: &str, n: i64) -> f64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes().chain(n.to_le_bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth noise in [-1, 1], changing over a few seconds.
fn noise(s: &str, t: f64) -> f64 {
    let x = t / 5.0;
    let k = x.floor();
    let f = x - k;
    let f = f * f * (3.0 - 2.0 * f);
    let a = hash(s, k as i64);
    let b = hash(s, k as i64 + 1);
    (a + (b - a) * f) * 2.0 - 1.0
}

/// Sine with a period in seconds and a phase taken from the name.
fn wave(s: &str, t: f64, period: f64) -> f64 {
    (TAU * t / period + TAU * hash(s, -1)).sin()
}

fn cpu_at(name: &str, c: (f64, f64, f64), t: f64) -> f64 {
    (c.0 + c.1 * wave(name, t, c.2) + 3.0 * noise(name, t)).clamp(0.3, 99.5)
}

fn vary(name: &str, base: f64, t: f64, period: f64, depth: f64) -> f64 {
    (base * (1.0 + depth * wave(name, t, period) + 0.15 * noise(name, t))).max(0.0)
}

fn labels(pairs: &[(&str, &str)]) -> Labels {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn node_labels(n: &Node) -> Labels {
    labels(&[("host", n.name), ("role", n.role), ("job", "demo")])
}

pub struct Demo {
    map: HashMap<String, M>,
    /// Boot times are counted back from here.
    start: f64,
}

impl Demo {
    /// `cfg` must come from [`config`]; the demo answers its queries only.
    pub fn new(cfg: &Config) -> Demo {
        let q = Queries::new(cfg);
        let mut map = HashMap::new();
        let mut add = |s: &str, m: M| {
            if !s.is_empty() {
                map.insert(s.to_string(), m);
            }
        };
        add(&q.up, M::Up);
        add(&q.cpu, M::Cpu);
        add(&q.cpu_total, M::CpuTotal);
        add(&q.cores, M::Cores);
        for (i, l) in q.load.iter().enumerate() {
            add(l, M::Load(i));
        }
        add(&q.mem_total, M::MemTotal);
        add(&q.mem_avail, M::MemAvail);
        add(&q.mem_free, M::MemFree);
        add(&q.mem_cached, M::MemCached);
        add(&q.swap_total, M::SwapTotal);
        add(&q.swap_free, M::SwapFree);
        add(&q.rx, M::Rx);
        add(&q.tx, M::Tx);
        add(&q.disk_read, M::DiskRead);
        add(&q.disk_write, M::DiskWrite);
        add(&q.temp, M::Temp);
        add(&q.boot, M::Boot);
        add(&q.uname, M::Uname);
        add(&q.fs_size, M::FsSize);
        add(&q.fs_avail, M::FsAvail);
        add(&q.mem_used_pct, M::MemUsedPct);
        add(&q.mem_free_pct, M::MemFreePct);
        add(&q.mem_cached_pct, M::MemCachedPct);
        add(&q.swap_used_pct, M::SwapUsedPct);
        add(&q.rx_all, M::RxAll);
        add(&q.tx_all, M::TxAll);
        let d = &cfg.devices;
        add(&d.cpu, M::DevCpu);
        add(&d.mem, M::DevMem);
        add(&d.rx, M::DevRx);
        add(&d.tx, M::DevTx);
        add(&d.fs_size, M::DevFsSize);
        add(&d.fs_used, M::DevFsUsed);
        add(&cfg.sleep.query, M::Sleeping);
        let g = &cfg.gpu;
        add(&g.util, M::GpuUtil);
        add(&g.mem_used, M::GpuMemUsed);
        add(&g.mem_total, M::GpuMemTotal);
        add(&g.temp, M::GpuTemp);
        add(&g.power, M::GpuPower);
        add(&g.power_limit, M::GpuPowerLimit);
        let p = &cfg.power;
        add(&p.watts, M::Watts);
        add(&p.pv, M::Pv);
        add(&p.battery_soc, M::Soc);
        add(&p.battery_watts, M::BatteryWatts);
        for n in &cfg.net {
            // collect asks for the plain query, the backfill for its sum
            add(&n.rx, M::WanRx);
            add(&n.tx, M::WanTx);
            add(&format!("sum({})", n.rx), M::WanRx);
            add(&format!("sum({})", n.tx), M::WanTx);
        }
        Demo { map, start: now() }
    }

    fn up() -> impl Iterator<Item = &'static Node> {
        NODES.iter().filter(|n| n.state == State::Up)
    }

    fn gpu_util(host: &str, i: usize, t: f64) -> f64 {
        let key = format!("{host}/{i}");
        let (base, amp, period) = if i == 0 {
            (64.0, 24.0, 300.0)
        } else {
            (21.0, 16.0, 420.0)
        };
        (base + amp * wave(&key, t, period) + 6.0 * noise(&key, t)).clamp(0.0, 100.0)
    }

    fn gpus(t: f64) -> Vec<(Labels, f64)> {
        let mut v = Vec::new();
        for n in Demo::up() {
            for (i, name) in n.gpus.iter().enumerate() {
                let id = i.to_string();
                let l = labels(&[("host", n.name), ("gpu", &id), ("name", *name)]);
                v.push((l, Demo::gpu_util(n.name, i, t)));
            }
        }
        v
    }

    fn watts(t: f64) -> f64 {
        let nodes: f64 = Demo::up()
            .map(|n| n.cores as f64 * (1.5 + 0.018 * cpu_at(n.name, n.cpu, t)))
            .sum();
        let gpus: f64 = Demo::gpus(t).iter().map(|(_, u)| 80.0 + 2.6 * u).sum();
        620.0 + nodes * 4.0 + gpus
    }

    fn pv(t: f64) -> f64 {
        (3100.0 + 900.0 * wave("pv", t, 5400.0) + 120.0 * noise("pv", t)).max(0.0)
    }

    fn eval(&self, m: M, t: f64) -> Vec<(Labels, f64)> {
        let per_node = |f: &dyn Fn(&Node) -> f64| -> Vec<(Labels, f64)> {
            Demo::up().map(|n| (node_labels(n), f(n))).collect()
        };
        let sum_up = |f: &dyn Fn(&Node) -> f64| -> f64 { Demo::up().map(f).sum() };
        let one = |v: f64| vec![(Labels::new(), v)];
        let mem_used = |n: &Node| n.mem_gib * GIB * (n.mem + 0.03 * wave(n.name, t, 1500.0));
        let swap_used = |n: &Node| n.swap_gib * GIB * (0.06 + 0.04 * (n.mem - 0.4).max(0.0));
        let device = |f: &dyn Fn(&Device) -> f64| -> Vec<(Labels, f64)> {
            DEVICES
                .iter()
                .map(|d| (labels(&[("host", d.name), ("group", d.group)]), f(d)))
                .collect()
        };
        match m {
            M::Up => NODES
                .iter()
                .map(|n| (node_labels(n), if n.state == State::Up { 1.0 } else { 0.0 }))
                .collect(),
            M::Cpu => per_node(&|n| cpu_at(n.name, n.cpu, t)),
            M::CpuTotal => {
                let busy = sum_up(&|n| cpu_at(n.name, n.cpu, t) * n.cores as f64);
                one(busy / sum_up(&|n| n.cores as f64))
            }
            M::Cores => per_node(&|n| n.cores as f64),
            M::Load(i) => {
                let lag = [0.0, 150.0, 450.0][i.min(2)];
                per_node(&|n| n.cores as f64 * cpu_at(n.name, n.cpu, t - lag) / 100.0 * 1.1)
            }
            M::MemTotal => per_node(&|n| n.mem_gib * GIB),
            M::MemAvail => per_node(&|n| n.mem_gib * GIB - mem_used(n)),
            M::MemFree => per_node(&|n| n.mem_gib * GIB * 0.07),
            M::MemCached => per_node(&|n| (n.mem_gib * GIB - mem_used(n)) * 0.7),
            M::SwapTotal => per_node(&|n| n.swap_gib * GIB),
            M::SwapFree => per_node(&|n| n.swap_gib * GIB - swap_used(n)),
            M::Rx => per_node(&|n| vary(n.name, n.net.0, t, 420.0, 0.4)),
            M::Tx => per_node(&|n| vary(&format!("{}tx", n.name), n.net.1, t, 360.0, 0.4)),
            M::DiskRead => per_node(&|n| vary(&format!("{}dr", n.name), n.disk.0, t, 300.0, 0.6)),
            M::DiskWrite => per_node(&|n| vary(&format!("{}dw", n.name), n.disk.1, t, 280.0, 0.6)),
            M::Temp => per_node(&|n| 36.0 + 0.35 * cpu_at(n.name, n.cpu, t) + noise(n.name, t)),
            M::Boot => per_node(&|n| self.start - n.days_up * 86400.0 - 3600.0 * hash(n.name, 7)),
            M::Uname => Demo::up()
                .map(|n| {
                    let mut l = node_labels(n);
                    l.insert("release".into(), n.kernel.into());
                    (l, 1.0)
                })
                .collect(),
            M::FsSize | M::FsAvail => {
                let mut v = Vec::new();
                for n in Demo::up() {
                    for (dev, mount, gib, used) in n.fs {
                        let mut l = node_labels(n);
                        l.insert("device".into(), dev.to_string());
                        l.insert("mountpoint".into(), mount.to_string());
                        let size = gib * GIB;
                        let free = size * (1.0 - used - 0.002 * wave(mount, t, 3000.0));
                        v.push((l, if m == M::FsSize { size } else { free }));
                    }
                }
                v
            }
            M::MemUsedPct => one(100.0 * sum_up(&mem_used) / sum_up(&|n| n.mem_gib * GIB)),
            M::MemFreePct => one(7.0),
            M::MemCachedPct => {
                let total = sum_up(&|n| n.mem_gib * GIB);
                one(70.0 * (total - sum_up(&mem_used)) / total)
            }
            M::SwapUsedPct => one(100.0 * sum_up(&swap_used) / sum_up(&|n| n.swap_gib * GIB)),
            M::RxAll => one(sum_up(&|n| vary(n.name, n.net.0, t, 420.0, 0.4))),
            M::TxAll => one(sum_up(&|n| {
                vary(&format!("{}tx", n.name), n.net.1, t, 360.0, 0.4)
            })),
            M::DevCpu => device(&|d| cpu_at(d.name, d.cpu, t)),
            M::DevMem => device(&|d| d.mem + wave(d.name, t, 2000.0)),
            M::DevRx => device(&|d| vary(d.name, d.net.0, t, 500.0, 0.35)),
            M::DevTx => device(&|d| vary(&format!("{}tx", d.name), d.net.1, t, 450.0, 0.35)),
            M::DevFsSize | M::DevFsUsed => {
                let mut v = Vec::new();
                for d in DEVICES {
                    for (mount, tib, used) in d.fs {
                        let l = labels(&[("host", d.name), ("mount", mount)]);
                        let size = tib * TIB;
                        v.push((l, if m == M::DevFsSize { size } else { size * used }));
                    }
                }
                v
            }
            M::Sleeping => NODES
                .iter()
                .filter(|n| n.state == State::Sleep)
                .map(|n| (labels(&[("host", n.name)]), 1.0))
                .collect(),
            M::GpuUtil => Demo::gpus(t),
            M::GpuMemTotal => Demo::gpus(t)
                .into_iter()
                .map(|(l, _)| (l, 46068.0 * MIB))
                .collect(),
            M::GpuMemUsed => Demo::gpus(t)
                .into_iter()
                .map(|(l, u)| (l, 46068.0 * MIB * (0.32 + u / 220.0)))
                .collect(),
            M::GpuTemp => Demo::gpus(t)
                .into_iter()
                .map(|(l, u)| (l, 34.0 + 0.42 * u))
                .collect(),
            M::GpuPower => Demo::gpus(t)
                .into_iter()
                .map(|(l, u)| (l, 80.0 + 2.6 * u))
                .collect(),
            M::GpuPowerLimit => Demo::gpus(t).into_iter().map(|(l, _)| (l, 350.0)).collect(),
            M::Watts => one(Demo::watts(t)),
            M::Pv => one(Demo::pv(t)),
            M::Soc => one(64.0 + 12.0 * wave("soc", t, 7200.0)),
            // positive = discharging: the battery covers what the sun does not
            M::BatteryWatts => one(((Demo::watts(t) - Demo::pv(t)) * 0.8).clamp(-2500.0, 2500.0)),
            M::WanRx => one(vary("wan", 13.0 * MIB, t, 480.0, 0.45)),
            M::WanTx => one(vary("wantx", 3.4 * MIB, t, 400.0, 0.45)),
        }
    }

    fn lookup(&self, q: &str) -> Result<M, String> {
        self.map
            .get(q)
            .copied()
            .ok_or_else(|| format!("demo: no data for {q}"))
    }
}

impl Source for Demo {
    fn query(&self, q: &str) -> Result<Vec<Sample>, String> {
        let m = self.lookup(q)?;
        Ok(self
            .eval(m, now())
            .into_iter()
            .map(|(labels, value)| Sample { labels, value })
            .collect())
    }

    fn query_range(&self, q: &str, start: f64, end: f64, step: f64) -> Result<Vec<Series>, String> {
        let m = self.lookup(q)?;
        let mut series: BTreeMap<Labels, Vec<(f64, f64)>> = BTreeMap::new();
        let step = step.max(1.0);
        let mut t = start;
        while t <= end + 1e-6 {
            for (l, v) in self.eval(m, t) {
                series.entry(l).or_default().push((t, v));
            }
            t += step;
        }
        Ok(series
            .into_iter()
            .map(|(labels, points)| Series { labels, points })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::{collect, History, Kind, Status, ALL_HOSTS};

    #[test]
    fn demo_answers_every_query() {
        let cfg = config(&Config::default());
        let demo = Demo::new(&cfg);
        let s = collect(&demo, &cfg, &Queries::new(&cfg));
        assert!(s.ok);
        assert_eq!(s.error, None);
        assert_eq!(s.hosts.len(), NODES.len() + DEVICES.len());
        let get = |name: &str| s.hosts.iter().find(|h| h.name == name).unwrap();
        assert_eq!(get("gpu-02").status, Status::Sleep);
        assert_eq!(get("legacy-01").status, Status::Down);
        assert_eq!(get("nas-01").kind, Kind::Device);
        assert_eq!(get("db-01").group, "db");
        assert!(get("web-01").kernel.is_some());
        assert_eq!(s.gpus.len(), 2);
        assert!(s
            .gpus
            .iter()
            .all(|g| g.mem_total.is_some() && g.power.is_some()));
        assert!(s.power.watts.unwrap() > 0.0 && s.power.soc.is_some());
        assert!(s.nets.iter().any(|n| n.name == "WAN" && n.rx > 0.0));
        assert!(s.nets.iter().any(|n| n.name == ALL_HOSTS && n.rx > 0.0));
        assert!(s.fs.iter().any(|f| f.mount == "/volume1"));
        let cpu = s.cpu_total.unwrap();
        assert!(cpu > 0.0 && cpu < 100.0);
    }

    #[test]
    fn demo_fills_history() {
        let cfg = config(&Config::default());
        let demo = Demo::new(&cfg);
        let mut h = History::default();
        h.backfill(&demo, &cfg, &Queries::new(&cfg), 50);
        assert!(h.cpu_total.len() >= 50);
        assert!(h.net_rx["WAN"].len() >= 50);
        assert!(h.host_cpu["core-sw1"].len() >= 50);
        assert!(h.gpu["gpu-01/1"].len() >= 50);
    }

    #[test]
    fn values_are_deterministic() {
        let cfg = config(&Config::default());
        let demo = Demo::new(&cfg);
        assert_eq!(
            demo.eval(M::CpuTotal, 1000.0),
            demo.eval(M::CpuTotal, 1000.0)
        );
        assert_ne!(
            demo.eval(M::CpuTotal, 1000.0),
            demo.eval(M::CpuTotal, 4000.0)
        );
    }
}
