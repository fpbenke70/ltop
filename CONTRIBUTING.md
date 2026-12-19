# Contributing

Contributions are welcome under the project's license, GPL-3.0-or-later.

* Every source file starts with `SPDX-License-Identifier: GPL-3.0-or-later`.
  Code derived from btop keeps the attribution in the file header and in
  [NOTICE](NOTICE).
* Before a merge request: `cargo fmt --check`, `cargo clippy -- -D warnings`
  and `cargo test`.
* ltop stays read-only. Changes that act on hosts are out of scope.
* No site-specific names, addresses or credentials in code, tests or examples.
  Tests use invented hosts.
* Drawing changes: compare with btop and check `ltop --snapshot 80x24`,
  `120x40` and `200x60`.
* Screenshots come from the demo landscape only, never from a real site:
  `ltop --demo --snapshot WxH [--keys …] > f.ansi`, then
  `python3 tools/ansi2svg.py f.ansi docs/screenshots/NAME.svg WxH "TITLE"`.
  The README uses `ltop.svg` (120x36), `ltop-tree-gpu.svg` (120x40, keys
  `5,e`) and `ltop-details.svg` (140x36, keys `down` ×5, `enter`).
