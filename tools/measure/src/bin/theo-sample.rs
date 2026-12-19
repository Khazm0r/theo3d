//! Small, separate parent so the tokenizer and benchmark data cannot raise
//! the child's inherited peak RSS. The parent is outside the timing interval.
use std::io;
use std::process::{Command, Stdio};
use std::time::Instant;
use wait4::Wait4;

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let executable = args
        .next()
        .ok_or_else(|| io::Error::other("expected executable path"))?;
    let mut cmd = Command::new(executable);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null());
    let start = Instant::now();
    let result = cmd.spawn()?.wait4()?;
    let us = start.elapsed().as_micros();
    if !result.status.success() {
        return Err(io::Error::other(format!("child: {}", result.status)));
    }
    println!("{us} {}", result.rusage.maxrss);
    Ok(())
}
