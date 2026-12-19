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
