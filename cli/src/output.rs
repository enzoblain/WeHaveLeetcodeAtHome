//! The one way every command writes to standard output.
//!
//! `println!` panics when the reader has gone (`whlah stats | head -1`), so commands
//! write through here: a closed pipe ends quietly and the command keeps its normal exit code.

use std::io::{self, Write};

/// Writes `text` to `out` and flushes; a closed pipe is not an error, any other failure is.
pub fn write_text(out: &mut impl Write, text: &str) -> Result<(), String> {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            Err(format!("cannot write to the output: {e}"))
        }
        _ => Ok(()),
    }
}

/// Writes `text` to standard output through [`write_text`].
pub fn print(text: &str) -> Result<(), String> {
    write_text(&mut io::stdout().lock(), text)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A writer whose reader has gone: every write and flush fails with a broken pipe.
    pub struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    struct Full;

    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::StorageFull.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn text_is_written_unchanged() {
        let mut out = Vec::new();
        write_text(&mut out, "a\nb\n").unwrap();
        assert_eq!(out, b"a\nb\n");
    }

    #[test]
    fn a_closed_pipe_is_not_an_error() {
        assert!(write_text(&mut ClosedPipe, "text").is_ok());
    }

    #[test]
    fn another_failure_is_an_error() {
        assert!(write_text(&mut Full, "text").is_err());
    }
}
