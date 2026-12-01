use std::io::{IsTerminal, Write};

use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressMode {
    /// Replace the current terminal line; print a final summary when done.
    Terminal,
    /// Plain log lines suitable for pipes and files, without cursor controls.
    Lines,
}

impl ProgressMode {
    pub fn for_stdout() -> Self {
        if std::io::stdout().is_terminal() {
            Self::Terminal
        } else {
            Self::Lines
        }
    }
}

pub(super) struct Reporter<'a, W: Write> {
    output: &'a mut W,
    mode: ProgressMode,
    silent: bool,
    last: Option<(String, usize)>,
    active: bool,
}

impl<'a, W: Write> Reporter<'a, W> {
    pub(super) fn new(output: &'a mut W, silent: bool, mode: ProgressMode) -> Self {
        Self {
            output,
            mode,
            silent,
            last: None,
            active: false,
        }
    }

    pub(super) fn update(&mut self, message: &str) {
        if self.silent {
            return;
        }
        let columns = if self.mode == ProgressMode::Terminal {
            terminal_columns()
        } else {
            0
        };
        if self
            .last
            .as_ref()
            .is_some_and(|(last, width)| last == message && *width == columns)
        {
            return;
        }
        self.last = Some((message.to_owned(), columns));
        match self.mode {
            ProgressMode::Terminal => {
                let _ = self
                    .output
                    .write_all(render_line(message, columns).as_bytes());
                self.active = true;
            }
            ProgressMode::Lines => {
                let _ = writeln!(self.output, "{}", single_line(message));
            }
        }
        // A carriage return does not flush Rust's line-buffered stdout.
        let _ = self.output.flush();
    }

    pub(super) fn finish(&mut self, message: &str, warnings: &[String]) {
        if self.silent {
            return;
        }
        self.clear();
        if self.mode == ProgressMode::Lines {
            for warning in warnings {
                let _ = writeln!(self.output, "Notice: {}", single_line(warning));
            }
        }
        if warnings.is_empty() {
            let _ = writeln!(self.output, "{}", single_line(message));
        } else {
            let _ = writeln!(
                self.output,
                "{} ({} notices)",
                single_line(message),
                warnings.len()
            );
        }
        let _ = self.output.flush();
    }

    fn clear(&mut self) {
        if self.active {
            let _ = self
                .output
                .write_all(render_line("", terminal_columns()).as_bytes());
            let _ = self.output.flush();
            self.active = false;
        }
    }
}

impl<W: Write> Drop for Reporter<'_, W> {
    fn drop(&mut self) {
        // Errors return to main(), which writes stderr from a clean line.
        self.clear();
    }
}

fn single_line(message: &str) -> String {
    message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn render_line(message: &str, columns: usize) -> String {
    // Reserve the final column to avoid automatic wrapping/scrolling.
    let available = columns.saturating_sub(1);
    let message = single_line(message);
    let line = if message.width() <= available {
        message
    } else if available == 0 {
        String::new()
    } else {
        let mut end = 0;
        for (index, c) in message.char_indices() {
            let next = index + c.len_utf8();
            if message[..next].width() > available - 1 {
                break;
            }
            end = next;
        }
        format!("{}…", &message[..end])
    };
    // Padding clears text left by a longer previous status, without ANSI codes.
    let padding = " ".repeat(available.saturating_sub(line.width()));
    format!("\r{line}{padding}\r")
}

fn terminal_columns() -> usize {
    native_columns()
        .filter(|width| *width > 0)
        .or_else(|| {
            std::env::var("COLUMNS")
                .ok()?
                .parse::<usize>()
                .ok()
                .filter(|width| *width > 0)
        })
        .unwrap_or(80)
}

#[cfg(unix)]
fn native_columns() -> Option<usize> {
    let mut size = std::mem::MaybeUninit::<libc::winsize>::zeroed();
    // SAFETY: TIOCGWINSZ writes a winsize to the valid, correctly sized buffer.
    // Read it only after ioctl reports success.
    unsafe {
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, size.as_mut_ptr()) == 0 {
            Some(usize::from(size.assume_init().ws_col))
        } else {
            None
        }
    }
}

#[cfg(target_os = "windows")]
fn native_columns() -> Option<usize> {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Coord {
        x: i16,
        y: i16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct SmallRect {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct BufferInfo {
        size: Coord,
        cursor: Coord,
        attributes: u16,
        window: SmallRect,
        maximum: Coord,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(kind: u32) -> *mut c_void;
        fn GetConsoleScreenBufferInfo(handle: *mut c_void, info: *mut BufferInfo) -> i32;
    }
    let mut info = BufferInfo::default();
    // SAFETY: The documented STD_OUTPUT_HANDLE constant and repr(C) buffer
    // match Win32's CONSOLE_SCREEN_BUFFER_INFO layout. No handle is owned here.
    unsafe {
        if GetConsoleScreenBufferInfo(GetStdHandle(-11_i32 as u32), &mut info) == 0 {
            return None;
        }
    }
    usize::try_from(i32::from(info.window.right) - i32::from(info.window.left) + 1).ok()
}

#[cfg(not(any(unix, target_os = "windows")))]
fn native_columns() -> Option<usize> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_line_is_bounded_clears_old_text_and_handles_unicode() {
        let first = render_line("a very long page name", 10);
        assert_eq!(first, "\ra very l…\r");
        assert_eq!(render_line("25%", 10), "\r25%      \r");
        assert_eq!(render_line("頁面 Ä", 6), "\r頁面…\r");
        assert_eq!(render_line("Ä\nB\tC\rD\x1b", 20), "\rÄ B C D            \r");
        assert_eq!(render_line("abc", 1), "\r\r");
        assert_eq!(render_line("abc", 0), "\r\r");
        assert_eq!(render_line("", 4), "\r   \r");
        // Combining marks and emoji must not cause a terminal-width overflow.
        for columns in 1..16 {
            let line = render_line("A\u{301} 🎼 頁面 Noten", columns);
            assert!(!line.contains('\n'));
            assert!(line.trim_matches('\r').width() < columns);
        }
    }

    #[test]
    fn live_progress_finishes_once_and_summarizes_notices() {
        let mut output = Vec::new();
        {
            let mut reporter = Reporter::new(&mut output, false, ProgressMode::Terminal);
            reporter.update("Page 1/2: 14%");
            reporter.update("Page 1/2: 14%");
            reporter.update("Page 2/2: 100%");
            reporter.finish(
                "MusicXML exported: score.musicxml",
                &["review notes".into()],
            );
        }
        let text = String::from_utf8(output).unwrap();
        assert_eq!(text.matches("Page 1/2: 14%").count(), 1);
        assert_eq!(text.matches('\n').count(), 1);
        assert!(text.contains('\r'));
        assert!(text.ends_with("MusicXML exported: score.musicxml (1 notices)\n"));
        assert!(!text.contains("review notes"));
    }

    #[test]
    fn logs_have_no_cursor_controls_and_silent_has_no_output() {
        let mut output = Vec::new();
        {
            let mut reporter = Reporter::new(&mut output, false, ProgressMode::Lines);
            reporter.update("14% recognize");
            reporter.update("14% recognize");
            reporter.finish("Done", &["review notes".into()]);
        }
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "14% recognize\nNotice: review notes\nDone (1 notices)\n"
        );
        for mode in [ProgressMode::Terminal, ProgressMode::Lines] {
            let mut output = Vec::new();
            {
                let mut reporter = Reporter::new(&mut output, true, mode);
                reporter.update("14% recognize");
                reporter.finish("Done", &["review notes".into()]);
            }
            assert!(output.is_empty());
        }
    }

    #[test]
    fn unfinished_progress_clears_the_line_for_stderr() {
        let mut output = Vec::new();
        {
            let mut reporter = Reporter::new(&mut output, false, ProgressMode::Terminal);
            reporter.update("Page 1/2: 14%");
        }
        let text = String::from_utf8(output).unwrap();
        assert!(!text.contains('\n'));
        assert!(text.rsplit('\r').nth(1).unwrap().trim().is_empty());
    }
}
