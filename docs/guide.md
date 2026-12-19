# ltop guide

[Deutsch](anleitung.md)

ltop shows the load of a whole landscape of hosts on one terminal page. It
looks and handles like btop: where btop shows cores and processes of one
machine, ltop shows the hosts and devices of many. Every value comes from
Prometheus. ltop only reads; it never acts on the hosts it shows.

## What ltop shows

| Box (key) | Content |
|---|---|
| **cpu** (1) | **Graph:** CPU load of the whole landscape at the top; GPU load (or memory, without GPUs) mirrored at the bottom.<br>**Host list:** one cell per host with load and temperature. Hosts switched off on purpose show as `sleep`, not as down.<br>**Totals:** total load, summed load average, number of cores.<br>**Top border:** clock, power draw, solar production and battery charge, if configured. |
| **mem** (2) | Memory of all hosts together (used, available, cached, free, swap); next to it the filesystems of hosts and devices with their fill level. |
| **net** (3) | Download and upload as graphs with current rate, peak and total since start. `b` / `n` switch between the configured sources (e.g. an uplink), all hosts together and every single host. |
| **proc** (4) | Table of all hosts with load, temperature, network, memory and CPU with a small history graph. |
| **gpu** (5) | One line per GPU with load, memory and temperature. |

### Keys

| Key | Action |
|---|---|
| `m` `h` `?` `F1` | help |
| `q` `Ctrl-C` | quit |
| `1`–`5` | show or hide cpu, mem, net, proc, gpu |
| `+` `-` | update interval (default 5 s, at least 0.5 s) |
| `↑` `↓` `PgUp` `PgDn` `Home` `End` | select a host |
| `Enter` | host details: uptime, kernel, cores, memory, network, disks, GPU |
| `←` `→` | sort column |
| `r` | reverse sorting |
| `e` | tree view (hosts grouped) |
| `f` `/` | filter; `Delete` clears it |
| `b` `n` | previous / next network source |

At start ltop fills its graphs from Prometheus history, so they are not
empty during the first minutes.

### Demo

`ltop --demo` needs no Prometheus: it shows an invented landscape (servers in
several roles, one sleeping and one down, switches, a NAS, two GPUs, power
and an uplink). Theme and display settings still come from the config.
Together with `--snapshot` it gives pictures without real host names;
`tools/ansi2svg.py` turns such a frame into an SVG:

```sh
ltop --demo --snapshot 120x36 > frame.ansi
python3 tools/ansi2svg.py frame.ansi ltop.svg 120x36
```

### Without a screen

* `ltop --check` queries once and lists what it found: hosts, status,
  cores, filesystems, GPUs, network sources, power.
* `ltop --snapshot 120x36` draws one frame of that size to standard output;
  `--keys e,down,enter` presses keys first.

### Look

btop themes work unchanged (`-t NAME` or `theme =`; ltop looks in
`~/.config/ltop/themes`, `~/.config/btop/themes`, `/usr/local/share/btop/themes`
and `/usr/share/btop/themes`). Truecolor by default, `-l` for 256 colours,
`--tty` for plain graph symbols on a Linux console.

## Requirements

### Prometheus

Prometheus is the only data source and must be reachable over HTTP from
where ltop runs.

* Default URL `http://127.0.0.1:9090`; set `prometheus_url` or pass
  `-u URL`.
* If Prometheus listens on loopback only, run ltop on that machine or
  forward the port: `ssh -N -L 9090:127.0.0.1:9090 prometheus-host`, then
  `ltop -u http://127.0.0.1:9090`.
* ltop needs no account and no privileges. For a protected Prometheus put a
  bearer token into a file and name it in `bearer_token_file`.
* HTTPS works out of the box (`prometheus_url = "https://…"`). The server
  certificate is checked against the system certificate store
  (`ca-certificates`); for an internal CA, install its certificate there
  (`/usr/local/share/ca-certificates/`, then `update-ca-certificates`).
  Builds with `--no-default-features` have no HTTPS.
* ltop uses the instant query and range query API (`/api/v1/query`,
  `/api/v1/query_range`).

### Metrics

| Part | Source | Needed for |
|---|---|---|
| Hosts | node_exporter: `up`, `node_cpu_seconds_total`, `node_load1/5/15`, `node_memory_*`, `node_filesystem_*`, `node_network_*_bytes_total`, `node_disk_*_bytes_total`, `node_hwmon_temp_celsius`, `node_boot_time_seconds`, `node_uname_info` | everything per host; required |
| Devices | any PromQL in `[devices]`, e.g. from snmp_exporter | switches, NAS, firewalls without node_exporter |
| GPUs | `[gpu]`, NVIDIA DCGM exporter by default | GPU lines and gpu box |
| Power | `[power]` | power, solar and battery in the cpu border |
| Sleep | `[sleep]`, e.g. a BMC power state | `sleep` instead of `down` |
| Uplinks | `[[net]]` | extra sources in the net box |

Only the node_exporter part is required. A missing optional source leaves
its part empty. If Prometheus does not answer, ltop shows "Prometheus not
reachable" and keeps trying.

Hosts are named by `host_label` (default `instance`, port removed). Set it
to a label such as `host` or `nodename` if your setup adds one. Rates use
`rate_window` (default `1m`); it should cover at least four scrape
intervals. Sources scraped only every few minutes (often SNMP) need a
longer window in their own query, e.g. `[15m]`.

### Configuration

ltop reads the first of `~/.config/ltop/ltop.toml` and `/etc/ltop/ltop.toml`,
or the file given with `-c`. Every key is optional; an empty file gives the
defaults. `ltop --write-config` prints a commented example (also in
`/usr/share/doc/ltop/examples/ltop.toml` with the Debian package). All
sources are PromQL, so ltop adapts to a landscape without code changes.

Start with `[node] selector` (which node_exporter targets belong to the
landscape) and `group_label` (grouping in the tree view), then check with
`ltop --check`.

### Terminal

* At least 80×24 characters; below that ltop shows a notice only. More
  space shows more: GPU lines in the cpu box appear only when the host list
  leaves room, otherwise use the gpu box (key 5).
* UTF-8 for box lines and braille graphs (`--tty` without braille).
* Truecolor recommended, 256 colours work.

### Installation

* Debian package: `packaging/deb/build-deb.sh`, then
  `sudo apt install ./target/debian/ltop_<version>_<arch>.deb`. It needs
  only `libc6` and `libgcc-s1` (versions from the build system, e.g.
  `libc6 (>= 2.39)` when built on Debian 13).
* From source: Rust 1.80 or newer, `cargo build --release`.

### Load

Each update sends a few dozen queries to Prometheus; at the default 5 s
interval that is light. ltop runs no service: there is load only while
someone has it open. Several users mean several clients.
