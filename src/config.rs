// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors

//! Configuration file (`ltop.toml`). Every key has a default, so an empty file
//! gives a working setup for any Prometheus that scrapes node_exporter.

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub node: Node,
    pub devices: Devices,
    pub gpu: Gpu,
    pub power: Power,
    pub sleep: Sleep,
    /// Extra network sources for the net box, e.g. the internet uplink.
    pub net: Vec<NetSource>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    /// Name of the landscape, shown on the cpu box.
    pub name: String,
    pub prometheus_url: String,
    /// File holding a bearer token for Prometheus (optional).
    pub bearer_token_file: String,
    pub timeout_ms: u64,
    pub update_ms: u64,
    /// Fill the graphs from Prometheus history at start.
    pub backfill: bool,
    pub theme: String,
    pub truecolor: bool,
    pub rounded_corners: bool,
    /// braille, block or tty
    pub graph_symbol: String,
    /// Boxes shown at start: cpu mem net proc gpu
    pub shown_boxes: String,
    /// Label that names a host in all queries.
    pub host_label: String,
    /// Range for rate() in all queries.
    pub rate_window: String,
    /// host, group, cpu, mem, load, temp, net, uptime
    pub proc_sorting: String,
    pub proc_reversed: bool,
    pub proc_tree: bool,
    pub show_temps: bool,
    pub mem_graphs: bool,
    /// Hide filesystems smaller than this (GiB).
    pub fs_min_gib: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Node {
    /// Label matchers selecting node_exporter targets, without braces.
    pub selector: String,
    /// Label holding the role or group of a host (tree view, proc column).
    pub group_label: String,
    pub net_device_exclude: String,
    pub fs_type_exclude: String,
}

/// Devices without node_exporter (switches, NAS, firewalls via SNMP …).
/// Each query returns one series per device, labelled with `general.host_label`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Devices {
    /// CPU utilisation in percent.
    pub cpu: String,
    /// Memory utilisation in percent.
    pub mem: String,
    pub group_label: String,
    /// Filesystem size and used bytes, one series per filesystem.
    pub fs_size: String,
    pub fs_used: String,
    pub fs_mount_label: String,
    /// Network traffic in bytes per second, summed per device.
    pub rx: String,
    pub tx: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gpu {
    /// Utilisation in percent; leave empty to switch GPUs off.
    pub util: String,
    pub mem_used: String,
    pub mem_total: String,
    pub temp: String,
    pub power: String,
    pub power_limit: String,
    pub id_label: String,
    pub name_label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Power {
    /// Total power draw of the landscape in watts (summed).
    pub watts: String,
    /// Solar production in watts.
    pub pv: String,
    /// Battery state of charge in percent.
    pub battery_soc: String,
    /// Battery power in watts (positive = discharging).
    pub battery_watts: String,
}

/// Hosts that are switched off on purpose (servers on demand) are shown as
/// "sleep" instead of "down".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sleep {
    /// Returns one series per sleeping host.
    pub query: String,
    /// Label naming the host in that query.
    pub label: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetSource {
    pub name: String,
    /// Bytes per second received (summed).
    pub rx: String,
    /// Bytes per second sent (summed).
    pub tx: String,
}

impl Default for General {
    fn default() -> Self {
        General {
            name: "landscape".into(),
            prometheus_url: "http://127.0.0.1:9090".into(),
            bearer_token_file: String::new(),
            timeout_ms: 4000,
            update_ms: 5000,
            backfill: true,
            theme: "Default".into(),
            truecolor: true,
            rounded_corners: true,
            graph_symbol: "braille".into(),
            shown_boxes: "cpu mem net proc".into(),
            host_label: "instance".into(),
            rate_window: "1m".into(),
            proc_sorting: "cpu".into(),
            proc_reversed: false,
            proc_tree: false,
            show_temps: true,
            mem_graphs: true,
            fs_min_gib: 1.0,
        }
    }
}

impl Default for Node {
    fn default() -> Self {
        Node {
            selector: r#"job=~"node.*""#.into(),
            group_label: "job".into(),
            net_device_exclude: "lo|veth.*|docker.*|br-.*|virbr.*|cni.*|flannel.*|vxlan.*|tailscale.*|wg.*|tun.*|tap.*".into(),
            fs_type_exclude: "tmpfs|devtmpfs|overlay|squashfs|ramfs|vfat|nsfs|autofs|fuse.*|nfs.*|cifs".into(),
        }
    }
}

impl Default for Gpu {
    fn default() -> Self {
        // NVIDIA DCGM exporter names; set util = "" to switch GPUs off.
        Gpu {
            util: "DCGM_FI_DEV_GPU_UTIL".into(),
            mem_used: "DCGM_FI_DEV_FB_USED * 1048576".into(),
            mem_total: "(DCGM_FI_DEV_FB_USED + DCGM_FI_DEV_FB_FREE) * 1048576".into(),
            temp: "DCGM_FI_DEV_GPU_TEMP".into(),
            power: "DCGM_FI_DEV_POWER_USAGE".into(),
            power_limit: String::new(),
            id_label: "gpu".into(),
            name_label: "modelName".into(),
        }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(x));
    }
    if let Some(h) = std::env::var_os("HOME") {
        return Some(PathBuf::from(h).join(".config"));
    }
    std::env::var_os("APPDATA").map(PathBuf::from)
}

/// Where the config is looked for when no path is given.
pub fn default_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = config_dir() {
        v.push(d.join("ltop").join("ltop.toml"));
    }
    v.push(PathBuf::from("/etc/ltop/ltop.toml"));
    v
}

pub fn parse(text: &str) -> Result<Config, String> {
    let cfg: Config = toml::from_str(text).map_err(|e| e.to_string())?;
    cfg.validate()?;
    Ok(cfg)
}

pub fn load(path: Option<&str>) -> Result<(Config, Option<PathBuf>), String> {
    let candidates: Vec<PathBuf> = match path {
        Some(p) => vec![PathBuf::from(p)],
        None => default_paths(),
    };
    for p in candidates {
        if p.is_file() {
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let cfg = parse(&text).map_err(|e| format!("{}: {e}", p.display()))?;
            return Ok((cfg, Some(p)));
        }
        if path.is_some() {
            return Err(format!("{}: no such file", p.display()));
        }
    }
    Ok((Config::default(), None))
}

impl Config {
    fn validate(&self) -> Result<(), String> {
        let g = &self.general;
        if g.update_ms < 500 {
            return Err("general.update_ms must be at least 500".into());
        }
        if g.host_label.is_empty() {
            return Err("general.host_label must not be empty".into());
        }
        for n in &self.net {
            if n.name.is_empty() || (n.rx.is_empty() && n.tx.is_empty()) {
                return Err("every [[net]] needs a name and rx or tx".into());
            }
        }
        Ok(())
    }
}

/// The commented example written by `ltop --write-config`.
pub const EXAMPLE: &str = include_str!("../examples/ltop.toml");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        let c = parse("").unwrap();
        assert_eq!(c.general.update_ms, 5000);
        assert_eq!(c.general.host_label, "instance");
        assert!(c.net.is_empty());
    }

    #[test]
    fn example_config_parses() {
        let c = parse(EXAMPLE).unwrap();
        assert!(!c.general.prometheus_url.is_empty());
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(parse("[general]\nupdate_msec = 1000\n").is_err());
        assert!(parse("[general]\nupdate_ms = 100\n").is_err());
    }

    #[test]
    fn net_sources_are_read() {
        let c = parse("[[net]]\nname = \"WAN\"\nrx = \"a\"\ntx = \"b\"\n").unwrap();
        assert_eq!(c.net.len(), 1);
        assert_eq!(c.net[0].name, "WAN");
    }
}
