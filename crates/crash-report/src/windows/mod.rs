//! Crash reports on Windows.
//!
//! A crashed thread can do very little: its stack may be full, and it may hold a lock that anything
//! else would wait for. So a thread that was started in advance does the work, and the crashed one
//! only waits for it, for a limited time.

#![expect(
    unsafe_code,
    reason = "crashes only reach a program through the system's own interface"
)]

mod dump;
mod message;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};
use std::{panic, ptr};

use windows::Win32::Foundation::{
    EXCEPTION_ACCESS_VIOLATION, EXCEPTION_ARRAY_BOUNDS_EXCEEDED, EXCEPTION_BREAKPOINT,
    EXCEPTION_DATATYPE_MISALIGNMENT, EXCEPTION_ILLEGAL_INSTRUCTION, EXCEPTION_IN_PAGE_ERROR,
    EXCEPTION_INT_DIVIDE_BY_ZERO, EXCEPTION_PRIV_INSTRUCTION, EXCEPTION_STACK_OVERFLOW, NTSTATUS,
};
use windows::Win32::System::Diagnostics::Debug::{
    CONTEXT, EXCEPTION_POINTERS, EXCEPTION_RECORD, RtlCaptureContext, SEM_FAILCRITICALERRORS,
    SEM_NOGPFAULTERRORBOX, SetErrorMode, SetUnhandledExceptionFilter,
};
use windows::Win32::System::Threading::GetCurrentThreadId;

use crate::{CrashReports, Error, Result};

pub(super) use message::show_if_asked as show_message_if_asked;

/// The time a crashed thread waits for its report. If something is badly broken it never comes.
const PATIENCE: Duration = Duration::from_secs(20);

const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Answers of an exception handler.
const EXECUTE_HANDLER: i32 = 1;
const CONTINUE_SEARCH: i32 = 0;

/// Stands for a panic in a report, since that is not one of the processor's exceptions.
/// Windows calls it `STATUS_FATAL_APP_EXIT`.
const PANIC_CODE: NTSTATUS = NTSTATUS(0x4000_0015);

static REPORTS: OnceLock<CrashReports> = OnceLock::new();
static REPORTER: OnceLock<Thread> = OnceLock::new();
static CRASH: CrashSlot = CrashSlot::new();

/// The place in the code where a panic came from.
static PANIC_PLACE: Mutex<Option<String>> = Mutex::new(None);

/// The details that a crashed thread hands to the reporter. A crashed thread can neither lock nor
/// allocate, so these are plain atomics.
struct CrashSlot {
    is_taken: AtomicBool,
    thread: AtomicU32,

    /// Null until there is something to report.
    exception: AtomicPtr<EXCEPTION_POINTERS>,
    is_reported: AtomicBool,
}

impl CrashSlot {
    const fn new() -> Self {
        Self {
            is_taken: AtomicBool::new(false),
            thread: AtomicU32::new(0),
            exception: AtomicPtr::new(ptr::null_mut()),
            is_reported: AtomicBool::new(false),
        }
    }
}

pub(super) fn install(reports: CrashReports) -> Result<()> {
    REPORTS.set(reports).map_err(|_| Error::AlreadyInstalled)?;

    let reporter = thread::Builder::new()
        .name("crash-report".to_owned())
        .spawn(wait_for_crash)
        .map_err(Error::StartThread)?;

    let _ = REPORTER.set(reporter.thread().clone());

    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        if ends_program() {
            let place = panic
                .location()
                .map(|place| format!("{}:{}", place.file(), place.line()));

            *PANIC_PLACE.lock().unwrap_or_else(PoisonError::into_inner) = place;
            report_panic();
        }

        previous(panic);
    }));

    // SAFETY: The handler stays valid for as long as the program runs. Without the system's own
    // message, the user gets to see only one.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        SetUnhandledExceptionFilter(Some(on_exception));
    }

    Ok(())
}

pub(super) fn write_snapshot(kind: &str) -> Result<PathBuf> {
    let reports = REPORTS.get().ok_or(Error::NotInstalled)?;
    dump::write(reports, kind, None)
}

/// Whether a panic on this thread is the end. Where panics unwind, only the main thread takes the
/// program with it.
fn ends_program() -> bool {
    cfg!(panic = "abort") || thread::current().name() == Some("main")
}

// ---- The crashed thread -------------------------------------------------------------------------

unsafe extern "system" fn on_exception(exception: *const EXCEPTION_POINTERS) -> i32 {
    if hand_over(exception) {
        EXECUTE_HANDLER
    } else {
        CONTINUE_SEARCH
    }
}

fn report_panic() {
    let mut context = CONTEXT::default();
    // SAFETY: The context is complete and only written during the call.
    unsafe { RtlCaptureContext(&raw mut context) };

    let mut record = EXCEPTION_RECORD {
        ExceptionCode: PANIC_CODE,
        ..EXCEPTION_RECORD::default()
    };

    let exception = EXCEPTION_POINTERS {
        ExceptionRecord: &raw mut record,
        ContextRecord: &raw mut context,
    };

    hand_over(&raw const exception);
}

/// Gives the exception to the reporter and waits until it is done. Returns `false` for a crash that
/// happens while another one is being reported.
fn hand_over(exception: *const EXCEPTION_POINTERS) -> bool {
    if CRASH.is_taken.swap(true, Ordering::AcqRel) {
        return false;
    }

    // SAFETY: The call takes nothing and cannot fail.
    let thread = unsafe { GetCurrentThreadId() };
    CRASH.thread.store(thread, Ordering::Relaxed);
    CRASH
        .exception
        .store(exception.cast_mut(), Ordering::Release);

    if let Some(reporter) = REPORTER.get() {
        reporter.unpark();
    }

    let deadline = Instant::now() + PATIENCE;
    while !CRASH.is_reported.load(Ordering::Acquire) && Instant::now() < deadline {
        thread::sleep(POLL_INTERVAL);
    }

    true
}

// ---- The reporter -------------------------------------------------------------------------------

/// A crash that waits for its report.
#[derive(Debug, Clone, Copy)]
struct Crash {
    thread: u32,
    exception: *const EXCEPTION_POINTERS,
}

fn wait_for_crash() {
    let exception = loop {
        thread::park();

        let exception = CRASH.exception.load(Ordering::Acquire);
        if !exception.is_null() {
            break exception;
        }
    };

    if let Some(reports) = REPORTS.get() {
        let crash = Crash {
            thread: CRASH.thread.load(Ordering::Relaxed),
            exception,
        };

        report(reports, crash);
    }

    CRASH.is_reported.store(true, Ordering::Release);
}

fn report(reports: &CrashReports, crash: Crash) {
    // SAFETY: The crashed thread waits, so what it points to stays as it is.
    let record = unsafe { *(*crash.exception).ExceptionRecord };

    let panicked_at = PANIC_PLACE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();

    let place = panicked_at.unwrap_or_else(|| dump::place_of(record.ExceptionAddress));

    let error = name_of(record.ExceptionCode);
    let written = dump::write(reports, "crash", Some(crash));

    message::ask_for(error, &place, written.as_deref().ok());

    // The crashed thread may hold on to the log, so this comes last.
    tracing::error!(error, place, ?written, "the program crashed");
}

fn name_of(code: NTSTATUS) -> &'static str {
    match code {
        PANIC_CODE => "Unhandled error",
        EXCEPTION_ACCESS_VIOLATION => "Access violation",
        EXCEPTION_STACK_OVERFLOW => "Stack overflow",
        EXCEPTION_ILLEGAL_INSTRUCTION => "Illegal instruction",
        EXCEPTION_INT_DIVIDE_BY_ZERO => "Integer divide by zero",
        EXCEPTION_ARRAY_BOUNDS_EXCEEDED => "Array bounds exceeded",
        EXCEPTION_DATATYPE_MISALIGNMENT => "Datatype misalignment",
        EXCEPTION_PRIV_INSTRUCTION => "Privileged instruction",
        EXCEPTION_IN_PAGE_ERROR => "In-page I/O error",
        EXCEPTION_BREAKPOINT => "Breakpoint (unhandled)",
        _ => "Unknown exception",
    }
}
