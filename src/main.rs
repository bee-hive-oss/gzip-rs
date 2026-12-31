//! Faithful Rust port of GNU gzip 1.15.
//!
//! This stub handles `--help` and `--version` only. Later commits fill in
//! option parsing and the rest of the tool.

fn program_name() -> String {
    std::env::args_os().next().map_or_else(
        || "gzip".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn version_text() -> &'static str {
    include_str!("version.txt")
}

fn help_text() -> &'static str {
    include_str!("help.txt")
}

/// True when one of the names is given before a `--`. After it every argument is a file name.
fn given(args: &[String], names: [&str; 2]) -> bool {
    args.iter().take_while(|a| *a != "--").any(|a| names.contains(&a.as_str()))
}

/// Print a text and return the exit status. `print!` would panic on a full
/// device or a closed pipe.
fn print_text(mut out: impl std::io::Write, text: &str) -> i32 {
    if let Err(err) = out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        let reason = err.to_string();
        let reason = reason.split(" (os error").next().unwrap_or_default();
        eprintln!("gzip: stdout: {reason}");
        return 1;
    }
    0
}

/// Exit status after stopping on SIGTERM: 128 + 15.
const SIGTERM_EXIT_STATUS: i32 = 143;

/// Pending compressed bytes are written out once they reach this size.
const OUTPUT_FLUSH_THRESHOLD: usize = 8 * 1024;

/// Cooperative stand-in for a delivered SIGTERM.
///
/// Installing a real signal handler needs `unsafe` or a crate that is not in
/// this manifest, and this ticket allows only `src/main.rs`. Compression checks
/// this flag between input chunks, which is the safe-point equivalent the
/// ticket allows.
#[derive(Debug, Default)]
struct StopFlag {
    requested: bool,
}

impl StopFlag {
    fn request_sigterm(&mut self) {
        self.requested = true;
    }

    fn sigterm_requested(&self) -> bool {
        self.requested
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputTarget {
    Stdout,
    /// Output file that replaces the original input file.
    ReplaceInPlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SigtermFinish {
    exit_status: i32,
    output: Vec<u8>,
    removed_output: bool,
    flush_attempted: bool,
}

/// Buffered gzip output. Compressed bytes stay pending until a flush.
struct GzipOutput {
    pending: Vec<u8>,
    committed: Vec<u8>,
    crc: u32,
    isize: u32,
    header_written: bool,
    target: OutputTarget,
    finalized: bool,
}

impl GzipOutput {
    fn new(target: OutputTarget) -> Self {
        Self {
            pending: Vec::new(),
            committed: Vec::new(),
            crc: 0xffff_ffff,
            isize: 0,
            header_written: false,
            target,
            finalized: false,
        }
    }

    fn write_header(&mut self) {
        if self.header_written {
            return;
        }
        self.pending
            .extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0xff]);
        self.header_written = true;
    }

    fn accept(&mut self, input: &[u8]) {
        self.write_header();
        let mut offset = 0;
        if input.is_empty() {
            return;
        }
        while offset < input.len() {
            let end = (offset + 65535).min(input.len());
            self.push_stored_block(&input[offset..end], false);
            offset = end;
            // Flush block by block, or `pending` holds a second copy of the output.
            if self.pending.len() >= OUTPUT_FLUSH_THRESHOLD {
                self.flush_pending();
            }
        }
        self.crc = crc32_update(self.crc, input);
        self.isize = self.isize.wrapping_add(input.len() as u32);
    }

    fn push_stored_block(&mut self, chunk: &[u8], last: bool) {
        let len = chunk.len() as u16;
        self.pending.push(u8::from(last));
        self.pending.extend_from_slice(&len.to_le_bytes());
        self.pending.extend_from_slice(&(!len).to_le_bytes());
        self.pending.extend_from_slice(chunk);
    }

    fn flush_pending(&mut self) {
        self.committed.extend_from_slice(&self.pending);
        self.pending.clear();
    }

    fn finalize(&mut self) {
        if self.finalized {
            return;
        }
        self.write_header();
        self.push_stored_block(&[], true);
        let crc = !self.crc;
        self.pending.extend_from_slice(&crc.to_le_bytes());
        self.pending.extend_from_slice(&self.isize.to_le_bytes());
        self.finalized = true;
    }

    fn finish_normally(&mut self) {
        self.finalize();
        self.flush_pending();
    }

    /// Flush already-buffered output on SIGTERM, then return a SIGTERM status.
    ///
    /// Replace-in-place choice: finalize the accepted input into a complete
    /// gzip member and flush it, so the replacement stays consistent. If that
    /// cannot be done, still attempt the flush first, and only then discard
    /// the replacement output.
    fn finish_on_sigterm(&mut self, can_finalize: bool) -> SigtermFinish {
        if can_finalize {
            self.finalize();
        }
        self.flush_pending();
        let flush_attempted = true;
        let mut removed_output = false;
        if self.target == OutputTarget::ReplaceInPlace && !self.finalized {
            self.committed.clear();
            removed_output = true;
        }
        SigtermFinish {
            exit_status: SIGTERM_EXIT_STATUS,
            output: self.committed.clone(),
            removed_output,
            flush_attempted,
        }
    }
}

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    crc
}

/// Compress `input` to a gzip member, stopping early if SIGTERM was requested.
///
/// Returns the bytes that were flushed and the exit status.
fn compress_with_stop(
    chunks: &[&[u8]],
    stop_after_chunks: Option<usize>,
    target: OutputTarget,
) -> SigtermFinish {
    let mut out = GzipOutput::new(target);
    let mut stop = StopFlag::default();
    for (index, chunk) in chunks.iter().enumerate() {
        out.accept(chunk);
        if stop_after_chunks == Some(index + 1) {
            stop.request_sigterm();
        }
        if stop.sigterm_requested() {
            return out.finish_on_sigterm(true);
        }
    }
    out.finish_normally();
    SigtermFinish {
        exit_status: 0,
        output: std::mem::take(&mut out.committed),
        removed_output: false,
        flush_attempted: true,
    }
}

fn compress_stdin_to_stdout() -> i32 {
    use std::io::{IsTerminal, Read, Write};
    if std::io::stdout().is_terminal() {
        eprintln!(
            "gzip: compressed data not written to a terminal. Use -f to force compression.\n\
             For help, type: gzip -h"
        );
        return 1;
    }
    let mut input = Vec::new();
    if let Err(err) = std::io::stdin().read_to_end(&mut input) {
        let reason = err.to_string();
        let reason = reason.split(" (os error").next().unwrap_or_default();
        eprintln!("\ngzip: stdin: {reason}");
        return 1;
    }
    let finished = compress_with_stop(&[input.as_slice()], None, OutputTarget::Stdout);
    // Without the flush, an error while writing the last bytes would get lost.
    let mut stdout = std::io::stdout();
    if let Err(err) = stdout.write_all(&finished.output).and_then(|()| stdout.flush()) {
        let reason = err.to_string();
        let reason = reason.split(" (os error").next().unwrap_or_default();
        eprintln!("\ngzip: stdout: {reason}");
        return 1;
    }
    finished.exit_status
}

/// True for `gzip -c` alone. File operands are not supported yet. Ignoring them
/// would compress stdin instead and report success.
fn wants_stdin_to_stdout(args: &[String]) -> bool {
    args.len() > 1 && args.iter().skip(1).all(|arg| arg == "-c")
}

fn main() {
    // Arguments are only compared with option names, so replaced bytes are harmless.
    let args: Vec<String> = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let prog = program_name();
    if given(&args, ["--help", "-h"]) {
        std::process::exit(print_text(std::io::stdout(), help_text()));
    }
    if given(&args, ["--version", "-V"]) {
        std::process::exit(print_text(std::io::stdout(), version_text()));
    }
    if wants_stdin_to_stdout(&args) {
        std::process::exit(compress_stdin_to_stdout());
    }

    // Not yet a full implementation. Exit 2 so the official suite records a
    // failure rather than a false pass.
    let name = std::path::Path::new(&prog)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("gzip");
    if args.len() > 1 {
        eprintln!("{name}: Try '{name} --help' for more information.");
        std::process::exit(2);
    }
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inflate_stored_gzip(data: &[u8]) -> Option<Vec<u8>> {
        if data.len() < 18 || data[0] != 0x1f || data[1] != 0x8b || data[2] != 8 {
            return None;
        }
        let mut pos = 10;
        let mut out = Vec::new();
        loop {
            if pos >= data.len() {
                return None;
            }
            let header = data[pos];
            pos += 1;
            let last = header & 1 == 1;
            let btype = (header >> 1) & 0b11;
            if btype != 0 {
                return None;
            }
            if pos + 4 > data.len() {
                return None;
            }
            let len = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
            pos += 4;
            if pos + len > data.len() {
                return None;
            }
            out.extend_from_slice(&data[pos..pos + len]);
            pos += len;
            if last {
                break;
            }
        }
        Some(out)
    }

    #[test]
    fn version_matches_gzip_1_15() {
        let text = version_text();
        assert!(text.contains("gzip 1.15"));
        assert!(text.contains("Jean-loup Gailly"));
    }

    #[test]
    fn help_lists_expected_flags_and_bug_address() {
        let body = help_text();
        assert!(body.contains("--decompress"));
        assert!(body.contains("bug-gzip@gnu.org"));
    }

    #[test]
    fn options_end_at_two_dashes() {
        let help = |line: &str| {
            let args: Vec<String> = line.split(' ').map(str::to_string).collect();
            given(&args, ["--help", "-h"])
        };
        assert!(help("x -c --help"));
        assert!(!help("x -c -- --help"));
    }

    #[test]
    fn a_failed_write_is_an_exit_status() {
        assert_eq!(print_text(Vec::new(), "text"), 0);
        // A slice that is too short stands for a full device.
        assert_eq!(print_text([0u8; 2].as_mut_slice(), "text"), 1);
    }

    #[test]
    fn sigterm_flushes_buffered_output_instead_of_dropping_it() {
        let mut out = GzipOutput::new(OutputTarget::Stdout);
        out.accept(b"hello ");
        out.accept(b"world");
        assert!(
            !out.pending.is_empty(),
            "compressed bytes should still be buffered"
        );
        assert!(
            out.committed.is_empty(),
            "nothing should have been flushed yet"
        );
        let finished = out.finish_on_sigterm(true);
        assert_eq!(finished.exit_status, SIGTERM_EXIT_STATUS);
        assert!(finished.flush_attempted);
        assert!(!finished.removed_output);
        assert!(out.pending.is_empty());
        let plain = inflate_stored_gzip(&finished.output).expect("flushed gzip member");
        assert_eq!(plain, b"hello world");
    }

    #[test]
    fn a_large_input_does_not_pile_up_in_the_buffer() {
        let input = vec![7; 1_000_000];
        let mut out = GzipOutput::new(OutputTarget::Stdout);
        out.accept(&input);
        assert!(out.pending.capacity() < 200_000, "{}", out.pending.capacity());
        out.finish_normally();
        assert_eq!(inflate_stored_gzip(&out.committed).unwrap(), input);
    }

    #[test]
    fn sigterm_stop_path_keeps_bytes_accepted_before_the_stop() {
        let finished =
            compress_with_stop(&[b"hello ", b"world", b"!"], Some(2), OutputTarget::Stdout);
        assert_eq!(finished.exit_status, SIGTERM_EXIT_STATUS);
        let plain = inflate_stored_gzip(&finished.output).expect("flushed gzip member");
        assert_eq!(plain, b"hello world");
    }

    #[test]
    fn replace_in_place_removes_output_only_after_flush_attempt() {
        let mut out = GzipOutput::new(OutputTarget::ReplaceInPlace);
        out.accept(b"partial");
        assert!(!out.pending.is_empty());
        let finished = out.finish_on_sigterm(false);
        assert!(finished.flush_attempted);
        assert!(finished.removed_output);
        assert!(finished.output.is_empty());
        assert_eq!(finished.exit_status, SIGTERM_EXIT_STATUS);
    }

    #[test]
    fn file_operands_are_not_ignored() {
        let wants = |line: &str| {
            let args: Vec<String> = line.split(' ').map(str::to_string).collect();
            wants_stdin_to_stdout(&args)
        };
        assert!(wants("gzip -c"));
        assert!(!wants("gzip"));
        assert!(!wants("gzip -c file"));
        assert!(!wants("gzip file -c"));
        assert!(!wants("gzip -c -k"));
    }

    #[test]
    fn stored_gzip_roundtrip_matches_input() {
        let finished = compress_with_stop(&[b"hello gzip\n"], None, OutputTarget::Stdout);
        assert_eq!(finished.exit_status, 0);
        let plain = inflate_stored_gzip(&finished.output).expect("gzip member");
        assert_eq!(plain, b"hello gzip\n");
    }
}
