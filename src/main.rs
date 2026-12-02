//! Faithful Rust port of GNU gzip 1.15.
//!
//! This stub handles `--help` and `--version` only. Later commits fill in
//! option parsing and the rest of the tool.

fn program_name() -> String {
    std::env::args()
        .next()
        .unwrap_or_else(|| "gzip".to_string())
}

fn version_text() -> &'static str {
    include_str!("version.txt")
}

fn help_text() -> &'static str {
    include_str!("help.txt")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let prog = program_name();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", help_text());
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        print!("{}", version_text());
        return;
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
}
