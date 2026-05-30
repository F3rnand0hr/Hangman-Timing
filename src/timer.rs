// ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::
//  timer.rs — POSIX Timers via SIGALRM (setitimer-based)
// ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, Ordering}};

use libc;

use crate::game::GameState;

// Global flag set by the SIGALRM handler when time expires.
// AtomicBool is safe to write from a signal handler.
// `pub` so integration tests can read/reset it.
pub static TIMED_OUT: AtomicBool = AtomicBool::new(false);

// Shared GameState reachable from inside the signal handler.
// Signal handlers have a fixed C signature (no user-data pointer),
// so the only way to pass state to them is through a module-level global.
static STATE: OnceLock<Arc<Mutex<GameState>>> = OnceLock::new();

fn unblock_sigalrm_on_current_thread() {
    unsafe {
        let mut mask: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut mask);
        libc::sigaddset(&mut mask, libc::SIGALRM);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &mask, std::ptr::null_mut());
    }
}

fn install_sigalrm_handler() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = SigalrmHandler as *const () as libc::sighandler_t;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        libc::sigaction(libc::SIGALRM, &sa, std::ptr::null_mut());
    }
}

// ----------------------------------------------------------
// TODO 3-A: Implement `RegisterSignalHandler`
//   Register `SigalrmHandler` as the handler for SIGALRM.
// ----------------------------------------------------------
pub fn RegisterSignalHandler(state: Arc<Mutex<GameState>>) {
    let _ = STATE.set(state);
    unblock_sigalrm_on_current_thread();
    install_sigalrm_handler();
}

// ----------------------------------------------------------
// TODO 3-B: Implement `SigalrmHandler`
//   This extern "C" function is called by the kernel every second.
//  IMPORTANT::::::Use try_lock() NOT lock() — blocking inside a signal
//       handler can deadlock if the interrupted thread held the lock.
// Read about how to set a value of an AtomicBool in Rust to set TIMED_OUT to false.
// ----------------------------------------------------------
extern "C" fn SigalrmHandler(_sig: libc::c_int) {
    if TIMED_OUT.load(Ordering::SeqCst) {
        return;
    }
    let Some(arc) = STATE.get() else { return; };
    let Ok(mut game) = arc.try_lock() else { return; };

    game.secs_remaining = game.secs_remaining.saturating_sub(1);
    if game.secs_remaining == 0 {
        game.round_over = true;
        TIMED_OUT.store(true, Ordering::SeqCst);
        Stop();
    }
}

// ----------------------------------------------------------
// TODO 4-A: Implement `TimeOutForLevel`
//   Returns the number of seconds allowed per word at each level:
// ----------------------------------------------------------
pub fn TimeOutForLevel(level: usize) -> u64 {
    match level {
        1 => 300,
        2 => 180,
        3 => 120,
        _ => 300,
    }
}

// ----------------------------------------------------------
// TODO 3-D: Implement `start`
//   Arm an interval timer that fires SIGALRM every 1 second.
//   Reset TIMED_OUT to false before arming.
// ----------------------------------------------------------
pub fn Start(_timeout_secs: u64) {
    Stop();
    unblock_sigalrm_on_current_thread();
    TIMED_OUT.store(false, Ordering::SeqCst);
    let itv = libc::itimerval {
        it_value:    libc::timeval { tv_sec: 1, tv_usec: 0 },
        it_interval: libc::timeval { tv_sec: 1, tv_usec: 0 },
    };
    unsafe {
        libc::setitimer(libc::ITIMER_REAL, &itv, std::ptr::null_mut());
    }
}


pub fn Stop() {
    let zero = libc::itimerval {
        it_interval: libc::timeval { tv_sec: 0, tv_usec: 0 },
        it_value:    libc::timeval { tv_sec: 0, tv_usec: 0 },
    };
    unsafe {
        libc::setitimer(libc::ITIMER_REAL, &zero, std::ptr::null_mut());
    }
    TIMED_OUT.store(false, Ordering::SeqCst);
}


