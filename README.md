# gzip-rs

[![CI](https://img.shields.io/github/actions/workflow/status/bee-hive-oss/gzip-rs/.github/workflows/ci.yml?branch=main&label=CI)](https://github.com/bee-hive-oss/gzip-rs/blob/main/.github/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![2/34](https://img.shields.io/badge/official_suite-2%2F34-yellow)](SCOREBOARD.md)

Part of [Bee Hive OSS](https://beehive-oss.pages.dev).

A faithful Rust port of [GNU gzip](https://www.gnu.org/software/gzip/) 1.15.
The current official-suite score is 2/34. The full history is in [SCOREBOARD.md](SCOREBOARD.md).
The program is meant to match GNU gzip: the same messages, exit codes, and
files written. It does not add features beyond that port.

Build and run:

```sh
cargo build
./target/debug/gzip --help
```

## Starter tests

Starter smoke cases live in `tests/cases/` and are scored by
`tests/starter_harness.py`. They cover `--version`, `--help`, and core
behavior. Run them with:

```sh
cargo build
python3 tests/starter_harness.py --cand ./target/debug/gzip
```

The script prints `STARTER: passed / total passing`. A still-unfinished
binary is expected to fail core-behavior cases; `--version` and `--help`
should already pass.

## Official GNU test suite

The GNU gzip 1.15 test files live in `tests/gnu_gzip_testsuite/`
(see `ORIGIN.md`). Score this binary with:

```sh
cargo build
tests/run_gnu_testsuite.sh
```

The script prints `passed/total`. A test that fails to start counts as a
failure in that total.

The single entry point for every proof is `./check.sh`. It runs `cargo test`,
`cargo clippy --all-targets -- -D warnings`, the starter harness, and the
official GNU suite. If `cargo` is not on `PATH`, `./check.sh` runs the cargo
steps in a rootless `podman` container built from `Containerfile`.

```sh
./check.sh                 # build and prove the port
./check.sh --self-check    # prove the official harness against real GNU gzip 1.15
```

## License

GNU General Public License, version 3 or later. See `LICENSE`.

## Credits

Bee, Grok Bot, and Nori.
