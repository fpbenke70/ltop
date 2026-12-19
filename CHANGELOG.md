# Changelog

## 0.2.0 – 2026-12-19

* `--demo`: an invented landscape instead of Prometheus (servers, devices,
  GPUs, power, uplink; graphs filled at start), for a first look and for
  screenshots. `tools/ansi2svg.py` turns a `--snapshot` frame into SVG; the
  README shows three such pictures.

## 0.1.2 – 2026-12-19

* HTTPS towards Prometheus is on by default (feature `tls`). Certificates
  are checked against the system store, so an internal CA installed there
  works; the Debian package recommends `ca-certificates`. Build without TLS
  with `--no-default-features` (`build-deb.sh --no-tls`).
* Guide in English (`docs/guide.md`) and German (`docs/anleitung.md`):
  boxes, keys, metrics and requirements.
* GitHub workflow: `actions/checkout` and `actions/upload-artifact` v7
  (Node.js 24 instead of the deprecated Node.js 20).
* GitHub workflow: a pushed tag `vX.Y.Z` creates a release with the Debian
  package and `SHA256SUMS`.

## 0.1.1 – 2026-12-19

* Debian package: `packaging/deb/build-deb.sh` builds `ltop_<version>_<arch>.deb`
  with the binary, a man page (`docs/ltop.1`), the example config and the
  copyright file. ltop reads `/etc/ltop/ltop.toml` if there is no user config.

## 0.1.0 – 2026-12-19

First version.

* cpu, mem, net, proc and gpu boxes after btop, fed by Prometheus.
* Hosts from node_exporter, devices from any PromQL source (e.g. SNMP),
  GPUs, power and battery, hosts asleep on purpose.
* Sorting, filter, tree view, host details, network source switching.
* Graph backfill from Prometheus history.
* btop themes, truecolor and 256 colours, braille, block and tty graphs.
* `--check`, `--snapshot WxH` with `--keys`, `--write-config`.
