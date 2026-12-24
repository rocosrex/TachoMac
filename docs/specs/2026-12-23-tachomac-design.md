# TachoMac Design

English | [한국어](2026-12-23-tachomac-design.ko.md)

- Date: 2026-12-23
- Status: Approved

## 1. Purpose

Displays Mac CPU, GPU, and memory usage in real time through a floating widget styled as a car instrument cluster and a menu bar item. Because this is a resident app, minimizing system overhead is the primary requirement.

## 2. Scope

**Included**

- One floating instrument cluster widget
- Two-line menu bar display and menu
- Launch at login

**Excluded**

- App Store distribution, notarization, auto-update
- Intel Mac, macOS earlier than 27
- WidgetKit widgets
- Usage history beyond 60 seconds, notifications, temperature / fan / network / disk monitoring
- Widget resize, themes, update-interval settings UI

## 3. Technology Choice

Calls AppKit, Core Graphics, and IOKit directly using pure Rust with `objc2`-family bindings.

| Approach evaluated | Decision |
|---|---|
| Pure Rust + `objc2` | **Adopted.** Single process with no WebView or separate UI runtime |
| Rust metrics core + SwiftUI | Rejected — two languages, complex glue code, and a heavier build |
| Tauri | Rejected — resident WebView cost too high |

## 4. UI

### 4.1 Floating Widget

The user selects one of three shapes from the menu. The choice persists across restarts.

| Shape | Size | Layout |
|---|---|---|
| Car instrument cluster (default) | 360 × 236 pt | Large MEM gauge on the left; CPU top-right, GPU bottom-right. Transparent background |
| Triple gauges | 420 × 148 pt | Three equal-size gauges arranged horizontally on a rounded panel |
| Numbers with trend graph | 330 × 260 pt | Current value and 60-second graph per metric. 100% dashed line and 0% solid line shown |

- Changing shape anchors the window's top-left corner; if the window would go off-screen it is nudged back in.
- The graph line breaks where values are absent; history is cleared when waking from sleep.
- The dial face spans 0–100 with a 270° rotation range. The 85–100 band is red — decorative only, no alert.
- The large MEM gauge labels every 20 units; secondary gauges show numbers at 0 and 100 only.
- Each gauge displays its value and name. CPU and GPU show integer percentages.
- Memory shows used and total capacity, e.g. `17.2 / 24GB`. The needle and graph track the ratio against total capacity.
- Dark gauge face colors are fixed regardless of system Light/Dark mode.

### 4.2 Menu Bar

- `CPU`, `GPU`, and `MEM` are shown side by side, each with its name on the top line and value on the bottom line. MEM uses the format `17.2/24GB`.
- Fixed-width columns and monospaced digits prevent the bar from shifting when values change. The MEM column widens only when total capacity is 100 GB or more.
- Drawn as a template image so the color adapts to menu bar brightness.

### 4.3 Menu

Clicking opens the following menu:

1. `Memory 17.2 / 24GB (72%)` (information only, not selectable)
2. `Show Widget` (checkbox, default on)
3. `Widget Layout` (submenu, single selection)
4. `Always on Top` (checkbox, default off)
5. `Launch at Login` (checkbox, default off)
6. `Language` (submenu: `English`, `한국어`, `Match System`)
7. `Quit TachoMac`

The interface is in English by default, whatever the system language. `Match System` uses Korean on a Korean system and English otherwise. A change applies immediately and persists across restarts.

## 5. Architecture

A Cargo workspace containing two crates.

```
TachoMac/
├── Cargo.toml
├── crates/
│   ├── tacho-metrics/     # Metrics sampling. No UI dependency
│   └── tacho-app/         # AppKit app
├── packaging/Info.plist
├── scripts/bundle.sh      # .app creation and signing
└── docs/
```

### 5.1 `tacho-metrics`

Provides a `Sampler` that returns measurement snapshots.

```rust
pub struct MemoryUsage { pub used_bytes: u64, pub total_bytes: u64 }

pub struct Snapshot {
    pub cpu_percent: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub memory: Option<MemoryUsage>,
}

impl Sampler {
    pub fn new() -> Self;
    pub fn sample(&mut self) -> Snapshot;
    /// Discards the CPU baseline after waking from sleep.
    pub fn reset(&mut self);
}
```

System calls are read-only; calculations are factored out into pure functions for unit testing. `unsafe` is confined to the system-call module.

| Metric | Source | Calculation |
|---|---|---|
| CPU | `host_statistics` / `HOST_CPU_LOAD_INFO` | Tick delta from previous sample: `(user + system + nice) / total`. Average across all cores |
| GPU | IOKit `IOAccelerator` `PerformanceStatistics` | `Device Utilization %` used directly |
| Memory | `host_statistics64` / `HOST_VM_INFO64`, `hw.memsize` | `(internal - purgeable + wired + compressor) × page size / total capacity` |

- CPU ticks are 32-bit counters; deltas are computed with `wrapping_sub`.
- All percentages are clamped to 0–100.
- Memory capacity is calculated in units of 1024³ and displayed as `GB`, matching Activity Monitor.

### 5.2 `tacho-app`

| Module | Role |
|---|---|
| `app` | Calls `Sampler` on a timer and delivers values to the widget and menu bar. Handles power and display events |
| `readout` | Converts raw values to integer percentages and strings; determines whether a reading is failed |
| `geometry` | Needle angle calculation and off-screen window position correction |
| `cadence` | Menu bar update interval logic |
| `power` | Controls sampling based on sleep / display-off state |
| `language` | Interface text and language selection |
| `layout` | Widget shape sizes and stored identifiers |
| `history` | Most-recent 60-second history buffer |
| `draw` | Drawing utilities shared across views |
| `history_view` | Numbers with trend graph display |
| `gauge` | Renders a gauge using AppKit 2D drawing (`NSBezierPath`). Window-agnostic |
| `panel` | Floating window, drag, window-level switching |
| `status_item` | Menu bar image and menu |
| `settings` | Persists widget visibility, shape, position, language, and always-on-top flag in `NSUserDefaults`. AppKit's window frame autosave is not used because it cannot restore positions on secondary displays |
| `login_item` | Registers/unregisters auto-launch with `SMAppService` |

Data flows in one direction only: `Sampler → app → panel, status_item`. Both sampling and UI run on the main thread.

### 5.3 Window Behavior

- Uses a borderless `NSPanel` that does not steal focus. The Dock icon is hidden with `LSUIElement`.
- Default window level is just above desktop icons, below normal windows. Enabling `Always on Top` raises it to the floating level.
- Shown on all desktops (Spaces).
- The widget is moved by dragging any part of a gauge; its position persists across restarts.
- If the saved position is off any connected display, the widget is placed at the top-right of the primary display. The saved position is kept, so the widget returns there on a launch with that display reconnected.

## 6. Low-Overhead Principles

- Sampling and instrument cluster refresh interval: 2 seconds; timer tolerance: 0.5 seconds.
- Menu bar updates every 6 seconds, because macOS redraws per-display copies each time the image changes, making updates expensive. The menu bar refreshes immediately on the second sample after launch or wake, and whenever the menu is opened.
- No animation. The needle snaps directly to its new position.
- The dial face is rendered once per screen scale factor and reused.
- Only gauges whose displayed value has changed are redrawn. The trend graph moves every cycle, so it is redrawn every 2 seconds. The menu bar image is regenerated only when the value changes.
- When the widget is hidden or fully occluded, it is not drawn. When it becomes visible again, it is drawn immediately with the latest values. Menu bar updates continue regardless.
- The timer is paused on sleep or display-off; on wake, `reset()` is called and the timer resumes.
- No external processes are spawned.

**Target**: 10-minute average CPU ≤ 0.5% (single-core basis) and memory ≤ 50 MB (as reported by Activity Monitor) while the widget is visible.

**Measured results** (2026-12-23, M4 Pro, 2 displays, 10-minute average)

| Menu bar update interval | CPU | Memory |
|---|---|---|
| 2 s | 1.25% | 19 MB |
| 6 s (adopted) | 0.51% | 19 MB |

## 7. Error Handling

- An unreadable metric becomes `None` and is shown as `--` on screen; its needle is hidden. Other metrics continue to update.
- CPU requires two consecutive samples, so `--` is shown right after launch or wake until the second sample arrives.
- A read failure is retried on the next cycle. The same error is logged only once per state change.
- If registering auto-launch fails, the checkbox is reverted and an alert dialog is shown.
- `PerformanceStatistics` is not documented by Apple. If a macOS update removes it, only GPU shows `--`.

## 8. Build and Signing

- `scripts/bundle.sh` performs a release build, creates `TachoMac.app`, and signs it in sequence.
- Bundle ID: `com.rocos.tachomac`.
- Signed with the Apple Development certificate in the keychain; falls back to ad-hoc signing when no certificate is present.

## 9. Verification

**Automated (`cargo test`)**

- CPU calculation: normal case, fully idle, tick overflow, zero delta
- Memory calculation and GB formatting
- Percentage → needle angle conversion (0, 50, 100, out-of-range)
- Display strings (`42%`, `100%`, `--`) and changed-value detection
- Off-screen position correction
- Integration test verifying that `Sampler` returns values within 0–100 on a real system

**Manual**

- Apply load to CPU and GPU separately; compare value trends with Activity Monitor
- Compare memory against Activity Monitor's `사용된 메모리` (Used Memory); if the difference exceeds 5 pp, revisit the formula
- Drag, position restore, always-on-top toggle, multiple Spaces, external monitor disconnect
- Wake from sleep
- Run for 10 minutes and measure resource usage against the targets in Section 6
