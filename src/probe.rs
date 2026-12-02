//! What DrawnUi.ListBench measures (ListProbe.cs), measured in DrawnUI for Rust: frame gaps while the list scrolls
//! (wall clock at the start of every drawn frame, as the bench reads the platform frame callback), the CPU time of
//! each frame (`Cx::frame_stats`), long frames (over 1.5x the median), memory.

use std::time::Instant;

use drawnui::prelude::Cx;

/// Frame gaps and per-frame CPU time from `start` on.
#[derive(Default)]
pub struct Clock {
    started_at: Option<Instant>,
    last: Option<Instant>,
    gaps: Vec<f64>,
    busy: Vec<f32>,
    binds0: usize,
    at_end_ms: f64,
}

impl Clock {
    pub fn start(&mut self, binds: usize) {
        let now = Instant::now();
        *self = Clock { started_at: Some(now), last: Some(now), binds0: binds, ..Clock::default() };
        self.gaps.reserve(2048);
        self.busy.reserve(2048);
    }

    /// One drawn frame: its gap to the previous one and the CPU time of the previous frame. Returns ms since start.
    pub fn sample(&mut self, cx: &Cx) -> f64 {
        self.sample_at_end(cx, false)
    }

    /// `sample`, adding the gap to the time spent at the list's end when `at_end`.
    pub fn sample_at_end(&mut self, cx: &Cx, at_end: bool) -> f64 {
        let now = Instant::now();
        let gap = self.last.map_or(0.0, |last| (now - last).as_secs_f64() * 1000.0);
        self.last = Some(now);
        self.gaps.push(gap);
        self.busy.push(cx.frame_stats().frame_time_ms);
        if at_end {
            self.at_end_ms += gap;
        }
        self.started_at.map_or(0.0, |s| (now - s).as_secs_f64() * 1000.0)
    }

    pub fn summary(&self, binds: usize, feed: Option<()>) -> String {
        let mut gaps = self.gaps.clone();
        gaps.sort_by(f64::total_cmp);
        let mut busy = self.busy.clone();
        busy.sort_by(f32::total_cmp);
        let median = at(&gaps, 0.5);
        let long = gaps.iter().filter(|&&g| g > median * 1.5).count();
        let end = if feed.is_some() { format!(" atEndMs={:.0}", self.at_end_ms) } else { String::new() };
        format!(
            "frames={} median={median:.1} p95={:.1} p99={:.1} max={:.1} long={long}{end} cpuP50={:.1} cpuP99={:.1} {} rowBinds={}",
            gaps.len(),
            at(&gaps, 0.95),
            at(&gaps, 0.99),
            gaps.last().copied().unwrap_or(0.0),
            at(&busy, 0.5),
            at(&busy, 0.99),
            memory(),
            binds - self.binds0
        )
    }
}

fn at<T: Copy + Default>(sorted: &[T], q: f64) -> T {
    if sorted.is_empty() {
        return T::default();
    }
    sorted[((q * sorted.len() as f64) as usize).min(sorted.len() - 1)]
}

/// Resident memory of the process (the working set the bench reports).
pub fn memory() -> String {
    // ponytail: statm counts pages; 4 KB pages assumed (the BV8800), read the page size if a 16 KB device is measured
    let resident = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok());
    match resident {
        Some(pages) => format!("ws={:.1}MB", pages as f64 * 4096.0 / 1_048_576.0),
        None => "ws=?".into(),
    }
}

/// Time of a mark, in ns: CLOCK_MONOTONIC on Android (the clock of SurfaceFlinger's present times, which the host reads),
/// the wall clock elsewhere (in the browser Date.now; the host maps it to the phone's monotonic clock).
pub fn now_ns() -> i64 {
    #[cfg(target_os = "android")]
    {
        #[repr(C)]
        struct Timespec {
            sec: i64,
            nsec: i64,
        }
        unsafe extern "C" {
            fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
        }
        let mut ts = Timespec { sec: 0, nsec: 0 };
        // SAFETY: a valid timespec; 1 = CLOCK_MONOTONIC.
        unsafe { clock_gettime(1, &mut ts) };
        ts.sec * 1_000_000_000 + ts.nsec
    }
    #[cfg(not(target_os = "android"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i64)
    }
}

/// A moment the host lines up with the presented frames (dev/measure.sh of DrawnUi.ListBench).
pub fn mark(name: &str, t: i64, extra: &str) {
    log(&format!("mark {name} t={t}{extra}"));
}

/// In-app diagnostics (frame clock, per-frame CPU time, memory): `diag` in the setting (`list,even,diag`) or `?diag=1`.
/// Scored runs leave them off: the host times them from the frames the system presented.
pub fn diag() -> bool {
    static DIAG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DIAG.get_or_init(|| setting().is_some_and(|s| s.contains("diag")))
}

pub fn log(line: &str) {
    let line = format!("LISTBENCH {line}");
    #[cfg(target_os = "android")]
    {
        use std::ffi::{CString, c_char, c_int};
        #[link(name = "log")]
        unsafe extern "C" {
            fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
        }
        if let Ok(text) = CString::new(line) {
            // SAFETY: NUL-terminated tag and text; 4 = ANDROID_LOG_INFO.
            unsafe { __android_log_write(4, c"listbench".as_ptr(), text.as_ptr()) };
        }
    }
    #[cfg(not(target_os = "android"))]
    println!("{line}");
}

/// The hands-free run: Android property `debug.listbench`, elsewhere the `LISTBENCH` environment variable.
pub fn setting() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        use std::ffi::{CStr, c_char, c_int};
        unsafe extern "C" {
            fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
        }
        let mut value = [0 as c_char; 92]; // PROP_VALUE_MAX
        // SAFETY: a NUL-terminated name and a buffer of PROP_VALUE_MAX bytes.
        let len = unsafe { __system_property_get(c"debug.listbench".as_ptr(), value.as_mut_ptr()) };
        (len > 0).then(|| unsafe { CStr::from_ptr(value.as_ptr()) }.to_string_lossy().into_owned())
    }
    // in the browser: ?bench=list|loadmore|view&rows=even|uneven[&diag=1], as the Flutter twin's web page
    #[cfg(target_os = "emscripten")]
    {
        use std::ffi::{CStr, c_char};
        unsafe extern "C" {
            fn emscripten_run_script_string(script: *const c_char) -> *const c_char;
        }
        let script = c"(function(){var q=new URLSearchParams(location.search),b=q.get('bench');return b?b+','+(q.get('rows')||'even')+(q.get('diag')?',diag':''):''})()";
        // SAFETY: a NUL-terminated script; emscripten returns a NUL-terminated string it owns until the next call.
        let value = unsafe { CStr::from_ptr(emscripten_run_script_string(script.as_ptr())) }.to_string_lossy().into_owned();
        (!value.is_empty()).then_some(value)
    }
    #[cfg(not(any(target_os = "android", target_os = "emscripten")))]
    std::env::var("LISTBENCH").ok()
}

/// Milliseconds since this process started: /proc/self/stat start time (clock ticks since boot, 10 ms steps) against
/// the boot clock (CLOCK_BOOTTIME), the same way the Flutter twin reads it. `None` where there is no /proc.
pub fn since_start_ms() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
    let start_ticks: f64 = fields.get(19)?.parse().ok()?; // field 22 of the line, counted after the command name
    #[cfg(target_os = "android")]
    {
        #[repr(C)]
        struct Timespec {
            sec: i64,
            nsec: i64,
        }
        unsafe extern "C" {
            fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
        }
        let mut ts = Timespec { sec: 0, nsec: 0 };
        // SAFETY: a valid timespec; 7 = CLOCK_BOOTTIME.
        if unsafe { clock_gettime(7, &mut ts) } != 0 {
            return None;
        }
        Some(ts.sec as f64 * 1000.0 + ts.nsec as f64 / 1e6 - start_ticks * 10.0)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = start_ticks;
        None
    }
}
/// When this process started, on the monotonic clock (CLOCK_MONOTONIC, the clock of SurfaceFlinger's frame times), in
/// ms: the monotonic time now minus `since_start_ms`.
pub fn start_monotonic_ms() -> Option<f64> {
    let since = since_start_ms()?;
    #[cfg(target_os = "android")]
    {
        #[repr(C)]
        struct Timespec {
            sec: i64,
            nsec: i64,
        }
        unsafe extern "C" {
            fn clock_gettime(clock: i32, ts: *mut Timespec) -> i32;
        }
        let mut ts = Timespec { sec: 0, nsec: 0 };
        // SAFETY: a valid timespec; 1 = CLOCK_MONOTONIC.
        if unsafe { clock_gettime(1, &mut ts) } != 0 {
            return None;
        }
        Some(ts.sec as f64 * 1000.0 + ts.nsec as f64 / 1e6 - since)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = since;
        None
    }
}

/// How each row is cached: one picture per row (`CacheType::Image`), as the bench runs. In the browser a diagnostic
/// `?cache=operations|none|image` on the page address picks another, to compare what the GPU pays for.
pub fn row_cache() -> drawnui::prelude::CacheType {
    use drawnui::prelude::CacheType;
    #[cfg(target_os = "emscripten")]
    {
        use std::ffi::{CStr, c_char};
        unsafe extern "C" {
            fn emscripten_run_script_string(script: *const c_char) -> *const c_char;
        }
        let script = c"new URLSearchParams(location.search).get('cache')||''";
        // SAFETY: a NUL-terminated script; emscripten returns a NUL-terminated string it owns until the next call.
        let value = unsafe { CStr::from_ptr(emscripten_run_script_string(script.as_ptr())) }.to_string_lossy().into_owned();
        match value.as_str() {
            "operations" => return CacheType::Operations,
            "none" => return CacheType::None,
            _ => {}
        }
    }
    CacheType::Image
}