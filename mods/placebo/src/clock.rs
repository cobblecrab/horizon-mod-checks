//! The time on the clock of this computer, which Rust itself doesn't tell: only for the name of a file that's put aside.

/// Like `20261229_084200`.
pub fn now() -> String {
    let [year, month, day, hour, minute, second] = clock();
    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}")
}

#[cfg(windows)]
fn clock() -> [i32; 6] {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut time = [0; 8];
    // SAFETY: `SYSTEMTIME` is eight 16-bit numbers, and it's written whole.
    unsafe { GetLocalTime(&mut time) };
    let [year, month, _, day, hour, minute, second, _] = time.map(i32::from);
    [year, month, day, hour, minute, second]
}

#[cfg(not(windows))]
fn clock() -> [i32; 6] {
    unsafe extern "C" {
        fn localtime_r(seconds: *const i64, time: *mut [i32; 32]) -> *mut [i32; 32];
    }
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let mut time = [0; 32];
    // SAFETY: `struct tm` starts with nine numbers and is at most 56 bytes; there's room for 128.
    unsafe { localtime_r(&seconds, &mut time) };
    let [second, minute, hour, day, month, year, ..] = time;
    [year + 1900, month + 1, day, hour, minute, second]
}
