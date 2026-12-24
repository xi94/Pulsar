//! Crashes on purpose, to see what the user gets to see: `cargo run --example crash -- panic`.
//!
//! The other ways to go are `fault`, `overflow` and `hang`.

#![expect(unsafe_code, reason = "a real fault takes some")]
#![expect(clippy::print_stdout, reason = "the example is started from a console")]

use std::env;

use crash_report::CrashReports;

const PROGRAM: &str = "Crash example";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> crash_report::Result<()> {
    if crash_report::show_message_if_asked(PROGRAM, VERSION) {
        return Ok(());
    }

    let folder = env::temp_dir().join("crash-example");
    println!("reports go to {}", folder.display());

    CrashReports {
        program: PROGRAM,
        version: VERSION,
        folder,
    }
    .install()?;

    match env::args().nth(1).as_deref() {
        Some("fault") => {
            // SAFETY: There is none. That is the point.
            unsafe { std::ptr::null_mut::<u32>().write_volatile(1) };
        }
        Some("overflow") => println!("{}", overflow(1)),
        Some("hang") => println!("{}", crash_report::write_snapshot("hang")?.display()),
        _ => panic!("as asked"),
    }

    Ok(())
}

#[expect(unconditional_recursion, reason = "it ends when the stack is full")]
fn overflow(depth: u64) -> u64 {
    std::hint::black_box([depth; 64])[0] + overflow(depth + 1)
}
