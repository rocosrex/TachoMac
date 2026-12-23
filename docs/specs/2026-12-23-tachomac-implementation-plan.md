# TachoMac Implementation Plan

English | [한국어](2026-12-23-tachomac-implementation-plan.ko.md)

> **Historical document.** This is the plan for the first version. The code has changed since then (widget layouts, menu bar cadence, position saving), so refer to the source and the [design document](2026-12-23-tachomac-design.md) for current behavior.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a low-overhead resident app that displays CPU, GPU, and memory usage on a floating instrument-cluster widget and in the menu bar, updated every 2 seconds.

**Architecture:** Split into a UI-independent metrics crate `tacho-metrics` and an AppKit app crate `tacho-app`. The app delegate's timer converts sampled values into integer percentages (`Readout`) and delivers them to the widget and the menu bar; each view redraws only when its value changes.

**Tech Stack:** Rust 1.94 (edition 2024), `objc2` 0.6 / `objc2-*` 0.3 framework bindings, `libc`, macOS 27 SDK

**Spec:** `docs/specs/2026-12-23-tachomac-design.md`

---

## Before You Start

- Run all commands from the repository root (`~/Rocos/internal/TachoMac`).
- Do not work directly on `main`. Run `git switch -c feat/tachomac-app` first.
- All code in this document has been compiled and tested on macOS 27.3, M4 Pro. Copy it verbatim, then verify the result of each step.
- Tasks 3–6 produce `dead_code` warnings for code not yet wired up. All warnings must be gone by Task 7.

## File Structure

| File | Role |
|---|---|
| `Cargo.toml` | Workspace and release profile |
| `crates/tacho-metrics/src/calc.rs` | Usage calculations (pure functions) |
| `crates/tacho-metrics/src/sys.rs` | Mach, sysctl, IOKit calls. `unsafe` isolated here |
| `crates/tacho-metrics/src/lib.rs` | Public API: `Sampler`, `Snapshot`, `MemoryUsage` |
| `crates/tacho-metrics/tests/live.rs` | Live system integration tests |
| `crates/tacho-app/src/readout.rs` | Display values, strings, and failure-record judgment |
| `crates/tacho-app/src/geometry.rs` | Needle angle, window position clamping |
| `crates/tacho-app/src/power.rs` | Sleep and display-off state |
| `crates/tacho-app/src/gauge.rs` | Gauge view |
| `crates/tacho-app/src/panel.rs` | Floating window |
| `crates/tacho-app/src/status_item.rs` | Menu bar image and menu |
| `crates/tacho-app/src/settings.rs` | Settings persistence |
| `crates/tacho-app/src/login_item.rs` | Launch at login |
| `crates/tacho-app/src/app.rs` | Timer, events, module wiring |
| `crates/tacho-app/src/main.rs` | Entry point |
| `packaging/Info.plist`, `scripts/bundle.sh` | `.app` bundle creation and signing |

---

### Task 1: Workspace and Usage Calculations

**Files:**
- Create: `Cargo.toml`, `crates/tacho-metrics/Cargo.toml`, `crates/tacho-metrics/src/lib.rs`
- Create + Test: `crates/tacho-metrics/src/calc.rs`

- [ ] **Step 1: Create the workspace**

The app crate is added in Task 3.

`Cargo.toml`:

````toml
[workspace]
resolver = "3"
members = ["crates/tacho-metrics"]

[workspace.package]
version = "0.1.0"
edition = "2024"
publish = false

[profile.release]
lto = true
codegen-units = 1
strip = true
````

`crates/tacho-metrics/Cargo.toml`:

````toml
[package]
name = "tacho-metrics"
version.workspace = true
edition.workspace = true
publish.workspace = true

[dependencies]
libc = "0.2"
objc2-core-foundation = "0.3.2"
objc2-io-kit = "0.3.2"
````

`crates/tacho-metrics/src/lib.rs`:

````rust
mod calc;
````

- [ ] **Step 2: Write failing tests**

Put only the test module in the file first.

`crates/tacho-metrics/src/calc.rs`:

````rust
#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(user: u32, system: u32, idle: u32, nice: u32) -> CpuTicks {
        CpuTicks {
            user,
            system,
            idle,
            nice,
        }
    }

    #[test]
    fn cpu_counts_user_system_and_nice_as_busy() {
        let result = cpu_percent(ticks(100, 100, 100, 100), ticks(120, 110, 160, 110));
        assert_eq!(result, Some(40.0));
    }

    #[test]
    fn cpu_is_zero_when_only_idle_advances() {
        assert_eq!(
            cpu_percent(ticks(5, 5, 5, 5), ticks(5, 5, 105, 5)),
            Some(0.0)
        );
    }

    #[test]
    fn cpu_survives_counter_overflow() {
        let result = cpu_percent(ticks(u32::MAX - 9, 0, 0, 0), ticks(40, 0, 50, 0));
        assert_eq!(result, Some(50.0));
    }

    #[test]
    fn cpu_is_unknown_without_elapsed_ticks() {
        assert_eq!(cpu_percent(ticks(1, 2, 3, 4), ticks(1, 2, 3, 4)), None);
    }

    #[test]
    fn memory_excludes_purgeable_pages() {
        let pages = VmPages {
            internal: 100,
            purgeable: 10,
            wired: 20,
            compressor: 30,
        };
        assert_eq!(used_bytes(pages, 16384), 140 * 16384);
    }

    #[test]
    fn memory_does_not_underflow() {
        let pages = VmPages {
            internal: 1,
            purgeable: 5,
            wired: 2,
            compressor: 0,
        };
        assert_eq!(used_bytes(pages, 1), 2);
    }

    #[test]
    fn percent_is_clamped() {
        assert_eq!(clamp_percent(-1.0), 0.0);
        assert_eq!(clamp_percent(101.0), 100.0);
    }
}
````

- [ ] **Step 3: Confirm failure**

Run: `cargo test -p tacho-metrics`
Expected: Compile failure due to undefined functions/types (`error[E0425]`, `error[E0433]`, etc.)

- [ ] **Step 4: Implement**

Add this **above** the test module in the same file.

`crates/tacho-metrics/src/calc.rs`:

````rust
//! 시스템 호출과 분리된 순수 계산.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTicks {
    pub user: u32,
    pub system: u32,
    pub idle: u32,
    pub nice: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VmPages {
    pub internal: u64,
    pub purgeable: u64,
    pub wired: u64,
    pub compressor: u64,
}

/// 두 측정 사이의 CPU 사용률. 틱이 전혀 늘지 않았으면 `None`.
pub fn cpu_percent(prev: CpuTicks, now: CpuTicks) -> Option<f32> {
    // 커널 카운터는 32비트라 한 바퀴 돌 수 있다.
    let diff = |a: u32, b: u32| u64::from(b.wrapping_sub(a));
    let busy =
        diff(prev.user, now.user) + diff(prev.system, now.system) + diff(prev.nice, now.nice);
    let total = busy + diff(prev.idle, now.idle);
    (total > 0).then(|| clamp_percent(busy as f64 / total as f64 * 100.0))
}

pub fn used_bytes(pages: VmPages, page_size: u64) -> u64 {
    let app = pages.internal.saturating_sub(pages.purgeable);
    (app + pages.wired + pages.compressor) * page_size
}

pub fn clamp_percent(value: f64) -> f32 {
    value.clamp(0.0, 100.0) as f32
}
````

- [ ] **Step 5: Confirm passing**

Run: `cargo test -p tacho-metrics`
Expected: `7 passed; 0 failed`

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates
git commit -m "feat: add usage calculations" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 2: System Sampling

**Files:**
- Create: `crates/tacho-metrics/src/sys.rs`
- Modify: `crates/tacho-metrics/src/lib.rs` (replace entirely)
- Test: `crates/tacho-metrics/tests/live.rs`

- [ ] **Step 1: Write failing integration tests**

`crates/tacho-metrics/tests/live.rs`:

````rust
//! 실제 시스템 값을 읽는다. Apple Silicon Mac에서 실행해야 한다.

use std::{thread::sleep, time::Duration};

use tacho_metrics::Sampler;

#[test]
fn reads_live_values_in_range() {
    let mut sampler = Sampler::new();
    assert_eq!(
        sampler.sample().cpu_percent,
        None,
        "첫 측정에는 비교 기준이 없다"
    );

    sleep(Duration::from_millis(500));
    let snapshot = sampler.sample();
    println!("{snapshot:?}");

    let cpu = snapshot.cpu_percent.expect("CPU");
    let gpu = snapshot.gpu_percent.expect("GPU");
    let memory = snapshot.memory.expect("메모리");
    assert!((0.0..=100.0).contains(&cpu));
    assert!((0.0..=100.0).contains(&gpu));
    assert!(memory.used_bytes > 0 && memory.used_bytes <= memory.total_bytes);
}

#[test]
fn reset_discards_cpu_baseline() {
    let mut sampler = Sampler::new();
    sampler.sample();
    sampler.reset();
    assert_eq!(sampler.sample().cpu_percent, None);
}
````

- [ ] **Step 2: Confirm failure**

Run: `cargo test -p tacho-metrics --test live`
Expected: Compile failure — `unresolved import tacho_metrics::Sampler`

- [ ] **Step 3: Implement system calls**

`crates/tacho-metrics/src/sys.rs`:

````rust
//! macOS에서 원시 값을 읽는 곳. 이 크레이트의 `unsafe`는 모두 여기에 있다.

use std::mem::{MaybeUninit, size_of};

use libc::{integer_t, mach_msg_type_number_t, mach_port_t};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_io_kit::{
    IOObjectRelease, IORegistryEntryCreateCFProperty, IOServiceGetMatchingService,
    IOServiceMatching, io_service_t,
};

use crate::calc::{CpuTicks, VmPages};

unsafe extern "C" {
    fn mach_host_self() -> mach_port_t;
}

/// `mach_host_self`는 호출마다 포트 참조를 늘리므로 한 번만 얻어 재사용한다.
pub struct Host(mach_port_t);

impl Host {
    pub fn new() -> Self {
        Self(unsafe { mach_host_self() })
    }

    pub fn cpu_ticks(&self) -> Option<CpuTicks> {
        let info: libc::host_cpu_load_info = self.statistics(libc::HOST_CPU_LOAD_INFO)?;
        let t = info.cpu_ticks;
        Some(CpuTicks {
            user: t[libc::CPU_STATE_USER as usize],
            system: t[libc::CPU_STATE_SYSTEM as usize],
            idle: t[libc::CPU_STATE_IDLE as usize],
            nice: t[libc::CPU_STATE_NICE as usize],
        })
    }

    pub fn vm_pages(&self) -> Option<VmPages> {
        let info: libc::vm_statistics64 = self.statistics(libc::HOST_VM_INFO64)?;
        Some(VmPages {
            internal: u64::from(info.internal_page_count),
            purgeable: u64::from(info.purgeable_count),
            wired: u64::from(info.wire_count),
            compressor: u64::from(info.compressor_page_count),
        })
    }

    /// `T`는 `flavor`에 대응하는 정수 필드만으로 된 C 구조체여야 한다.
    fn statistics<T>(&self, flavor: libc::c_int) -> Option<T> {
        let mut info = MaybeUninit::<T>::zeroed();
        let mut count = (size_of::<T>() / size_of::<integer_t>()) as mach_msg_type_number_t;
        let result = unsafe {
            libc::host_statistics64(self.0, flavor, info.as_mut_ptr().cast(), &mut count)
        };
        (result == libc::KERN_SUCCESS).then(|| unsafe { info.assume_init() })
    }
}

pub fn page_size() -> Option<u64> {
    u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()
}

pub fn total_memory() -> Option<u64> {
    let mut value = 0u64;
    let mut len = size_of::<u64>();
    let result = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut value).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (result == 0 && value > 0).then_some(value)
}

/// GPU 드라이버의 IORegistry 항목.
pub struct Gpu(io_service_t);

impl Gpu {
    pub fn find() -> Option<Self> {
        let service = unsafe {
            let matching = IOServiceMatching(c"IOAccelerator".as_ptr())?;
            // CFMutableDictionary는 CFDictionary의 하위 타입이다.
            let matching: CFRetained<CFDictionary> = CFRetained::cast_unchecked(matching);
            IOServiceGetMatchingService(0, Some(matching))
        };
        (service != 0).then_some(Self(service))
    }

    pub fn utilization(&self) -> Option<f64> {
        let key = CFString::from_static_str("PerformanceStatistics");
        let property = unsafe { IORegistryEntryCreateCFProperty(self.0, Some(&key), None, 0) }?;
        let stats = property.downcast::<CFDictionary>().ok()?;
        // IORegistry 속성 사전의 키는 항상 CFString이다.
        let stats: CFRetained<CFDictionary<CFString, CFType>> =
            unsafe { CFRetained::cast_unchecked(stats) };
        let value = stats.get(&CFString::from_static_str("Device Utilization %"))?;
        value.downcast_ref::<CFNumber>()?.as_f64()
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        IOObjectRelease(self.0);
    }
}
````

- [ ] **Step 4: Implement the public API**

`crates/tacho-metrics/src/lib.rs`:

````rust
//! Mac의 CPU, GPU, 메모리 사용량 측정.

mod calc;
mod sys;

use calc::CpuTicks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryUsage {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

impl MemoryUsage {
    pub fn percent(self) -> f32 {
        calc::clamp_percent(self.used_bytes as f64 / self.total_bytes as f64 * 100.0)
    }
}

/// 읽지 못한 항목은 `None`이다.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub cpu_percent: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub memory: Option<MemoryUsage>,
}

pub struct Sampler {
    host: sys::Host,
    gpu: Option<sys::Gpu>,
    last_ticks: Option<CpuTicks>,
}

impl Sampler {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            host: sys::Host::new(),
            gpu: sys::Gpu::find(),
            last_ticks: None,
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        Snapshot {
            cpu_percent: self.sample_cpu(),
            gpu_percent: self.sample_gpu(),
            memory: self.sample_memory(),
        }
    }

    /// 잠자기에서 깨어난 뒤 CPU 비교 기준을 버린다.
    pub fn reset(&mut self) {
        self.last_ticks = None;
    }

    fn sample_cpu(&mut self) -> Option<f32> {
        let now = self.host.cpu_ticks()?;
        let prev = self.last_ticks.replace(now)?;
        calc::cpu_percent(prev, now)
    }

    fn sample_gpu(&mut self) -> Option<f32> {
        if self.gpu.is_none() {
            self.gpu = sys::Gpu::find();
        }
        let value = self.gpu.as_ref()?.utilization();
        if value.is_none() {
            // 다음 주기에 서비스를 다시 찾는다.
            self.gpu = None;
        }
        value.map(calc::clamp_percent)
    }

    fn sample_memory(&self) -> Option<MemoryUsage> {
        Some(MemoryUsage {
            used_bytes: calc::used_bytes(self.host.vm_pages()?, sys::page_size()?),
            total_bytes: sys::total_memory()?,
        })
    }
}
````

- [ ] **Step 5: Confirm passing**

Run: `cargo test -p tacho-metrics -- --nocapture`
Expected: 7 unit tests and 2 integration tests pass. All three values in the printed `Snapshot` are `Some`.

- [ ] **Step 6: Commit**

```bash
git add Cargo.lock crates
git commit -m "feat: sample CPU, GPU and memory usage" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 3: App Crate and Display Values

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/tacho-app/Cargo.toml`, `crates/tacho-app/src/main.rs`
- Create + Test: `crates/tacho-app/src/readout.rs`

- [ ] **Step 1: Add the app crate**

Replace the `members` list in `Cargo.toml` with the following.

```toml
members = ["crates/tacho-metrics", "crates/tacho-app"]
```

`crates/tacho-app/Cargo.toml`:

````toml
[package]
name = "tacho-app"
version.workspace = true
edition.workspace = true
publish.workspace = true

[[bin]]
name = "TachoMac"
path = "src/main.rs"

[dependencies]
block2 = "0.6.2"
objc2 = "0.6.5"
objc2-app-kit = "0.3.2"
objc2-core-graphics = "0.3.2"
objc2-foundation = "0.3.2"
objc2-service-management = "0.3.2"
tacho-metrics = { path = "../tacho-metrics" }
````

`crates/tacho-app/src/main.rs`:

````rust
mod readout;

fn main() {}
````

- [ ] **Step 2: Write failing tests**

Put only the test module in the file first.

`crates/tacho-app/src/readout.rs`:

````rust
#[cfg(test)]
mod tests {
    use super::*;

    const OK: Readout = Readout {
        cpu: Some(1),
        gpu: Some(2),
        mem: Some(3),
    };

    #[test]
    fn snapshot_is_rounded_to_whole_percent() {
        let snapshot = Snapshot {
            cpu_percent: Some(41.6),
            gpu_percent: None,
            memory: Some(MemoryUsage {
                used_bytes: 3,
                total_bytes: 4,
            }),
        };
        assert_eq!(
            Readout::from_snapshot(&snapshot),
            Readout {
                cpu: Some(42),
                gpu: None,
                mem: Some(75)
            }
        );
    }

    #[test]
    fn percent_text_shows_dashes_when_unknown() {
        assert_eq!(percent_text(Some(42)), "42%");
        assert_eq!(percent_text(Some(100)), "100%");
        assert_eq!(percent_text(None), "--");
    }

    #[test]
    fn memory_text_uses_binary_gigabytes() {
        let memory = MemoryUsage {
            used_bytes: (17.2 * GIB) as u64,
            total_bytes: 24 << 30,
        };
        assert_eq!(memory_text(Some(memory)), "메모리 17.2 / 24GB");
        assert_eq!(memory_text(None), "메모리 --");
    }

    #[test]
    fn failure_is_reported_once_until_recovery() {
        let mut log = FailureLog::default();
        let broken = Readout { gpu: None, ..OK };
        assert_eq!(log.update(broken, false), ["GPU"]);
        assert!(log.update(broken, false).is_empty());
        assert!(log.update(OK, false).is_empty());
        assert_eq!(log.update(broken, false), ["GPU"]);
    }

    #[test]
    fn warming_cpu_is_not_a_failure() {
        let mut log = FailureLog::default();
        let warming = Readout { cpu: None, ..OK };
        assert!(log.update(warming, true).is_empty());
        assert_eq!(log.update(warming, false), ["CPU"]);
    }
}
````

- [ ] **Step 3: Confirm failure**

Run: `cargo test -p tacho-app readout`
Expected: Compile failure due to undefined functions/types (`error[E0425]`, `error[E0433]`, etc.)

- [ ] **Step 4: Implement**

Add this **above** the test module in the same file.

`crates/tacho-app/src/readout.rs`:

````rust
//! 측정값을 화면에 표시할 값으로 바꾼다.

use tacho_metrics::{MemoryUsage, Snapshot};

const GIB: f64 = (1u64 << 30) as f64;

/// 화면에 보이는 정수 퍼센트. 읽지 못한 항목은 `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Readout {
    pub cpu: Option<u8>,
    pub gpu: Option<u8>,
    pub mem: Option<u8>,
}

impl Readout {
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        let round = |value: f32| value.round().clamp(0.0, 100.0) as u8;
        Self {
            cpu: snapshot.cpu_percent.map(round),
            gpu: snapshot.gpu_percent.map(round),
            mem: snapshot.memory.map(|m| round(m.percent())),
        }
    }
}

pub fn percent_text(value: Option<u8>) -> String {
    value.map_or_else(|| "--".to_owned(), |v| format!("{v}%"))
}

pub fn memory_text(memory: Option<MemoryUsage>) -> String {
    match memory {
        Some(m) => format!(
            "메모리 {:.1} / {:.0}GB",
            m.used_bytes as f64 / GIB,
            m.total_bytes as f64 / GIB
        ),
        None => "메모리 --".to_owned(),
    }
}

/// 읽기 실패를 상태가 바뀔 때만 한 번 알린다.
#[derive(Default)]
pub struct FailureLog {
    failed: [bool; 3],
}

impl FailureLog {
    /// 새로 실패한 항목 이름을 돌려준다. `cpu_warming`이면 비교 기준을 만드는
    /// 중이므로 CPU 값이 없어도 실패가 아니다.
    pub fn update(&mut self, readout: Readout, cpu_warming: bool) -> Vec<&'static str> {
        let now = [
            ("CPU", readout.cpu.is_none() && !cpu_warming),
            ("GPU", readout.gpu.is_none()),
            ("MEM", readout.mem.is_none()),
        ];
        let mut newly_failed = Vec::new();
        for (was, (name, is)) in self.failed.iter_mut().zip(now) {
            if is && !*was {
                newly_failed.push(name);
            }
            *was = is;
        }
        newly_failed
    }
}
````

- [ ] **Step 5: Confirm passing**

Run: `cargo test -p tacho-app readout`
Expected: `5 passed; 0 failed`

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock crates
git commit -m "feat: add display readout" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 4: Angles, Window Position, and Power State

**Files:**
- Modify: `crates/tacho-app/src/main.rs`
- Create + Test: `crates/tacho-app/src/geometry.rs`, `crates/tacho-app/src/power.rs`

- [ ] **Step 1: Register the geometry module**

`crates/tacho-app/src/main.rs`:

````rust
mod geometry;
mod readout;

fn main() {}
````

- [ ] **Step 2: Write failing tests**

Put only the test module in the file first.

`crates/tacho-app/src/geometry.rs`:

````rust
#[cfg(test)]
mod tests {
    use objc2_foundation::NSSize;

    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    #[test]
    fn needle_covers_270_degrees() {
        assert_eq!(needle_degrees(0.0), 135.0);
        assert_eq!(needle_degrees(50.0), 270.0);
        assert_eq!(needle_degrees(100.0), 405.0);
    }

    #[test]
    fn needle_stays_on_scale() {
        assert_eq!(needle_degrees(-5.0), 135.0);
        assert_eq!(needle_degrees(140.0), 405.0);
    }

    #[test]
    fn fifty_percent_points_up() {
        let p = point_on_dial(NSPoint::new(100.0, 100.0), 50.0, 50.0);
        assert!((p.x - 100.0).abs() < 1e-9);
        assert!((p.y - 50.0).abs() < 1e-9);
    }

    #[test]
    fn window_on_any_screen_is_kept() {
        let screens = [
            rect(0.0, 0.0, 1920.0, 1080.0),
            rect(1920.0, 0.0, 1920.0, 1080.0),
        ];
        assert_eq!(
            corrected_origin(rect(2000.0, 100.0, 360.0, 236.0), &screens),
            None
        );
    }

    #[test]
    fn lost_window_returns_to_main_screen() {
        let screens = [rect(0.0, 0.0, 1920.0, 1080.0)];
        let origin = corrected_origin(rect(2000.0, 100.0, 360.0, 236.0), &screens);
        assert_eq!(origin, Some(NSPoint::new(1536.0, 820.0)));
    }

    #[test]
    fn nothing_to_correct_without_screens() {
        assert_eq!(corrected_origin(rect(0.0, 0.0, 360.0, 236.0), &[]), None);
    }
}
````

- [ ] **Step 3: Confirm failure**

Run: `cargo test -p tacho-app geometry`
Expected: Compile failure due to undefined functions/types (`error[E0425]`, `error[E0433]`, etc.)

- [ ] **Step 4: Implement**

Add this **above** the test module in the same file.

`crates/tacho-app/src/geometry.rs`:

````rust
//! 계기 각도와 창 위치 계산.

use objc2_foundation::{NSPoint, NSRect};

const START_DEGREES: f64 = 135.0;
const SWEEP_DEGREES: f64 = 270.0;
const SCREEN_MARGIN: f64 = 24.0;

/// y축이 아래로 향하는 좌표계에서 퍼센트에 해당하는 각도.
pub fn needle_degrees(percent: f64) -> f64 {
    START_DEGREES + SWEEP_DEGREES * percent.clamp(0.0, 100.0) / 100.0
}

pub fn point_on_dial(center: NSPoint, radius: f64, percent: f64) -> NSPoint {
    let angle = needle_degrees(percent).to_radians();
    NSPoint::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

/// 창 중심이 어느 화면에도 없으면 주 화면 오른쪽 위 좌표를 돌려준다.
/// `screens`의 첫 항목이 주 화면이다. 좌표계는 AppKit 기준(y축 위쪽)이다.
pub fn corrected_origin(window: NSRect, screens: &[NSRect]) -> Option<NSPoint> {
    let x = window.origin.x + window.size.width / 2.0;
    let y = window.origin.y + window.size.height / 2.0;
    let visible = screens.iter().any(|s| {
        (s.origin.x..s.origin.x + s.size.width).contains(&x)
            && (s.origin.y..s.origin.y + s.size.height).contains(&y)
    });
    if visible {
        return None;
    }
    screens.first().map(|main| top_right_origin(window, *main))
}

pub fn top_right_origin(window: NSRect, screen: NSRect) -> NSPoint {
    NSPoint::new(
        screen.origin.x + screen.size.width - window.size.width - SCREEN_MARGIN,
        screen.origin.y + screen.size.height - window.size.height - SCREEN_MARGIN,
    )
}
````

- [ ] **Step 5: Confirm passing**

Run: `cargo test -p tacho-app geometry`
Expected: `6 passed; 0 failed`

- [ ] **Step 6: Register the power module**

`crates/tacho-app/src/main.rs`:

````rust
mod geometry;
mod power;
mod readout;

fn main() {}
````

- [ ] **Step 7: Write failing tests**

Put only the test module in the file first.

`crates/tacho-app/src/power.rs`:

````rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_only_when_awake_with_screens_on() {
        let mut power = PowerState::default();
        assert!(!power.apply(PowerEvent::ScreensDidSleep));
        assert!(!power.apply(PowerEvent::WillSleep));
        assert!(!power.apply(PowerEvent::DidWake));
        assert!(power.apply(PowerEvent::ScreensDidWake));
    }
}
````

- [ ] **Step 8: Confirm failure**

Run: `cargo test -p tacho-app power`
Expected: Compile failure due to undefined functions/types (`error[E0425]`, `error[E0433]`, etc.)

- [ ] **Step 9: Implement**

Add this **above** the test module in the same file.

`crates/tacho-app/src/power.rs`:

````rust
//! 잠자기와 화면 꺼짐 상태에 따라 측정을 멈출지 정한다.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerEvent {
    WillSleep,
    DidWake,
    ScreensDidSleep,
    ScreensDidWake,
}

#[derive(Default)]
pub struct PowerState {
    asleep: bool,
    screens_off: bool,
}

impl PowerState {
    /// 이벤트를 반영하고, 이후 측정이 돌아야 하면 `true`를 돌려준다.
    pub fn apply(&mut self, event: PowerEvent) -> bool {
        match event {
            PowerEvent::WillSleep => self.asleep = true,
            PowerEvent::DidWake => self.asleep = false,
            PowerEvent::ScreensDidSleep => self.screens_off = true,
            PowerEvent::ScreensDidWake => self.screens_off = false,
        }
        !self.asleep && !self.screens_off
    }
}
````

- [ ] **Step 10: Confirm passing**

Run: `cargo test -p tacho-app power`
Expected: `1 passed; 0 failed`

- [ ] **Step 11: Commit**

```bash
git add crates
git commit -m "feat: add gauge geometry and power state" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 5: Gauge View and Floating Window

UI code is verified by compilation rather than unit tests, and visually confirmed by running the app in Task 7.

**Files:**
- Create: `crates/tacho-app/src/gauge.rs`, `crates/tacho-app/src/panel.rs`
- Modify: `crates/tacho-app/src/main.rs`

- [ ] **Step 1: Implement the gauge view**

The dial face is built with an `NSImage` drawing block; AppKit caches the result per display scale factor.

`crates/tacho-app/src/gauge.rs`:

````rust
//! 원형 계기 하나를 그리는 뷰.

use std::cell::Cell;

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSCompositingOperation, NSFont, NSFontAttributeName, NSFontWeight,
    NSFontWeightMedium, NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage,
    NSLineCapStyle, NSStringDrawing, NSView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

use crate::{geometry::point_on_dial, readout::percent_text};

const RED_FROM: u32 = 85;

/// 큰 계기와 보조 계기의 치수 차이. 비율은 반지름 기준이다.
#[derive(Clone, Copy)]
pub struct Style {
    radius: f64,
    minor_step: usize,
    major_every: u32,
    label_every: u32,
    major_length: f64,
    red_width: f64,
    scale_inset: f64,
    scale_font: f64,
    needle_inset: f64,
    needle_width: f64,
    hub_radius: f64,
    value_font: f64,
    value_y: f64,
    name_font: f64,
    name_y: f64,
}

pub const LARGE: Style = Style {
    radius: 108.0,
    minor_step: 5,
    major_every: 10,
    label_every: 20,
    major_length: 11.0,
    red_width: 5.0,
    scale_inset: 29.0,
    scale_font: 12.0,
    needle_inset: 22.0,
    needle_width: 3.0,
    hub_radius: 7.0,
    value_font: 25.0,
    value_y: 0.44,
    name_font: 12.0,
    name_y: 0.68,
};

pub const SMALL: Style = Style {
    radius: 54.0,
    minor_step: 10,
    major_every: 50,
    label_every: 100,
    major_length: 6.0,
    red_width: 3.0,
    scale_inset: 18.0,
    scale_font: 8.0,
    needle_inset: 16.0,
    needle_width: 2.2,
    hub_radius: 4.5,
    value_font: 13.0,
    value_y: 0.32,
    name_font: 10.0,
    name_y: 0.77,
};

impl Style {
    /// 테두리 선이 잘리지 않도록 1pt 여유를 둔 정사각형 한 변.
    pub fn side(&self) -> f64 {
        self.radius * 2.0 + 2.0
    }

    fn center(&self) -> NSPoint {
        NSPoint::new(self.side() / 2.0, self.side() / 2.0)
    }
}

pub struct Ivars {
    style: Style,
    face: Retained<NSImage>,
    value: Cell<Option<u8>>,
}

define_class!(
    // SAFETY: NSView는 하위 클래스에 추가 요구사항이 없고, Drop을 구현하지 않는다.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct GaugeView;

    impl GaugeView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let ivars = self.ivars();
            unsafe {
                ivars.face.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    self.bounds(),
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    1.0,
                    true,
                    None,
                );
            }
            draw_reading(&ivars.style, ivars.value.get());
        }
    }
);

impl GaugeView {
    pub fn new(
        mtm: MainThreadMarker,
        origin: NSPoint,
        name: &'static str,
        style: Style,
    ) -> Retained<Self> {
        let size = NSSize::new(style.side(), style.side());
        let this = Self::alloc(mtm).set_ivars(Ivars {
            style,
            face: face_image(name, style, size),
            value: Cell::new(None),
        });
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(origin, size)] }
    }

    /// 표시 값이 바뀐 경우에만 다시 그린다.
    pub fn set_value(&self, value: Option<u8>) {
        if self.ivars().value.replace(value) != value {
            self.setNeedsDisplay(true);
        }
    }
}

/// 눈금판 이미지. AppKit이 화면 배율별 결과를 캐시하므로 블록은 배율마다 한 번만 실행된다.
fn face_image(name: &'static str, style: Style, size: NSSize) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_rect: NSRect| {
        draw_face(name, &style);
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, true, &draw)
}

fn draw_face(name: &str, style: &Style) {
    let center = style.center();
    let ink = rgb(0xF2EFE6);
    let dim = rgb(0x929B9F);
    let red = rgb(0xE5382E);

    let plate = circle(center, style.radius);
    rgb(0x14181B).setFill();
    plate.fill();
    rgb(0x48535A).setStroke();
    plate.setLineWidth(1.5);
    plate.stroke();

    let edge = style.radius - 6.0;
    let zone = NSBezierPath::bezierPath();
    zone.moveToPoint(point_on_dial(center, edge, f64::from(RED_FROM)));
    for percent in RED_FROM + 1..=100 {
        zone.lineToPoint(point_on_dial(center, edge, f64::from(percent)));
    }
    zone.setLineWidth(style.red_width);
    red.setStroke();
    zone.stroke();

    for percent in (0..=100u32).step_by(style.minor_step) {
        let at = f64::from(percent);
        let major = percent % style.major_every == 0;
        let (length, width) = if major {
            (style.major_length, 2.0)
        } else {
            (4.0, 1.0)
        };
        let color = if percent >= RED_FROM { &red } else { &ink };
        line(
            point_on_dial(center, edge, at),
            point_on_dial(center, edge - length, at),
            width,
            color,
        );
        if percent % style.label_every == 0 {
            let position = point_on_dial(center, style.radius - style.scale_inset, at);
            draw_text(
                &percent.to_string(),
                position,
                style.scale_font,
                medium(),
                &dim,
            );
        }
    }

    let name_at = NSPoint::new(center.x, center.y + style.radius * style.name_y);
    draw_text(name, name_at, style.name_font, semibold(), &dim);
}

fn draw_reading(style: &Style, value: Option<u8>) {
    let center = style.center();
    let orange = rgb(0xFF6A2B);

    if let Some(percent) = value.map(f64::from) {
        line(
            point_on_dial(center, -style.radius * 0.13, percent),
            point_on_dial(center, style.radius - style.needle_inset, percent),
            style.needle_width,
            &orange,
        );
    }
    let hub = circle(center, style.hub_radius);
    rgb(0x39434A).setFill();
    hub.fill();
    orange.setStroke();
    hub.setLineWidth(1.5);
    hub.stroke();

    let value_at = NSPoint::new(center.x, center.y + style.radius * style.value_y);
    draw_text(
        &percent_text(value),
        value_at,
        style.value_font,
        semibold(),
        &rgb(0xF2EFE6),
    );
}

fn circle(center: NSPoint, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
        NSPoint::new(center.x - radius, center.y - radius),
        NSSize::new(radius * 2.0, radius * 2.0),
    ))
}

fn line(from: NSPoint, to: NSPoint, width: f64, color: &NSColor) {
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(from);
    path.lineToPoint(to);
    path.setLineWidth(width);
    path.setLineCapStyle(NSLineCapStyle::Round);
    color.setStroke();
    path.stroke();
}

/// `center`를 중심으로 한 줄을 그린다.
pub fn draw_text(text: &str, center: NSPoint, size: f64, weight: NSFontWeight, color: &NSColor) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, weight);
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
    let attributes = NSDictionary::from_slices(&keys, &values);
    let text = NSString::from_str(text);
    unsafe {
        let bounds = text.sizeWithAttributes(Some(&attributes));
        let origin = NSPoint::new(
            center.x - bounds.width / 2.0,
            center.y - bounds.height / 2.0,
        );
        text.drawAtPoint_withAttributes(origin, Some(&attributes));
    }
}

pub fn semibold() -> NSFontWeight {
    unsafe { NSFontWeightSemibold }
}

fn medium() -> NSFontWeight {
    unsafe { NSFontWeightMedium }
}

fn rgb(hex: u32) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from(hex >> shift & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.0)
}
````

- [ ] **Step 2: Implement the floating window**

`crates/tacho-app/src/panel.rs`:

````rust
//! 계기 3개를 담은 플로팅 창.

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFloatingWindowLevel, NSPanel, NSScreen, NSView,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowLevel, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_core_graphics::{CGWindowLevelForKey, CGWindowLevelKey};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

use crate::{
    gauge::{GaugeView, LARGE, SMALL},
    geometry::{corrected_origin, top_right_origin},
    readout::Readout,
};

const SIZE: NSSize = NSSize::new(360.0, 236.0);

pub struct WidgetPanel {
    panel: Retained<NSPanel>,
    cpu: Retained<GaugeView>,
    gpu: Retained<GaugeView>,
    mem: Retained<GaugeView>,
}

impl WidgetPanel {
    pub fn new(mtm: MainThreadMarker, delegate: &ProtocolObject<dyn NSWindowDelegate>) -> Self {
        let frame = NSRect::new(NSPoint::ZERO, SIZE);
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        // NSPanel은 기본적으로 앱이 비활성일 때 숨는다. 이 앱은 활성화되지 않으므로 꺼야 한다.
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setMovableByWindowBackground(true);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setDelegate(Some(delegate));

        // AppKit 좌표계(y축 위쪽)이므로 GPU가 위, MEM이 아래다.
        let cpu = GaugeView::new(mtm, NSPoint::new(13.0, 9.0), "CPU", LARGE);
        let gpu = GaugeView::new(mtm, NSPoint::new(237.0, 120.0), "GPU", SMALL);
        let mem = GaugeView::new(mtm, NSPoint::new(237.0, 6.0), "MEM", SMALL);
        let content = NSView::initWithFrame(NSView::alloc(mtm), frame);
        for gauge in [&cpu, &gpu, &mem] {
            content.addSubview(gauge);
        }
        panel.setContentView(Some(&content));

        let this = Self {
            panel,
            cpu,
            gpu,
            mem,
        };
        this.restore_position(mtm);
        this
    }

    fn restore_position(&self, mtm: MainThreadMarker) {
        let name = ns_string!("widget");
        if !self.panel.setFrameUsingName(name)
            && let Some(screen) = screens(mtm).first()
        {
            self.panel
                .setFrameOrigin(top_right_origin(self.panel.frame(), *screen));
        }
        // 이후 이동은 AppKit이 자동으로 저장한다.
        self.panel.setFrameAutosaveName(name);
        self.keep_on_screen(mtm);
    }

    pub fn keep_on_screen(&self, mtm: MainThreadMarker) {
        if let Some(origin) = corrected_origin(self.panel.frame(), &screens(mtm)) {
            self.panel.setFrameOrigin(origin);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if visible {
            self.panel.orderFrontRegardless();
        } else {
            self.panel.orderOut(None);
        }
    }

    pub fn set_always_on_top(&self, on: bool) {
        self.panel.setLevel(if on {
            NSFloatingWindowLevel
        } else {
            desktop_level()
        });
    }

    /// 창의 일부라도 화면에 보이는지.
    pub fn is_exposed(&self) -> bool {
        self.panel
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
    }

    pub fn show(&self, readout: Readout) {
        self.cpu.set_value(readout.cpu);
        self.gpu.set_value(readout.gpu);
        self.mem.set_value(readout.mem);
    }
}

/// 바탕화면 아이콘 바로 위, 일반 창 아래.
fn desktop_level() -> NSWindowLevel {
    CGWindowLevelForKey(CGWindowLevelKey::DesktopIconWindowLevelKey) as NSWindowLevel + 1
}

/// 메뉴바와 Dock을 뺀 영역. 첫 항목이 주 화면이다.
fn screens(mtm: MainThreadMarker) -> Vec<NSRect> {
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| screen.visibleFrame())
        .collect()
}
````

- [ ] **Step 3: Register modules**

`crates/tacho-app/src/main.rs`:

````rust
mod gauge;
mod geometry;
mod panel;
mod power;
mod readout;

fn main() {}
````

- [ ] **Step 4: Confirm compilation**

Run: `cargo check -p tacho-app`
Expected: No errors (`dead_code` warnings are expected)

- [ ] **Step 5: Commit**

```bash
git add crates
git commit -m "feat: add gauge view and floating panel" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 6: Menu Bar, Settings, and Launch at Login

**Files:**
- Create: `crates/tacho-app/src/status_item.rs`, `crates/tacho-app/src/settings.rs`, `crates/tacho-app/src/login_item.rs`
- Modify: `crates/tacho-app/src/main.rs`

- [ ] **Step 1: Implement the menu bar item**

`crates/tacho-app/src/status_item.rs`:

````rust
//! 메뉴바의 두 줄 표시와 메뉴.

use std::cell::{Cell, RefCell};

use block2::RcBlock;
use objc2::{
    MainThreadMarker, MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, Bool, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSColor, NSControlStateValueOff, NSControlStateValueOn, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

use crate::{
    gauge::{draw_text, semibold},
    readout::{Readout, percent_text},
};

/// `100%`가 들어가는 고정 폭.
const CELL_WIDTH: f64 = 32.0;
const HEIGHT: f64 = 22.0;

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    memory: Retained<NSMenuItem>,
    widget: Retained<NSMenuItem>,
    on_top: Retained<NSMenuItem>,
    login: Retained<NSMenuItem>,
    shown: Cell<Option<Readout>>,
    memory_text: RefCell<String>,
}

impl StatusItem {
    /// `target`은 메뉴 동작 선택자를 모두 구현해야 한다.
    pub fn new(
        mtm: MainThreadMarker,
        target: &AnyObject,
        delegate: &ProtocolObject<dyn NSMenuDelegate>,
    ) -> Self {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(CELL_WIDTH * 3.0);
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(delegate));

        let add = |title: &str, action: Option<Sel>, key: &NSString| {
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(title),
                    action,
                    key,
                )
            };
            if action.is_some() {
                unsafe { entry.setTarget(Some(target)) };
            }
            menu.addItem(&entry);
            entry
        };
        let none = ns_string!("");

        // 동작이 없는 항목은 자동으로 선택 불가가 된다.
        let memory = add("메모리 --", None, none);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let widget = add("위젯 보이기", Some(sel!(toggleWidget:)), none);
        let on_top = add("항상 위에 표시", Some(sel!(toggleOnTop:)), none);
        let login = add("로그인 시 자동 실행", Some(sel!(toggleLogin:)), none);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add("TachoMac 종료", Some(sel!(quit:)), ns_string!("q"));
        item.setMenu(Some(&menu));

        Self {
            item,
            memory,
            widget,
            on_top,
            login,
            shown: Cell::new(None),
            memory_text: RefCell::default(),
        }
    }

    pub fn show(&self, mtm: MainThreadMarker, readout: Readout, memory_text: String) {
        if self.shown.replace(Some(readout)) != Some(readout)
            && let Some(button) = self.item.button(mtm)
        {
            button.setImage(Some(&status_image(readout)));
        }
        if *self.memory_text.borrow() != memory_text {
            self.memory.setTitle(&NSString::from_str(&memory_text));
            self.memory_text.replace(memory_text);
        }
    }

    pub fn set_checks(&self, widget: bool, on_top: bool, login: bool) {
        for (item, on) in [
            (&self.widget, widget),
            (&self.on_top, on_top),
            (&self.login, login),
        ] {
            item.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
        }
    }
}

fn status_image(readout: Readout) -> Retained<NSImage> {
    let cells = [
        ("CPU", readout.cpu),
        ("GPU", readout.gpu),
        ("MEM", readout.mem),
    ]
    .map(|(name, value)| (name, percent_text(value)));
    let description = cells
        .iter()
        .map(|(name, value)| format!("{name} {value}"))
        .collect::<Vec<_>>()
        .join(", ");

    let draw = RcBlock::new(move |_rect: NSRect| {
        let black = NSColor::blackColor();
        for (index, (name, value)) in cells.iter().enumerate() {
            let x = CELL_WIDTH * (index as f64 + 0.5);
            draw_text(name, NSPoint::new(x, 5.5), 8.0, semibold(), &black);
            draw_text(value, NSPoint::new(x, 15.5), 11.0, semibold(), &black);
        }
        Bool::YES
    });
    let size = NSSize::new(CELL_WIDTH * 3.0, HEIGHT);
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, true, &draw);
    // 템플릿 이미지는 메뉴바 밝기에 맞춰 시스템이 색을 입힌다.
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&NSString::from_str(&description)));
    image
}
````

- [ ] **Step 2: Implement settings persistence**

`crates/tacho-app/src/settings.rs`:

````rust
//! `NSUserDefaults`에 저장하는 설정. 창 위치는 `panel`의 자동 저장 이름이 맡는다.

use objc2_foundation::{NSString, NSUserDefaults};

// 저장된 값이 없으면 `false`이므로, 기본값이 꺼짐이 되도록 이름을 정했다.
const WIDGET_HIDDEN: &str = "widgetHidden";
const ALWAYS_ON_TOP: &str = "alwaysOnTop";

pub fn widget_visible() -> bool {
    !get(WIDGET_HIDDEN)
}

pub fn set_widget_visible(visible: bool) {
    set(WIDGET_HIDDEN, !visible);
}

pub fn always_on_top() -> bool {
    get(ALWAYS_ON_TOP)
}

pub fn set_always_on_top(on: bool) {
    set(ALWAYS_ON_TOP, on);
}

fn get(key: &str) -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(key))
}

fn set(key: &str, value: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(value, &NSString::from_str(key));
}
````

- [ ] **Step 3: Implement launch at login**

`crates/tacho-app/src/login_item.rs`:

````rust
//! 로그인 시 자동 실행. 서명된 `.app`으로 실행할 때만 동작한다.

use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub fn is_enabled() -> bool {
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

/// 실패하면 사용자에게 보여줄 메시지를 돌려준다.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let service = unsafe { SMAppService::mainAppService() };
    let result = unsafe {
        if enabled {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    result.map_err(|error| error.localizedDescription().to_string())?;

    if enabled && unsafe { service.status() } == SMAppServiceStatus::RequiresApproval {
        return Err("시스템 설정 > 일반 > 로그인 항목에서 TachoMac을 허용해 주세요.".to_owned());
    }
    Ok(())
}
````

- [ ] **Step 4: Register modules**

`crates/tacho-app/src/main.rs`:

````rust
mod gauge;
mod geometry;
mod login_item;
mod panel;
mod power;
mod readout;
mod settings;
mod status_item;

fn main() {}
````

- [ ] **Step 5: Confirm compilation**

Run: `cargo check -p tacho-app`
Expected: No errors (`dead_code` warnings are expected)

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat: add menu bar item and settings" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 7: Wire Up the App

**Files:**
- Create: `crates/tacho-app/src/app.rs`
- Modify: `crates/tacho-app/src/main.rs` (replace entirely)

- [ ] **Step 1: Implement the app delegate**

`crates/tacho-app/src/app.rs`:

````rust
//! 앱 델리게이트. 타이머로 측정해 위젯과 메뉴바에 전달한다.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSAlert, NSApplication, NSApplicationDelegate, NSMenu, NSMenuDelegate, NSWindowDelegate,
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidSleepNotification,
    NSWorkspaceScreensDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    NSNotification, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, ns_string,
};
use tacho_metrics::Sampler;

use crate::{
    login_item,
    panel::WidgetPanel,
    power::{PowerEvent, PowerState},
    readout::{FailureLog, Readout, memory_text},
    settings,
    status_item::StatusItem,
};

unsafe extern "C-unwind" {
    /// Foundation의 통합 로그 함수. 바인딩이 제공되지 않아 직접 선언한다.
    fn NSLog(format: &NSString, ...);
}

const INTERVAL_SECONDS: f64 = 2.0;
const TOLERANCE_SECONDS: f64 = 0.5;

struct Ui {
    panel: WidgetPanel,
    status: StatusItem,
}

pub struct Ivars {
    ui: OnceCell<Ui>,
    sampler: RefCell<Sampler>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    power: RefCell<PowerState>,
    failures: RefCell<FailureLog>,
    latest: Cell<Readout>,
    cpu_warming: Cell<bool>,
}

define_class!(
    // SAFETY: NSObject는 하위 클래스에 추가 요구사항이 없고, Drop을 구현하지 않는다.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            self.launch();
        }

        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screens_changed(&self, _: &NSNotification) {
            if let Some(ui) = self.ivars().ui.get() {
                ui.panel.keep_on_screen(self.mtm());
            }
        }
    }

    unsafe impl NSWindowDelegate for AppDelegate {
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occlusion_changed(&self, _: &NSNotification) {
            self.refresh_panel();
        }
    }

    unsafe impl NSMenuDelegate for AppDelegate {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, _: &NSMenu) {
            // 자동 실행은 시스템 설정에서도 바뀔 수 있어 열 때마다 확인한다.
            self.refresh_checks();
        }
    }

    impl AppDelegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            self.update();
        }

        #[unsafe(method(willSleep:))]
        fn will_sleep(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::WillSleep);
        }

        #[unsafe(method(didWake:))]
        fn did_wake(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::DidWake);
        }

        #[unsafe(method(screensDidSleep:))]
        fn screens_did_sleep(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::ScreensDidSleep);
        }

        #[unsafe(method(screensDidWake:))]
        fn screens_did_wake(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::ScreensDidWake);
        }

        #[unsafe(method(toggleWidget:))]
        fn toggle_widget(&self, _: Option<&AnyObject>) {
            let visible = !settings::widget_visible();
            settings::set_widget_visible(visible);
            self.ui().panel.set_visible(visible);
        }

        #[unsafe(method(toggleOnTop:))]
        fn toggle_on_top(&self, _: Option<&AnyObject>) {
            let on = !settings::always_on_top();
            settings::set_always_on_top(on);
            self.ui().panel.set_always_on_top(on);
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _: Option<&AnyObject>) {
            if let Err(message) = login_item::set_enabled(!login_item::is_enabled()) {
                self.alert("로그인 시 자동 실행을 변경하지 못했습니다", &message);
            }
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: Option<&AnyObject>) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

impl AppDelegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            ui: OnceCell::new(),
            sampler: RefCell::new(Sampler::new()),
            timer: RefCell::default(),
            power: RefCell::default(),
            failures: RefCell::default(),
            latest: Cell::default(),
            cpu_warming: Cell::new(true),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn ui(&self) -> &Ui {
        self.ivars().ui.get().expect("실행이 끝난 뒤에만 호출된다")
    }

    fn launch(&self) {
        let mtm = self.mtm();
        let ui = Ui {
            panel: WidgetPanel::new(mtm, ProtocolObject::from_ref(self)),
            status: StatusItem::new(mtm, self.as_ref(), ProtocolObject::from_ref(self)),
        };
        ui.panel.set_always_on_top(settings::always_on_top());
        ui.panel.set_visible(settings::widget_visible());
        assert!(self.ivars().ui.set(ui).is_ok(), "launch는 한 번만 호출된다");

        self.observe_power();
        self.start();
    }

    fn observe_power(&self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        unsafe {
            for (selector, name) in [
                (sel!(willSleep:), NSWorkspaceWillSleepNotification),
                (sel!(didWake:), NSWorkspaceDidWakeNotification),
                (
                    sel!(screensDidSleep:),
                    NSWorkspaceScreensDidSleepNotification,
                ),
                (sel!(screensDidWake:), NSWorkspaceScreensDidWakeNotification),
            ] {
                center.addObserver_selector_name_object(self, selector, Some(name), None);
            }
        }
    }

    fn power_changed(&self, event: PowerEvent) {
        let should_run = self.ivars().power.borrow_mut().apply(event);
        let running = self.ivars().timer.borrow().is_some();
        match (should_run, running) {
            (true, false) => self.start(),
            (false, true) => self.stop(),
            _ => {}
        }
    }

    fn start(&self) {
        self.ivars().sampler.borrow_mut().reset();
        self.ivars().cpu_warming.set(true);
        self.update();

        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                INTERVAL_SECONDS,
                self,
                sel!(tick:),
                None,
                true,
            )
        };
        timer.setTolerance(TOLERANCE_SECONDS);
        // common 모드여야 메뉴가 열려 있는 동안에도 갱신된다.
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.ivars().timer.replace(Some(timer));
    }

    fn stop(&self) {
        if let Some(timer) = self.ivars().timer.take() {
            timer.invalidate();
        }
    }

    fn update(&self) {
        let ivars = self.ivars();
        let snapshot = ivars.sampler.borrow_mut().sample();
        let readout = Readout::from_snapshot(&snapshot);
        for name in ivars
            .failures
            .borrow_mut()
            .update(readout, ivars.cpu_warming.replace(false))
        {
            let message = NSString::from_str(&format!("{name} 값을 읽지 못했습니다"));
            unsafe { NSLog(ns_string!("%@"), &*message) };
        }
        ivars.latest.set(readout);
        self.ui()
            .status
            .show(self.mtm(), readout, memory_text(snapshot.memory));
        self.refresh_panel();
    }

    /// 가려져 있으면 건너뛰고, 다시 보일 때 최신 값으로 그린다.
    fn refresh_panel(&self) {
        if let Some(ui) = self.ivars().ui.get()
            && ui.panel.is_exposed()
        {
            ui.panel.show(self.ivars().latest.get());
        }
    }

    fn refresh_checks(&self) {
        self.ui().status.set_checks(
            settings::widget_visible(),
            settings::always_on_top(),
            login_item::is_enabled(),
        );
    }

    fn alert(&self, title: &str, message: &str) {
        let mtm = self.mtm();
        NSApplication::sharedApplication(mtm).activate();
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.addButtonWithTitle(ns_string!("확인"));
        alert.runModal();
    }
}
````

- [ ] **Step 2: Implement the entry point**

`crates/tacho-app/src/main.rs`:

````rust
mod app;
mod gauge;
mod geometry;
mod login_item;
mod panel;
mod power;
mod readout;
mod settings;
mod status_item;

use objc2::{MainThreadMarker, runtime::ProtocolObject};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

fn main() {
    let mtm = MainThreadMarker::new().expect("main은 메인 스레드에서 실행된다");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    // NSApplication은 델리게이트를 약하게 참조하므로 run이 끝날 때까지 보관한다.
    let delegate = app::AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
````

- [ ] **Step 3: Full check**

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Expected: No formatting differences or warnings. 21 tests pass (app 12, metrics 7, integration 2).

- [ ] **Step 4: Confirm runtime behavior**

Run: `cargo run --release -p tacho-app` (quit via `TachoMac 종료` (Quit TachoMac) in the menu)

Expected:
- Three gauges appear in the top-right corner of the main screen and update every 2 seconds. They sit at desktop level, so other windows must be moved aside to see them.
- CPU shows `--` for the first 2 seconds with no needle.
- A two-line readout appears in the menu bar and the menu shows the total memory capacity.
- No Dock icon.

- [ ] **Step 5: Commit**

```bash
git add crates
git commit -m "feat: wire up TachoMac app" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 8: Bundle Creation and Signing

**Files:**
- Create: `packaging/Info.plist`, `scripts/bundle.sh`

- [ ] **Step 1: Write bundle info**

`packaging/Info.plist`:

````xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>ko</string>
    <key>CFBundleExecutable</key>
    <string>TachoMac</string>
    <key>CFBundleIdentifier</key>
    <string>com.rocos.tachomac</string>
    <key>CFBundleName</key>
    <string>TachoMac</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>27.0</string>
    <key>LSUIElement</key>
    <true/>
</dict>
</plist>
````

- [ ] **Step 2: Write the build script**

`scripts/bundle.sh`:

````bash
#!/bin/bash
# 릴리스 빌드 → dist/TachoMac.app 생성 → 서명
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=27.0
cargo build --release -p tacho-app

app=dist/TachoMac.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp target/release/TachoMac "$app/Contents/MacOS/TachoMac"

identity=$(security find-identity -v -p codesigning | awk '/Apple Development/ { print $2; exit }')
codesign --force --sign "${identity:--}" "$app"
codesign --verify --strict "$app"
echo "완료: $app (서명: ${identity:-ad-hoc})"
````

- [ ] **Step 3: Build the bundle**

```bash
chmod +x scripts/bundle.sh
scripts/bundle.sh
plutil -lint dist/TachoMac.app/Contents/Info.plist
```

Expected: `완료: dist/TachoMac.app (서명: ...)` (done) and `OK`. A keychain access dialog may appear on first run.

- [ ] **Step 4: Run the bundle**

Run: `open dist/TachoMac.app`
Expected: Same behavior as Task 7.

- [ ] **Step 5: Commit**

```bash
git add packaging scripts
git commit -m "build: add app bundle script" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```

### Task 9: Runtime Behavior and Resource Usage Verification

**Files:**
- Modify: `STATUS.md`

Proceed with `dist/TachoMac.app` running. Fix any failing item and re-verify.

- [ ] **Step 1: Verify readings**

Open Activity Monitor and compare values.

- CPU: While running `yes > /dev/null & LOAD=$!; sleep 20; kill $LOAD`, the CPU value rises and drops when done.
- GPU: Opening a WebGL demo in a browser raises the GPU value. The trend matches Activity Monitor's Window > GPU History.
- Memory: Compare the menu readout with Activity Monitor's "Memory Used." If they differ by more than 5 percentage points of total capacity, review `calc::used_bytes`.

- [ ] **Step 2: Verify window behavior**

- Drag the instrument cluster to a new position; after quitting and relaunching it should appear at the same position.
- Enabling `항상 위에 표시` (Always on top) places the widget above other windows; disabling it places it behind.
- Disabling `위젯 보이기` (Show widget) persists across relaunches; the menu bar values continue to update.
- The widget remains visible when switching to another desktop (Space).
- If placed on an external monitor and that monitor is disconnected, the widget reappears on the remaining screen.
- After being completely covered by another window and then uncovered, the widget immediately shows the latest values.

- [ ] **Step 3: Verify wake from sleep**

Run: `pmset displaysleepnow`, then wake the display after 10 seconds.
Expected: CPU shows `--` once and then returns to a normal value within about 2 seconds.

- [ ] **Step 4: Verify launch at login**

Copy the app to `/Applications`, run it, and enable `로그인 시 자동 실행` (Launch at login). Verify TachoMac appears under System Settings > General > Login Items, and disappears when the toggle is disabled.

- [ ] **Step 5: 10-minute resource usage measurement**

Run with the widget visible. The goal is a 10-minute average, so do not shorten the measurement.

```bash
PID=$(pgrep -x TachoMac)
ps -o time= -p "$PID"; sleep 600; ps -o time= -p "$PID"
footprint "$PID" | grep phys_footprint
```

Expected: The difference between the two CPU times is ≤ 3.0 s (0.5% of 600 s); `phys_footprint` is ≤ 50 MB.

- [ ] **Step 6: Update status and commit**

In `STATUS.md`, change the `상태` (Status) field to `운영중` (Active) and add the Step 5 measurements and date in the `비고` (Notes) field.

```bash
git add STATUS.md
git commit -m "docs: record verification results" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>"
```
