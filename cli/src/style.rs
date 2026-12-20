//! Colors for verdicts and errors: on only when the stream is a terminal, `--color` allows,
//! and `NO_COLOR` does not forbid.

use std::io::IsTerminal;
use std::sync::OnceLock;

use clap::ValueEnum;

/// The `--color` choices.
#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub enum ColorChoice {
    /// Color only on a terminal, and not when `NO_COLOR` is set
    Auto,
    /// Always color
    Always,
    /// Never color
    Never,
}

static CHOICE: OnceLock<ColorChoice> = OnceLock::new();

/// Records the `--color` choice for the rest of the run.
pub fn init(choice: ColorChoice) {
    let _ = CHOICE.set(choice);
}

/// Whether to color, given the choice, `NO_COLOR` (set and not empty) and whether the stream is a
/// terminal.
pub fn enabled(choice: ColorChoice, no_color: bool, is_terminal: bool) -> bool {
    match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => !no_color && is_terminal,
    }
}

fn active(is_terminal: bool) -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    enabled(
        CHOICE.get().copied().unwrap_or(ColorChoice::Auto),
        no_color,
        is_terminal,
    )
}

fn wrap(text: &str, code: &str, on: bool) -> String {
    if on {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

/// `text` in bold green, for stdout.
pub fn good(text: &str) -> String {
    wrap(text, "1;32", active(std::io::stdout().is_terminal()))
}

/// `text` in bold red, for stdout.
pub fn bad(text: &str) -> String {
    wrap(text, "1;31", active(std::io::stdout().is_terminal()))
}

/// `text` in bold yellow, for stdout.
pub fn warn(text: &str) -> String {
    wrap(text, "1;33", active(std::io::stdout().is_terminal()))
}

/// The error line printed on stderr, with a red prefix when stderr is a terminal.
pub fn error_line(message: &str) -> String {
    let prefix = wrap("whlah:", "1;31", active(std::io::stderr().is_terminal()));
    format!("{prefix} {message}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_rules() {
        assert!(enabled(ColorChoice::Auto, false, true));
        assert!(!enabled(ColorChoice::Auto, true, true));
        assert!(!enabled(ColorChoice::Auto, false, false));
        assert!(enabled(ColorChoice::Always, true, false));
        assert!(!enabled(ColorChoice::Never, false, true));
    }

    #[test]
    fn no_escape_code_when_off() {
        assert_eq!(wrap("x", "1;32", false), "x");
        assert_eq!(wrap("x", "1;32", true), "\x1b[1;32mx\x1b[0m");
    }
}
