//! Build with rustc --edition=2021 -O tests/idle_probe.rs (Windows x64).
//! Expects a fresh fixture directory containing the QA executable Idle.exe.
use std::{
    os::windows::io::AsRawHandle,
    path::Path,
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};
type Handle = *mut std::ffi::c_void;
#[repr(C)]
#[derive(Default)]
struct Memory {
    cb: u32,
    faults: u32,
    peak_ws: usize,
    ws: usize,
    peak_paged: usize,
    paged: usize,
    peak_np: usize,
    np: usize,
    file: usize,
    peak_file: usize,
    private: usize,
    private_ws: usize,
    shared: u64,
}
#[link(name = "kernel32")]
extern "system" {
    fn K32GetProcessMemoryInfo(h: Handle, p: *mut Memory, cb: u32) -> i32;
    fn GetProcessIoCounters(h: Handle, p: *mut u64) -> i32;
    fn GetProcessTimes(
        h: Handle,
        created: *mut u64,
        exit: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
}
fn sample(h: Handle) -> (Memory, [u64; 6], u64) {
    let mut mem = Memory {
        cb: std::mem::size_of::<Memory>() as u32,
        ..Default::default()
    };
    let mut io = [0u64; 6];
    let (mut a, mut b, mut k, mut u) = (0, 0, 0, 0);
    unsafe {
        assert_ne!(K32GetProcessMemoryInfo(h, &mut mem, mem.cb), 0);
        assert_ne!(GetProcessIoCounters(h, io.as_mut_ptr()), 0);
        assert_ne!(GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u), 0);
    }
    (mem, io, k + u)
}
fn main() {
    let marker = Path::new("idle-ready.txt");
    assert!(!marker.exists());
    let launch = Instant::now();
    let mut child = Command::new(std::env::current_dir().unwrap().join("Idle.exe"))
        .arg("--bench-idle")
        .spawn()
        .unwrap();
    while !marker.is_file() {
        assert!(child.try_wait().unwrap().is_none() && launch.elapsed().as_secs() < 38);
        sleep(Duration::from_millis(10));
    }
    let ready = launch.elapsed().as_millis();
    sleep(Duration::from_secs(3));
    let (_, io0, c0) = sample(child.as_raw_handle());
    let t = Instant::now();
    sleep(Duration::from_secs(6));
    let (m, io1, c1) = sample(child.as_raw_handle());
    let d = t.elapsed().as_secs_f64();
    assert!(child.wait().unwrap().success());
    println!("{} marker_ms={} elapsed_s={:.3} cpu_pct_1core={:.3} ws={} private_ws={} commit={} peak_ws={} read_B={} write_B={}",
        std::fs::read_to_string(marker).unwrap(),ready,d,(c1-c0) as f64/100000./d,m.ws,m.private_ws,m.private,m.peak_ws,io1[3]-io0[3],io1[4]-io0[4]);
}
