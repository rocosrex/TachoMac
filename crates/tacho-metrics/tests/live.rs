//! Reads live system values. Must be run on an Apple Silicon Mac.

use std::{thread::sleep, time::Duration};

use tacho_metrics::Sampler;

#[test]
fn reads_live_values_in_range() {
    let mut sampler = Sampler::new();
    assert_eq!(
        sampler.sample().cpu_percent,
        None,
        "first measurement has no baseline"
    );

    // If the interval is shorter than 1 second, macOS may return the previous CPU value unchanged.
    sleep(Duration::from_millis(1500));
    let snapshot = sampler.sample();
    println!("{snapshot:?}");

    let cpu = snapshot.cpu_percent.expect("CPU");
    let gpu = snapshot.gpu_percent.expect("GPU");
    let memory = snapshot.memory.expect("memory");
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
