# TachoMac

English | [한국어](README.ko.md)

A lightweight CPU, GPU and memory monitor for Apple Silicon Macs, written in pure Rust. It draws a floating desktop widget and a compact menu bar readout with native AppKit, without a web view.

<p align="center">
  <img src="docs/images/cluster.png" width="360" alt="Car instrument cluster layout: a large memory gauge beside smaller CPU and GPU gauges">
</p>

## Features

- **Three widget layouts**, switchable from the menu
- **Menu bar readout** of CPU, GPU and memory
- **Memory shown as used / total**, such as `18.5 / 24GB`
- **Desktop or always-on-top** placement, visible on every Space
- **Launch at login**
- **English and Korean** interface
- **No admin rights** and no network access

| Triple gauges | Numbers with a 60-second graph |
|---|---|
| <img src="docs/images/triple.png" width="420" alt="Three equal gauges in a row"> | <img src="docs/images/history.png" width="330" alt="Current values with 60-second trend graphs"> |

## Requirements

- Apple Silicon Mac
- macOS 27 or later
- To build: a recent stable Rust toolchain (developed with 1.94) and the Xcode Command Line Tools

## Install

There is no prebuilt download yet, so build it from source:

```bash
git clone https://github.com/rocosrex/TachoMac.git
cd TachoMac
scripts/bundle.sh
cp -R dist/TachoMac.app /Applications/
open /Applications/TachoMac.app
```

The script signs the app with your Apple Development certificate if you have one, and falls back to ad-hoc signing otherwise.

## Usage

Drag the widget to move it. Its position is remembered. Everything else is in the menu bar item:

| Menu item | What it does |
|---|---|
| `Memory 18.5 / 24GB (77%)` | Shows memory in use |
| `Show Widget` | Shows or hides the widget |
| `Widget Layout` | Chooses `Instrument Cluster`, `Triple Gauges` or `Numbers and Graph` |
| `Always on Top` | Keeps the widget above other windows |
| `Launch at Login` | Launches TachoMac at login |
| `Language` | Chooses `English` (default), `한국어` or `Match System` |
| `Quit TachoMac` | Quits TachoMac |

A value that cannot be read is shown as `--`.

## How it measures

| Metric | Source | Meaning |
|---|---|---|
| CPU | Mach `host_statistics64` | Average across all cores |
| GPU | IOKit `IOAccelerator` | The driver's `Device Utilization %` |
| Memory | Mach `host_statistics64` | App, wired and compressed memory |

Apple does not document the GPU statistic, so a macOS update could remove it. The other two would keep working.

## Resource use

Measured over 10 minutes on an M4 Pro with two displays, using the instrument cluster layout:

| CPU (of one core) | Memory |
|---|---|
| 0.51% | 19 MB |

To stay light, TachoMac samples every 2 seconds, updates the menu bar every 6 seconds, does not animate, skips drawing while the widget is hidden or fully covered, and stops during sleep.

## Development

```bash
cargo run --release -p tacho-app
cargo test
cargo clippy --all-targets -- -D warnings
```

`cargo test` reads live system values, so run it on an Apple Silicon Mac. Launch at login only works from the bundled app.

| Path | Contents |
|---|---|
| `crates/tacho-metrics` | Measurement library with no UI dependency |
| `crates/tacho-app` | AppKit application |
| `docs/specs` | [Design document](docs/specs/2026-12-23-tachomac-design.md) and [original implementation plan](docs/specs/2026-12-23-tachomac-implementation-plan.md) |

## License

[MIT](LICENSE)
