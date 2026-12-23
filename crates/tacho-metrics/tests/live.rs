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

    // 간격이 1초보다 짧으면 macOS가 이전 CPU 값을 그대로 돌려줄 수 있다.
    sleep(Duration::from_millis(1500));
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
