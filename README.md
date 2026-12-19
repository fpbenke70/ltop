# ltop

**ltop** is a resource monitor for a whole *landscape* of hosts. It looks and
behaves like [btop](https://github.com/aristocratos/btop), but instead of one
computer it shows every server, NAS, switch and GPU of a site on one screen.
All data comes from Prometheus; ltop itself never touches a host.

```
╭─┐¹cpu┌─┐menu┌───────────────────┐09:29:36┌────────────────┐PWR 578W PV 236W┌┐- 5000ms +┌╮
│cpu                       ╭─┐site 16/18 up┌──────────────────────────────────╮           │
│                          │Total       ■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■  12%│           │
│                          │backup-nas    1% gateway       2% gpu-node      9%│           │
│                          │db-01         zz web-01       20% nas-02        2%│           │
│⣶⣶⣶⣦⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶ │core-switch   0% web-02        4% monitoring    8%│           │
```

A full description of the boxes, keys and requirements is in the guide:
[English](docs/guide.md) · [Deutsch](docs/anleitung.md).

## Features

* The four btop boxes, with the same proportions, symbols and colours:
  * **cpu** – CPU of the whole landscape as a graph, one meter per host (where
    btop shows one per core), GPUs, summed load, power and battery in the border.
  * **mem** – memory summed over all hosts, filesystems of all hosts and NAS.
  * **net** – download and upload graphs; `b`/`n` switch between the uplink,
    the sum over all hosts and every single host.
  * **proc** – the hosts as a sortable, filterable list with mini graphs, tree
    view by role, and a detail panel per host.
  * **gpu** (key `5`) – one line per GPU.
* Every value is a PromQL expression in the config, so ltop works with
  node_exporter, snmp_exporter, DCGM and your own recording rules.
* Graphs are filled from Prometheus history at start.
* btop themes work unchanged.
* Read-only by design: no actions on hosts, no credentials besides an optional
  bearer token for Prometheus.

## Build

```sh
cargo build --release
./target/release/ltop --help
```

HTTPS towards Prometheus is built in (feature `tls`, on by default; it needs
a C compiler). Server certificates are checked against the system
certificate store. Without TLS: `cargo build --release --no-default-features`.
Rust 1.80 or newer.

### Debian package

```sh
packaging/deb/build-deb.sh          # builds and writes target/debian/ltop_<version>_<arch>.deb
sudo apt install ./target/debian/ltop_*.deb
```

The package contains `/usr/bin/ltop`, the man page `ltop(1)` and the example
config in `/usr/share/doc/ltop/examples/`. A system-wide config goes to
`/etc/ltop/ltop.toml`; it is not part of the package. `--no-tls` builds without
HTTPS, `DEB_MAINTAINER` sets the maintainer field.

## Use

```sh
ltop --write-config > ~/.config/ltop/ltop.toml   # commented example
ltop --check                                     # what does ltop find?
ltop                                             # run
```

Run ltop where Prometheus is reachable, or forward the port:
`ssh -L 9090:127.0.0.1:9090 prometheus-host` and `ltop -u http://127.0.0.1:9090`.

### Keys

| Key | Action |
|---|---|
| `m` `h` `?` `F1` | help |
| `q` `Ctrl-C` | quit |
| `1`–`5` | toggle cpu, mem, net, proc, gpu |
| `+` `-` | update interval |
| `↑` `↓` `PgUp` `PgDn` `Home` `End` | select host |
| `Enter` | host details |
| `←` `→` | sort column |
| `r` | reverse sort |
| `e` | tree view |
| `f` `/` | filter, `Delete` clears it |
| `b` `n` | network source |

## Configuration

See [examples/ltop.toml](examples/ltop.toml). The most important keys:

* `general.prometheus_url`, `general.host_label` (the label that names a host)
* `node.selector`: which node_exporter targets belong to the landscape
* `[devices]`: CPU, memory, filesystems and traffic of devices without
  node_exporter (e.g. from snmp_exporter)
* `[gpu]`, `[power]`, `[sleep]` (hosts switched off on purpose), `[[net]]`
  (uplinks)

## How it relates to btop

ltop is a Rust re-implementation of btop's drawing and interaction model, with
a new data side. [docs/btop-analysis.md](docs/btop-analysis.md) maps every
btop part to its ltop counterpart. Parts derived from btop are listed in
[NOTICE](NOTICE).

## License

ltop is free software: GNU General Public License version 3 or later, see
[LICENSE](LICENSE). It contains work derived from btop, Copyright 2021
Aristocratos, under the Apache License 2.0 ([LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)).
