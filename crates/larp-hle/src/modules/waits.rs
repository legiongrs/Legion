//! The title's `Sleep`, passed to the host with the call's place in the
//! title noted for the frame's waits (`larp_gpu::framewaits`): its
//! polls sleep where its render thread ends a frame and where one of its
//! pools has run out, and only the place tells those apart.
//!
//! One `Sleep(0)` is not passed on once the host asks for that
//! ([`skip_task_yield_at`]): a yield the title makes in the middle of a
//! recording task, at a place whose code the host has verified. The call
//! returns at once, as `Sleep(0)` does when no other thread is ready, and
//! nothing else the title does there changes.
#![allow(non_snake_case)]

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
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

/// The place of the `Sleep(0)` a recording task skips (the return address's
/// offset in the title's image); 0: none.
static TASK_YIELD_PLACE: AtomicUsize = AtomicUsize::new(0);
static TASK_YIELDS_SKIPPED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static IS_AUDIO_THREAD: Cell<bool> = const { Cell::new(false) };
    static THREAD_TIMER: RefCell<Option<HiresTimer>> = const { RefCell::new(None) };
    static TIMER_FAILED: Cell<bool> = const { Cell::new(false) };
    /// This thread is inside a recording task ([`RecordingTask`]).
    static IN_RECORDING_TASK: Cell<bool> = const { Cell::new(false) };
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

/// From now on a `Sleep(0)` that returns to `place` (an offset in the
/// title's image) returns at once on a thread inside a [`RecordingTask`].
/// The caller has verified the title's code at that place; 0 turns it off.
pub fn skip_task_yield_at(place: usize) {
    TASK_YIELD_PLACE.store(place, Relaxed);
}

/// The `Sleep(0)` calls skipped so far.
pub fn task_yields_skipped() -> u64 {
    TASK_YIELDS_SKIPPED.load(Relaxed)
}

/// The calling thread runs a recording task of the title until this is
/// dropped: the only time [`skip_task_yield_at`]'s place is honoured.
pub struct RecordingTask {
    was: bool,
    /// Entered and left on one thread.
    _thread: PhantomData<*const ()>,
}

impl RecordingTask {
    pub fn enter() -> Self {
        Self { was: IN_RECORDING_TASK.replace(true), _thread: PhantomData }
    }
}

impl Drop for RecordingTask {
    fn drop(&mut self) {
        IN_RECORDING_TASK.set(self.was);
    }
}

/// Whether `Sleep(ms)` from `place` is the yield to skip: a `Sleep(0)`
/// only, at the armed place only, inside a recording task only.
#[inline]
fn is_task_yield(ms: u32, place: usize, armed: usize, in_task: bool) -> bool {
    ms == 0 && armed != 0 && place == armed && in_task
}

/// True if this call is skipped, which it then counts.
#[inline]
fn skip_task_yield(ms: u32, place: usize) -> bool {
    if ms != 0 {
        return false;
    }
    let armed = TASK_YIELD_PLACE.load(Relaxed);
    if armed == 0 || !is_task_yield(ms, place, armed, IN_RECORDING_TASK.get()) {
        return false;
    }
    let n = TASK_YIELDS_SKIPPED.fetch_add(1, Relaxed) + 1;
    if n == 1 || (n >= 4096 && n.is_power_of_two()) {
        tracing::info!("waits: Sleep(0) at title+{place:#x} skipped inside a recording task (skipped={n})");
    }
    true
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
    if skip_task_yield(ms, place) {
        return;
    }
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

    const AT: usize = 0x0098_6B03;

    #[test]
    fn only_the_armed_zero_sleep_inside_a_recording_task_is_a_task_yield() {
        assert!(is_task_yield(0, AT, AT, true));
        // A sleep of any length is the title's to make.
        assert!(!is_task_yield(1, AT, AT, true));
        assert!(!is_task_yield(u32::MAX, AT, AT, true));
        // Another place, and a caller outside the title's image (place 0).
        assert!(!is_task_yield(0, AT + 1, AT, true));
        assert!(!is_task_yield(0, AT - 5, AT, true));
        assert!(!is_task_yield(0, 0, AT, true));
        // The same place outside a recording task.
        assert!(!is_task_yield(0, AT, AT, false));
        // Not armed.
        assert!(!is_task_yield(0, AT, 0, true));
        assert!(!is_task_yield(0, 0, 0, true));
    }

    // The only test that arms the process-wide place or skips a yield.
    #[test]
    fn skipped_yields_are_counted_and_the_scope_ends_with_the_task() {
        let before = task_yields_skipped();
        {
            let _task = RecordingTask::enter();
            assert!(!skip_task_yield(0, AT), "not armed");
        }
        skip_task_yield_at(AT);
        assert!(!skip_task_yield(0, AT), "outside a task");
        {
            let _task = RecordingTask::enter();
            assert!(skip_task_yield(0, AT));
            assert!(skip_task_yield(0, AT));
            assert!(!skip_task_yield(1, AT));
            assert!(!skip_task_yield(0, AT + 4));
            {
                let _inner = RecordingTask::enter();
                assert!(skip_task_yield(0, AT));
            }
            // Leaving an inner scope does not end the outer one.
            assert!(skip_task_yield(0, AT));
            // The scope is this thread's alone.
            assert!(!std::thread::spawn(|| skip_task_yield(0, AT)).join().unwrap());
        }
        assert!(!skip_task_yield(0, AT), "the task is over");
        assert_eq!(task_yields_skipped(), before + 4);

        skip_task_yield_at(0);
        let _task = RecordingTask::enter();
        assert!(!skip_task_yield(0, AT), "turned off");
        assert_eq!(task_yields_skipped(), before + 4);
    }
}
