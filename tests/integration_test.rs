use pretty_assertions::assert_eq;
use std::os::unix::process::CommandExt;
use std::process::Command;

fn dircolors(args: &[&str]) -> (i32, Vec<u8>, Vec<u8>) {
    dircolors_env(args, &[])
}

fn dircolors_env(args: &[&str], envs: &[(&str, &str)]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_dircolors"));
    c.arg0("dircolors").args(args);
    // deterministic environment for SHELL guessing
    c.env("SHELL", "/bin/bash");
    c.env("TERM", "xterm-256color");
    c.env_remove("COLORTERM");
    for (k, v) in envs {
        c.env(k, v);
    }
    let out = c.output().expect("spawn dircolors");
    (out.status.code().unwrap_or(-1), out.stdout, out.stderr)
}

fn txt(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn help_and_version() {
    let (rc, out, err) = dircolors(&["--help"]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let s = txt(&out);
    assert!(s.starts_with("Usage: dircolors [OPTION]... [FILE]"));
    assert!(s.contains("--print-ls-colors"));
    assert!(s.contains("info '(coreutils) dircolors invocation'"));

    let (rc, out, err) = dircolors(&["--version"]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert!(txt(&out).starts_with("dircolors (GNU coreutils) 9.4"));
    assert!(txt(&out).contains("Written by H. Peter Anvin."));
}

#[test]
fn bourne_shell_default_output() {
    let (rc, out, err) = dircolors(&[]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let s = txt(&out);
    assert!(s.starts_with("LS_COLORS='rs=0:di=01;34:ln=01;36:"));
    assert!(s.ends_with("';\nexport LS_COLORS\n"));
    assert!(s.contains("*.tar=01;31"));
}

#[test]
fn csh_output() {
    let (rc, out, _) = dircolors(&["-c"]);
    assert_eq!(rc, 0);
    assert!(txt(&out).starts_with("setenv LS_COLORS 'rs=0:"));
    assert!(txt(&out).ends_with("'\n"));

    // SHELL=tcsh with no flags also selects csh syntax
    let (rc, out, _) = dircolors_env(&[], &[("SHELL", "/bin/tcsh")]);
    assert_eq!(rc, 0);
    assert!(txt(&out).starts_with("setenv LS_COLORS '"));
}

#[test]
fn shell_guessing_and_errors() {
    // no SHELL and no shell option → exit 1 diagnostic
    let mut c = Command::new(env!("CARGO_BIN_EXE_dircolors"));
    c.arg0("dircolors").env_remove("SHELL");
    let out = c.output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        txt(&out.stderr),
        "dircolors: no SHELL environment variable, and no shell type option given\n"
    );

    // empty SHELL is treated as unset
    let (rc, _, err) = dircolors_env(&[], &[("SHELL", "")]);
    assert_eq!(rc, 1);
    assert!(txt(&err).contains("no SHELL environment variable"));
}

#[test]
fn mutual_exclusion_errors() {
    let (rc, _, err) = dircolors(&["-p", "-b"]);
    assert_eq!(rc, 1);
    let s = txt(&err);
    assert!(s.contains("mutually exclusive"), "{}", s);
    assert!(s.contains("Try 'dircolors --help'"));

    let (rc, _, err) = dircolors(&["-p", "--print-ls-colors"]);
    assert_eq!(rc, 1);
    assert!(txt(&err).contains("options --print-database and --print-ls-colors"));

    // --print-ls-colors is not a shell-syntax option → allowed with -b?
    // GNU: print_ls_colors && syntax set → also mutually exclusive
    let (rc, _, err) = dircolors(&["--print-ls-colors", "-c"]);
    assert_eq!(rc, 1);
    assert!(txt(&err).contains("mutually exclusive"));
}

#[test]
fn operand_rules() {
    // one operand OK
    let (rc, _, _) = dircolors(&["-b", "/dev/null"]);
    assert_eq!(rc, 0);
    // two operands → extra operand error quoting argv[1]
    let (rc, _, err) = dircolors(&["-b", "a", "b"]);
    assert_eq!(rc, 1);
    assert!(txt(&err).contains("extra operand"), "{}", txt(&err));
    // -p with any operand → error + extra hint
    let (rc, _, err) = dircolors(&["-p", "a"]);
    assert_eq!(rc, 1);
    let s = txt(&err);
    assert!(s.contains("extra operand"), "{}", s);
    assert!(s.contains("file operands cannot be combined with --print-database (-p)"));
    // --print-ls-colors accepts one file operand
    let (rc, out, _) = dircolors(&["--print-ls-colors", "/dev/null"]);
    assert_eq!(rc, 0);
    assert_eq!(out, b"");
}

#[test]
fn print_database() {
    let (rc, out, err) = dircolors(&["-p"]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let s = txt(&out);
    assert!(s.contains("COLORTERM ?*"));
    assert!(s.contains("TERM Eterm"));
    assert!(s.contains(".tar 01;31"));
    assert!(s.ends_with('\n'));
}

#[test]
fn file_database_and_term_filtering() {
    let dir = std::env::temp_dir();
    let db = dir.join("dc_test_db.txt");
    std::fs::write(
        &db,
        b"# comment\nTERM xterm\nDIR 01;34\n.tar 01;31\nTERM nomatch\nDIR 99;99\n",
    )
    .unwrap();
    let path = db.to_str().unwrap();

    // TERM=xterm-256color does not match 'xterm' → DIR 99;99 skipped;
    // actually 'TERM xterm' pattern vs 'xterm-256color' → no match →
    // only global entries apply.
    let (rc, out, err) = dircolors(&["-b", path]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let s = txt(&out);
    // 'TERM xterm' doesn't match 'xterm-256color', 'TERM nomatch' no
    assert!(!s.contains("99;99"));

    // TERM=xterm matches first block; 'TERM nomatch' block excluded
    let (rc, out, _) = dircolors_env(&["-b", path], &[("TERM", "xterm")]);
    assert_eq!(rc, 0);
    assert!(txt(&out).contains("di=01;34"));
    assert!(!txt(&out).contains("99;99"));

    std::fs::remove_file(&db).ok();
}

#[test]
fn file_errors() {
    let (rc, _, err) = dircolors(&["-b", "/nonexistent/xyz"]);
    assert_eq!(rc, 1);
    let s = txt(&err);
    assert!(
        s.contains("dircolors: /nonexistent/xyz: No such file or directory"),
        "{}",
        s
    );

    // directory → read error diagnostic (freopen succeeds, getline fails)
    let (rc, _, err) = dircolors(&["-b", "/tmp"]);
    assert_eq!(rc, 1);
    assert!(
        txt(&err).contains(": read error: Is a directory"),
        "{}",
        txt(&err)
    );
}

#[test]
fn unrecognized_keyword_and_missing_token() {
    let dir = std::env::temp_dir();
    let db = dir.join("dc_test_bad.txt");
    std::fs::write(&db, b"TERM xterm\nBOGUSKEY 01;31\nDIR\n.lnk 01;36\n").unwrap();
    let path = db.to_str().unwrap();
    let (rc, out, err) = dircolors_env(&["-b", path], &[("TERM", "xterm")]);
    assert_eq!(rc, 1);
    let s = txt(&err);
    assert!(s.contains("unrecognized keyword BOGUSKEY"), "{}", s);
    assert!(s.contains("invalid line;  missing second token"), "{}", s);
    // GNU: ok=false suppresses all LS_COLORS output
    assert_eq!(out, b"");
    std::fs::remove_file(&db).ok();
}

#[test]
fn print_ls_colors_escapes() {
    let (rc, out, err) = dircolors(&["--print-ls-colors"]);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    // raw ESC[ ... m sequences, tab-separated, no shell wrapper
    assert!(out.starts_with(b"\x1B["), "{:?}", &out[..20]);
    assert!(out.windows(2).any(|w| w == b"\x1B["));
    assert!(!txt(&out).contains("LS_COLORS='"));
}

#[test]
fn quoting_edge_cases() {
    // args containing shell-special chars get backslash-escaped
    let dir = std::env::temp_dir();
    let db = dir.join("dc_test_q.txt");
    std::fs::write(&db, b".foo 01';34\n.bar 01\\;35\n.baz a:b=c\n").unwrap();
    let path = db.to_str().unwrap();
    let (rc, out, _) = dircolors(&["-b", path]);
    assert_eq!(rc, 0);
    let s = txt(&out);
    assert!(s.contains("*.foo="), "{}", s);
    std::fs::remove_file(&db).ok();
}

#[test]
fn option_permutations() {
    // getopt permutation: options after operands still parsed
    let (rc, out, _) = dircolors(&["-p", "--help"]);
    assert_eq!(rc, 0);
    assert!(txt(&out).contains("Usage:"));

    // -p permutes before the operand → operand becomes extra → error
    let (rc, _, err) = dircolors(&["somedir", "-p"]);
    assert_eq!(rc, 1);
    assert!(txt(&err).contains("extra operand"));
}
