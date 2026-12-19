# ltop – Anleitung

[English](guide.md)

ltop zeigt die Auslastung einer ganzen Landschaft von Hosts auf einer
Terminalseite. Es sieht aus und bedient sich wie btop: Wo btop Kerne und
Prozesse eines Rechners zeigt, zeigt ltop die Hosts und Geräte vieler
Rechner. Alle Werte kommen aus Prometheus. ltop liest nur und verändert an
den Hosts nichts.

## Was ltop zeigt

| Box (Taste) | Inhalt |
|---|---|
| **cpu** (1) | **Graph:** oben die CPU-Last der ganzen Landschaft, unten gespiegelt die GPU-Last (ohne GPUs der Speicher).<br>**Hostliste:** je Host ein Feld mit Last und Temperatur. Absichtlich ausgeschaltete Hosts stehen als `sleep`, nicht als Ausfall.<br>**Summen:** Gesamtlast, summierter Load Average, Zahl der Kerne.<br>**Oberer Rahmen:** Uhr, Leistungsaufnahme, PV-Leistung und Ladestand des Speichers, falls eingerichtet. |
| **mem** (2) | Arbeitsspeicher aller Hosts zusammen (belegt, verfügbar, Cache, frei, Swap), daneben die Dateisysteme von Hosts und Geräten mit Füllstand. |
| **net** (3) | Download und Upload als Graph mit aktueller Rate, Höchstwert und Summe seit dem Start. `b` / `n` wechseln zwischen den eingerichteten Quellen (z. B. einem Uplink), allen Hosts zusammen und jedem einzelnen Host. |
| **proc** (4) | Tabelle aller Hosts mit Load, Temperatur, Netz, Speicher und CPU samt kleinem Verlaufsgraph. |
| **gpu** (5) | Eine Zeile je GPU mit Last, Speicher und Temperatur. |

### Tasten

| Taste | Wirkung |
|---|---|
| `m` `h` `?` `F1` | Hilfe |
| `q` `Strg-C` | beenden |
| `1`–`5` | cpu, mem, net, proc, gpu ein- oder ausblenden |
| `+` `-` | Aktualisierungsintervall (Standard 5 s, mindestens 0,5 s) |
| `↑` `↓` `Bild↑` `Bild↓` `Pos1` `Ende` | Host auswählen |
| `Enter` | Hostdetails: Laufzeit, Kernel, Kerne, Speicher, Netz, Datenträger, GPU |
| `←` `→` | Sortierspalte |
| `r` | Sortierung umkehren |
| `e` | Baumansicht (Hosts gruppiert) |
| `f` `/` | Filter; `Entf` hebt ihn auf |
| `b` `n` | vorige / nächste Netzquelle |

Beim Start füllt ltop die Graphen aus dem Verlauf in Prometheus; sie sind
also nicht erst nach einigen Minuten gefüllt.

### Demo

`ltop --demo` braucht kein Prometheus: Es zeigt eine erfundene Landschaft
(Server in mehreren Rollen, einer schlafend und einer ausgefallen, Switches,
ein NAS, zwei GPUs, Strom und ein Uplink). Theme und Anzeige kommen weiter aus
der Konfiguration. Zusammen mit `--snapshot` entstehen so Bilder ohne echte
Hostnamen; `tools/ansi2svg.py` macht aus einem solchen Bild ein SVG:

```sh
ltop --demo --snapshot 120x36 > frame.ansi
python3 tools/ansi2svg.py frame.ansi ltop.svg 120x36
```

### Ohne Bildschirm

* `ltop --check` fragt einmal ab und listet, was es gefunden hat: Hosts,
  Zustand, Kerne, Dateisysteme, GPUs, Netzquellen, Strom.
* `ltop --snapshot 120x36` zeichnet ein Bild dieser Größe in die Ausgabe;
  `--keys e,down,enter` drückt vorher Tasten.

### Aussehen

btop-Themes funktionieren unverändert (`-t NAME` oder `theme =`; ltop sucht
in `~/.config/ltop/themes`, `~/.config/btop/themes`,
`/usr/local/share/btop/themes` und `/usr/share/btop/themes`). Standard ist
Truecolor, `-l` schaltet auf 256 Farben, `--tty` auf einfache Graphzeichen
für die Linux-Konsole.

## Voraussetzungen

### Prometheus

Prometheus ist die einzige Datenquelle und muss von dort, wo ltop läuft,
per HTTP erreichbar sein.

* Standard ist `http://127.0.0.1:9090`; ändern mit `prometheus_url` oder
  `-u URL`.
* Lauscht Prometheus nur auf Loopback, läuft ltop auf diesem Rechner oder
  über einen Tunnel: `ssh -N -L 9090:127.0.0.1:9090 prometheus-host`, dann
  `ltop -u http://127.0.0.1:9090`.
* ltop braucht kein Konto und keine Rechte. Für ein geschütztes Prometheus
  steht ein Bearer-Token in einer Datei, die `bearer_token_file` nennt.
* HTTPS geht ohne Weiteres (`prometheus_url = "https://…"`). Das
  Serverzertifikat wird gegen den Zertifikatsspeicher des Systems geprüft
  (`ca-certificates`); bei einer eigenen CA deren Zertifikat dort
  einspielen (`/usr/local/share/ca-certificates/`, dann
  `update-ca-certificates`). Builds mit `--no-default-features` können kein
  HTTPS.
* ltop nutzt die Abfrage-API für Zeitpunkte und Zeiträume
  (`/api/v1/query`, `/api/v1/query_range`).

### Metriken

| Teil | Quelle | Wofür |
|---|---|---|
| Hosts | node_exporter: `up`, `node_cpu_seconds_total`, `node_load1/5/15`, `node_memory_*`, `node_filesystem_*`, `node_network_*_bytes_total`, `node_disk_*_bytes_total`, `node_hwmon_temp_celsius`, `node_boot_time_seconds`, `node_uname_info` | alles je Host; Pflicht |
| Geräte | beliebiges PromQL in `[devices]`, z. B. aus dem snmp_exporter | Switches, NAS, Firewalls ohne node_exporter |
| GPUs | `[gpu]`, Standard NVIDIA DCGM Exporter | GPU-Zeilen und gpu-Box |
| Strom | `[power]` | Leistung, PV und Speicher im cpu-Rahmen |
| Schlaf | `[sleep]`, z. B. Einschaltzustand aus dem BMC | `sleep` statt `down` |
| Uplinks | `[[net]]` | weitere Quellen in der net-Box |

Pflicht ist nur der node_exporter-Teil. Fehlt eine weitere Quelle, bleibt
ihr Teil leer. Antwortet Prometheus nicht, zeigt ltop „Prometheus not
reachable“ und versucht es weiter.

Hosts heißen nach `host_label` (Standard `instance`, ohne Port). Fügt die
eigene Umgebung ein Label wie `host` oder `nodename` hinzu, dieses
eintragen. Raten rechnet ltop über `rate_window` (Standard `1m`); das
sollte mindestens vier Abfrageintervalle abdecken. Quellen, die nur alle
paar Minuten abgefragt werden (oft SNMP), brauchen in ihrer eigenen Abfrage
ein längeres Fenster, z. B. `[15m]`.

### Konfiguration

ltop liest die erste vorhandene von `~/.config/ltop/ltop.toml` und
`/etc/ltop/ltop.toml` oder die mit `-c` genannte Datei. Jeder Schlüssel ist
optional; eine leere Datei ergibt die Standardwerte. `ltop --write-config`
gibt ein kommentiertes Beispiel aus (mit dem Debian-Paket auch unter
`/usr/share/doc/ltop/examples/ltop.toml`). Alle Quellen sind PromQL, ltop
passt sich also ohne Codeänderung an eine Landschaft an.

Zuerst `[node] selector` setzen (welche node_exporter-Ziele zur Landschaft
gehören) und `group_label` (Gruppen der Baumansicht), dann mit
`ltop --check` prüfen.

### Terminal

* Mindestens 80×24 Zeichen; darunter zeigt ltop nur einen Hinweis. Mehr
  Platz zeigt mehr: GPU-Zeilen in der cpu-Box erscheinen nur, wenn die
  Hostliste Platz lässt; sonst die gpu-Box (Taste 5).
* UTF-8 für Rahmen und Braille-Graphen (`--tty` kommt ohne Braille aus).
* Truecolor empfohlen, 256 Farben gehen.

### Installation

* Debian-Paket: `packaging/deb/build-deb.sh`, dann
  `sudo apt install ./target/debian/ltop_<version>_<arch>.deb`. Es braucht
  nur `libc6` und `libgcc-s1` (Versionen vom Baurechner, auf Debian 13
  gebaut z. B. `libc6 (>= 2.39)`).
* Aus den Quellen: Rust 1.80 oder neuer, `cargo build --release`.

### Last

Je Aktualisierung gehen einige Dutzend Abfragen an Prometheus; beim
Standardtakt von 5 s ist das wenig. ltop betreibt keinen Dienst: Last
entsteht nur, solange jemand es geöffnet hat. Mehrere Nutzer sind mehrere
Clients.
