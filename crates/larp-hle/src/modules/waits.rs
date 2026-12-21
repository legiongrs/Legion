//! The title's `Sleep`, passed to the host with the call's place in the
//! title noted for the frame's waits (`larp_gpu::framewaits`): its
//! polls sleep where its render thread ends a frame and where one of its
//! pools has run out, and only the place tells those apart.
#![allow(non_snake_case)]

use std::cell::{Cell, RefCell};
use std::ptr::null;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
    TIMER_ALL_ACCESS, WaitForSingleObject,
};

use super::apu::workers;
use crate::{HleModule, hle_export, runtime};

/// Maximum title `Sleep(ms)` handled by the high-resolution waitable timer
/// (`LEGION_HIRES_SLEEP`). Longer sleeps (such as the audio mixer's ~4 ms
/// block waits) always stay on plain Win32 `Sleep`.
const HIRES_MAX_MS: u32 = 2;

/// Number of learned audio-thread return-address offsets kept off the timer.
const AUDIO_PLACE_SLOTS: usize = 32;

static HIRES_ENABLED: AtomicBool = AtomicBool::new(false);
static HIRES_ACTIVE_INIT: OnceLock<bool> = OnceLock::new();
static AUDIO_PLACES: [AtomicUsize; AUDIO_PLACE_SLOTS] =
    [const { AtomicUsize::new(0) }; AUDIO_PLACE_SLOTS];
static HIRES_STATS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3]; // [timer_calls, audio_skipped, fallback]

thread_local! {
    static IS_AUDIO_THREAD: Cell<bool> = const { Cell::new(false) };
    static THREAD_TIMER: RefCell<Option<HiresTimer>> = const { RefCell::new(None) };
    static TIMER_FAILED: Cell<bool> = const { Cell::new(false) };
}

struct HiresTimer(HANDLE);

impl Drop for HiresTimer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: owned waitable timer handle created for this thread.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn parse_hires_sleep(raw: Option<&str>) -> bool {
    raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

fn init_hires_sleep() -> bool {
    *HIRES_ACTIVE_INIT.get_or_init(|| {
        let on = parse_hires_sleep(std::env::var("LEGION_HIRES_SLEEP").ok().as_deref());
        HIRES_ENABLED.store(on, Relaxed);
        if on {
            tracing::info!(
                max_ms = HIRES_MAX_MS,
                "legion: high-resolution waitable timer enabled for short title polls (LEGION_HIRES_SLEEP=on)"
            );
        }
        on
    })
}

/// Mark the calling thread as an audio producer or worker so `LEGION_HIRES_SLEEP`
/// leaves its sleeps (and its learned title callsites) on plain Win32 `Sleep`.
#[inline]
pub(crate) fn mark_audio_thread() {
    IS_AUDIO_THREAD.set(true);
}

#[inline]
fn hires_eligible_ms(ms: u32) -> bool {
    (1..=HIRES_MAX_MS).contains(&ms)
}

fn remember_audio_place(place: usize) {
    if place == 0 {
        return;
    }
    for slot in &AUDIO_PLACES {
        let cur = slot.load(Relaxed);
        if cur == place {
            return;
        }
        if cur == 0
            && slot
                .compare_exchange(0, place, Relaxed, Relaxed)
                .is_ok()
        {
            return;
        }
    }
}

fn is_audio_place(place: usize) -> bool {
    if place == 0 {
        return false;
    }
    for slot in &AUDIO_PLACES {
        let cur = slot.load(Relaxed);
        if cur == place {
            return true;
        }
        if cur == 0 {
            return false;
        }
    }
    false
}

/// Sleep `ms` milliseconds using a per-thread `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`
/// timer. Returns `false` if the OS refuses high-resolution timer creation or arming.
fn hires_wait_ms(ms: u32) -> bool {
    if TIMER_FAILED.get() {
        return false;
    }
    let handle = THREAD_TIMER.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some(t) = guard.as_ref() {
            return Some(t.0);
        }
        // SAFETY: anonymous thread-private high-resolution waitable timer.
        let h = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if h.is_null() {
            TIMER_FAILED.set(true);
            return None;
        }
        *guard = Some(HiresTimer(h));
        Some(h)
    });
    let Some(handle) = handle else {
        return false;
    };
    // Negative 100-ns intervals express relative wait time (`ms` ms, never less).
    let due_100ns = -(i64::from(ms) * 10_000);
    // SAFETY: `handle` is alive in `THREAD_TIMER` for the duration of this call.
    let armed = unsafe { SetWaitableTimer(handle, &due_100ns, 0, None, null(), 0) != 0 };
    if !armed {
        return false;
    }
    // SAFETY: waits for the armed thread-local timer.
    unsafe { WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 }
}

fn sleep_maybe_hires(place: usize, ms: u32) {
    if HIRES_ENABLED.load(Relaxed) && hires_eligible_ms(ms) {
        if IS_AUDIO_THREAD.get() {
            remember_audio_place(place);
            HIRES_STATS[1].fetch_add(1, Relaxed);
        } else if is_audio_place(place) {
            HIRES_STATS[1].fetch_add(1, Relaxed);
        } else if hires_wait_ms(ms) {
            HIRES_STATS[0].fetch_add(1, Relaxed);
            return;
        } else {
            HIRES_STATS[2].fetch_add(1, Relaxed);
        }
    }
    // SAFETY: plain wait.
    unsafe { windows_sys::Win32::System::Threading::Sleep(ms) };
}

/// `Sleep(ms)`: the return address is the place, and it is on the stack
/// only here, before any frame of ours.
#[unsafe(naked)]
extern "system" fn Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<false>)
}

// Choose the entry point when registering imports. Regular Sleep calls
// have no audio bookkeeping, TLS lookups or extra timing checks.
#[unsafe(naked)]
extern "system" fn timed_Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from::<true>)
}

/// `Sleep(ms)` called from `caller`.
extern "system" fn sleep_from<const TIMED: bool>(ms: u32, caller: usize) {
    // An offset past the image's end is a caller above the title, and
    // reads as one.
    let place = runtime::main_image()
        .and_then(|base| caller.checked_sub(base))
        .unwrap_or(0);
    let sleep = || sleep_maybe_hires(place, ms);
    larp_gpu::framewaits::title_sleep(place, ms, || {
        if TIMED {
            workers::timed_sleep(place, ms, sleep);
        } else {
            sleep();
        }
    });
}

pub(crate) fn module() -> HleModule {
    let _ = init_hires_sleep();
    let mut export = hle_export!(Sleep);
    if workers::timing_enabled() {
        export.address = timed_Sleep as *const () as usize;
    }
    HleModule {
        name: "waits",
        dlls: &["kernel32.dll", "kernelbase.dll", "api-ms-win-core-synch-*"],
        exports: vec![export],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legion_hires_sleep_parsing_and_bounds() {
        assert!(!parse_hires_sleep(None));
        assert!(!parse_hires_sleep(Some("")));
        assert!(!parse_hires_sleep(Some("0")));
        assert!(!parse_hires_sleep(Some("off")));
        assert!(parse_hires_sleep(Some("1")));
        assert!(parse_hires_sleep(Some("ON")));
        assert!(parse_hires_sleep(Some("true")));
        assert!(parse_hires_sleep(Some("yes")));

        assert!(!hires_eligible_ms(0));
        assert!(hires_eligible_ms(1));
        assert!(hires_eligible_ms(2));
        assert!(!hires_eligible_ms(3));
        assert!(!hires_eligible_ms(4));
    }

    #[test]
    fn legion_hires_audio_places_and_timer_smoke() {
        const TEST_SITE: usize = 0x1234_5678;
        assert!(!is_audio_place(0));
        assert!(!is_audio_place(TEST_SITE));
        remember_audio_place(TEST_SITE);
        assert!(is_audio_place(TEST_SITE));
        assert!(hires_wait_ms(1), "Windows 10 1803+/11 high-res waitable timer should succeed");
    }
}
