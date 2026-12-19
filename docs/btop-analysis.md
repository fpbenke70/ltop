# From btop to ltop

ltop keeps btop's logic, semantics and look, but its subject is a whole
landscape of hosts instead of one computer. This note records how btop is built
(as of commit `d6bc536`, December 2026) and how each part maps to ltop.

## How btop is built

| btop file | Role |
|---|---|
| `btop.cpp` | Start-up, signal handling, the main loop. A *Runner* thread collects and draws; the main thread reads input. The clock in the cpu box ticks every second. |
| `linux/btop_collect.cpp` (and the BSD/macOS siblings) | Reads `/proc`, `/sys`, sensors, NVML/ROCm for one machine. Keeps the history of every value in `deque<long long>`. |
| `btop_draw.cpp` | All drawing. `createBox` (outline, numbered title `┐¹cpu┌`), `Meter` (squares along a 101-step gradient), `Graph` (braille, block or tty symbols, two samples per character, inverted variant), `calcSizes` (box proportions), and `Cpu::draw`, `Mem::draw`, `Net::draw`, `Proc::draw`, `Gpu::draw`. |
| `btop_theme.cpp` | Theme keys and the default theme, gradients from `*_start/_mid/_end`, truecolor and 256-colour output, theme files `theme[key]="#rrggbb"`. |
| `btop_input.cpp` | Key map: `q` quit, `m` menu, `1`–`5` toggle boxes, `+`/`-` interval, arrows select, `Enter` detail, `f` filter, `e` tree, `r` reverse, `←`/`→` sort, `b`/`n` interface. |
| `btop_menu.cpp`, `btop_config.cpp` | Menus, the options dialog, `btop.conf`. |
| `btop_tools.cpp` | Escape sequences (`Mv::to`, `Fx`), string helpers, `floating_humanizer`, uptime formatting. |

### Drawing model

btop writes escape sequences directly (no TUI library). Each box is drawn
at absolute positions; graphs move the cursor down and left between rows.
A braille cell carries two samples (left and right column of dots), each with
five levels, which gives btop its smooth graphs. Colours come from 101-step
gradients, indexed by the value in percent.

### Box proportions (`calcSizes`)

* cpu: full width, 32 % of the height (at least 8 rows); an inner box on the
  right holds one meter per core, in as many columns as needed.
* mem: 45 % of the width when proc is shown, the rest of the height minus net;
  a divider splits memory and disks.
* net: 45 % of the width, 28 % of the height, download graph on top, upload
  graph inverted below, an inner box with rate, top and total.
* proc: 55 % of the width, everything below cpu.

## Mapping

| btop | ltop |
|---|---|
| one machine, data from `/proc` | many hosts, data from the Prometheus HTTP API |
| cpu box: total CPU graph, one meter per **core** | landscape CPU (weighted by cores) graph, one meter per **host**; devices without node_exporter (switches, NAS) report their CPU via SNMP |
| lower cpu graph | average GPU utilisation (memory if there is no GPU) |
| battery in the cpu box border | power draw, solar production and battery charge of the site |
| load average | sum of load averages over all hosts, total core count |
| GPU lines in the cpu box, gpu boxes `5`–`0` | GPU lines in the cpu box, one gpu box `5` with a line per GPU |
| mem box: used / available / cached / free / swap | the same, summed over all hosts |
| disks | filesystems of all hosts and storage devices |
| net box, `b`/`n` switch interface | `b`/`n` switch network source: uplinks from the config, the sum over all hosts, every host |
| proc box: processes | hosts; columns group, uptime, load, temperature, network, memory, CPU with a mini graph |
| proc tree | hosts grouped by role or device group |
| process detail (Enter) | host detail: status, uptime, kernel, cores, load, memory, network, disk I/O, GPUs, filesystems |
| kill / signals | none: ltop is read-only |
| zombie / stopped processes | hosts `down` (no scrape) and `sleep` (switched off on purpose, e.g. servers on demand) |
| `btop.conf` | `ltop.toml` with PromQL expressions for every source |
| btop themes | loaded unchanged |

## What ltop adds

* **Backfill:** at start the graphs are filled from Prometheus history
  (`query_range`), so the screen is meaningful at once.
* **Sources by PromQL:** every value comes from a configurable expression, so
  ltop adapts to existing exporters and recording rules.
* **Snapshot mode:** `--snapshot WxH` draws one frame to stdout (used in tests
  and for screenshots), `--check` lists what was found.
