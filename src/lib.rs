//! Faithful port of GNU coreutils dircolors(1): dircolors.c —
//! getopt_long("bcp") + longopts, SHELL-syntax guessing, TERM/COLORTERM
//! fnmatch state machine, LS_COLORS database parsing/quoting.
#![allow(missing_docs)]
// SAFETY: unsafe is confined to libc FFI (locale/errno/fs ops),
// matching the established SigmaOS port pattern.
#![allow(unsafe_code)]

use std::sync::OnceLock;

// ------------------------------------------------------------------
// Locale detection (gnulib gettext_quote / MB_CUR_MAX)
// ------------------------------------------------------------------

/// Whether the locale codeset is UTF-8 (single-byte locales get ''
/// quotes and per-byte isprint checks, like MB_CUR_MAX == 1).
pub fn is_utf8_locale() -> bool {
    static UTF8: OnceLock<bool> = OnceLock::new();
    *UTF8.get_or_init(|| {
        // SAFETY: one-time locale probe at first use.
        unsafe {
            libc::setlocale(libc::LC_ALL, c"".as_ptr());
            let cs = libc::nl_langinfo(libc::CODESET);
            if cs.is_null() {
                return false;
            }
            let v = std::ffi::CStr::from_ptr(cs).to_string_lossy();
            let u = v.to_ascii_uppercase();
            u.contains("UTF-8") || u.contains("UTF8")
        }
    })
}

fn unibyte_locale() -> bool {
    !is_utf8_locale()
}

// ------------------------------------------------------------------
// quotearg: faithful port of quotearg_buffer_restyled for the styles
// pathchk needs (shell_escape+colon, shell_escape_always, locale).
// ------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum QStyle {
    /// Resolved shell_always_quoting_style (all shell styles resolve
    /// to this inside quotearg_buffer_restyled).
    ShellAlways,
    /// c_quoting_style (single-quote restyle).
    CQuote,
    /// locale_quoting_style.
    Locale,
}

struct QState {
    out: Vec<u8>,
    elide: bool,
    style: QStyle,
    escaping: bool,
    pending_shell_escape_end: bool,
    encountered_single_quote: bool,
    all_compat: bool,
    unibyte: bool,
    qtt_colon: bool,
}

impl QState {
    #[inline]
    fn store(&mut self, c: u8) {
        self.out.push(c);
    }

    /// START_ESC — Err means C `goto force_outer_quoting_style`.
    fn start_esc(&mut self) -> Result<(), ()> {
        if self.elide {
            return Err(());
        }
        self.escaping = true;
        if self.style == QStyle::ShellAlways && !self.pending_shell_escape_end {
            self.store(b'\'');
            self.store(b'$');
            self.store(b'\'');
            self.pending_shell_escape_end = true;
        }
        self.store(b'\\');
        Ok(())
    }

    /// END_ESC — runs before every store_c.
    fn end_esc(&mut self) {
        if self.pending_shell_escape_end && !self.escaping {
            self.store(b'\'');
            self.store(b'\'');
            self.pending_shell_escape_end = false;
        }
    }
}

/// UTF-8 quote marks for locale_quoting_style (gettext_quote fallback).
fn locale_quotes() -> (&'static [u8], &'static [u8]) {
    if is_utf8_locale() {
        ("\u{2018}".as_bytes(), "\u{2019}".as_bytes())
    } else {
        (b"'", b"'")
    }
}

/// scan one char / multibyte sequence: (length, printable)
fn scan_mb(arg: &[u8], i: usize, unibyte: bool) -> (usize, bool) {
    if unibyte {
        let c = arg[i];
        return (1, (0x20..=0x7e).contains(&c));
    }
    let rest = &arg[i..];
    match std::str::from_utf8(rest) {
        Ok(s) => {
            let ch = s.chars().next().unwrap();
            (ch.len_utf8(), is_c32print(ch))
        }
        Err(e) => {
            let v = e.valid_up_to();
            if v > 0 {
                let ch = std::str::from_utf8(&rest[..v])
                    .unwrap()
                    .chars()
                    .next()
                    .unwrap();
                (ch.len_utf8(), is_c32print(ch))
            } else {
                (1, false)
            }
        }
    }
}

extern "C" {
    /// POSIX iswprint(3); wint_t is u32 on Linux.
    fn iswprint(wc: u32) -> i32;
}

/// gnulib c32isprint on glibc/Linux resolves to the system iswprint(3)
/// under the (already set) locale.
fn is_c32print(ch: char) -> bool {
    // SAFETY: iswprint is always safe to call; the locale was set by
    // is_utf8_locale() before any multibyte scan.
    unsafe { iswprint(ch as u32) != 0 }
}

/// Result of one quotearg_buffer_restyled pass: output bytes plus the
/// state variables that persist across C's `goto process_input`
/// re-run (pending_shell_escape_end, encountered_single_quote,
/// all_c_and_shell_quote_compat are declared before the label in
/// coreutils 9.4's quotearg.c and therefore carry over).
#[derive(Default)]
pub struct QResult {
    out: Vec<u8>,
    pending_end: bool,
    all_compat: bool,
    encountered_sq: bool,
}

/// One pass of quotearg_buffer_restyled.
/// `pending0` seeds pending_shell_escape_end (nonzero only on the
/// C-faithful re-run after the single-quote scan pass).
/// Err(()) == C `goto force_outer_quoting_style`.
fn quotearg_pass(
    arg: &[u8],
    elide: bool,
    style: QStyle,
    qtt_colon: bool,
    pending0: bool,
) -> Result<QResult, ()> {
    let n = arg.len();
    let (left_quote, right_quote) = if style == QStyle::Locale {
        locale_quotes()
    } else {
        (&b"'"[..], &b"'"[..])
    };
    // quote_string: c/shell styles use "'" (shell) or "\"" (c);
    // locale uses right_quote.
    let quote_string: &[u8] = match style {
        QStyle::CQuote => b"\"",
        QStyle::Locale => right_quote,
        _ => b"'",
    };
    // is_shell: C `quoting_style == shell_always_quoting_style` after
    // style resolution — true for both ShellAlways and CQuote? No:
    // CQuote is the literal c_quoting_style, not shell_always.
    let is_shell = style == QStyle::ShellAlways;

    let mut q = QState {
        out: Vec::new(),
        elide,
        style,
        escaping: false,
        pending_shell_escape_end: pending0,
        encountered_single_quote: false,
        all_compat: true,
        unibyte: unibyte_locale(),
        qtt_colon,
    };

    // ---- style-resolution switch ----
    match style {
        QStyle::CQuote => {
            if !elide {
                q.store(b'"');
            }
        }
        QStyle::Locale => {
            if !elide {
                for &b in left_quote {
                    q.store(b);
                }
            }
        }
        QStyle::ShellAlways => {
            if !elide {
                q.store(b'\'');
            }
        }
    }

    let mut i = 0usize;
    while i < n {
        q.escaping = false;
        let mut is_right_quote = false;
        // backslash_escapes && style != shell_always && quote_string_len
        // && memeq(arg+i, quote_string)
        if style != QStyle::ShellAlways
            && !quote_string.is_empty()
            && arg[i..].starts_with(quote_string)
        {
            if elide {
                return Err(());
            }
            is_right_quote = true;
        }

        let c = arg[i];
        let mut compat = false;
        let mut esc: Option<u8> = None;
        let mut mb: Option<(usize, bool)> = None;
        let mut pre: Option<&'static [u8]> = None;

        match c {
            0 => {
                q.start_esc()?;
                if style != QStyle::ShellAlways && i + 1 < n && arg[i + 1].is_ascii_digit() {
                    q.store(b'0');
                    q.store(b'0');
                }
                // c = '0' → store_c stores '0' after the escape prefix
                q.end_esc();
                q.store(b'0');
                if !compat {
                    q.all_compat = false;
                }
                i += 1;
                continue;
            }
            b'?' => {
                // trigraph split only for c_quoting_style with
                // QA_SPLIT_TRIGRAPHS — never set for our callers.
                if is_shell && elide {
                    return Err(());
                }
            }
            0x07 => esc = Some(b'a'),
            0x08 => esc = Some(b'b'),
            0x0c => esc = Some(b'f'),
            b'\n' => {
                if is_shell && elide {
                    return Err(());
                }
                esc = Some(b'n');
            }
            b'\r' => {
                if is_shell && elide {
                    return Err(());
                }
                esc = Some(b'r');
            }
            b'\t' => {
                if is_shell && elide {
                    return Err(());
                }
                esc = Some(b't');
            }
            0x0b => esc = Some(b'v'),
            b'\\' => {
                if is_shell {
                    if elide {
                        return Err(());
                    }
                    // goto store_c: raw backslash
                } else {
                    esc = Some(b'\\');
                }
            }
            b'{' | b'}' => {
                if n == 1 {
                    // isolated → falls into #/~ group → i==0 →
                    // space/special group
                    compat = true;
                    if is_shell && elide {
                        return Err(());
                    }
                }
            }
            b'#' | b'~' => {
                if i == 0 {
                    compat = true;
                    if is_shell && elide {
                        return Err(());
                    }
                }
            }
            b' ' => {
                compat = true;
                if is_shell && elide {
                    return Err(());
                }
            }
            b'!' | b'"' | b'$' | b'&' | b'(' | b')' | b'*' | b';' | b'<' | b'=' | b'>' | b'['
            | b'^' | b'`' | b'|' => {
                if is_shell && elide {
                    return Err(());
                }
            }
            b'\'' => {
                q.encountered_single_quote = true;
                compat = true;
                if is_shell {
                    if elide {
                        return Err(());
                    }
                    pre = Some(b"'\\'");
                    q.pending_shell_escape_end = false;
                }
            }
            b'%'
            | b'+'
            | b','
            | b'-'
            | b'.'
            | b'/'
            | b'0'..=b'9'
            | b'A'..=b'Z'
            | b']'
            | b'_'
            | b'a'..=b'z'
            | b':' => {
                compat = true;
            }
            _ => {
                mb = Some(scan_mb(arg, i, q.unibyte));
            }
        }

        if let Some((m, printable)) = mb {
            compat = printable;
            if 1 < m || (!printable) {
                // multibyte sequence or unprintable unibyte char
                let ilim = i + m;
                let mut j = i;
                let mut cc = arg[j];
                loop {
                    if !printable {
                        q.start_esc()?;
                        q.store(b'0' + (cc >> 6));
                        q.store(b'0' + ((cc >> 3) & 7));
                        cc = b'0' + (cc & 7);
                    } else if is_right_quote {
                        q.store(b'\\');
                        is_right_quote = false;
                    }
                    if ilim <= j + 1 {
                        break;
                    }
                    q.end_esc();
                    q.store(cc);
                    j += 1;
                    cc = arg[j];
                }
                q.end_esc();
                q.store(cc);
                if !compat {
                    q.all_compat = false;
                }
                i = j + 1;
                continue;
            }
        }

        // quote_these_too escape: consulted when
        // ((backslash_escapes && style != shell_always) || elide)
        // && quote_these_too && bit(c).  backslash_escapes and
        // quote_string_len are always true for our styles; only ':'
        // is ever flagged.
        if !is_right_quote && (!is_shell || elide) && q.qtt_colon && c == b':' {
            q.start_esc()?;
            q.end_esc();
            q.store(b':');
            if !compat {
                q.all_compat = false;
            }
            i += 1;
            continue;
        }

        if let Some(p) = pre {
            for &b in p {
                q.store(b);
            }
        }
        if esc.is_some() {
            q.start_esc()?;
        }
        q.end_esc();
        q.store(esc.unwrap_or(c));
        if !compat {
            q.all_compat = false;
        }
        i += 1;
    }

    if q.out.is_empty() && is_shell && elide {
        return Err(());
    }

    // closing quote_string
    if !elide {
        for &b in quote_string {
            q.store(b);
        }
    }
    Ok(QResult {
        out: q.out,
        pending_end: q.pending_shell_escape_end,
        all_compat: q.all_compat,
        encountered_sq: q.encountered_single_quote,
    })
}

/// Non-elide shell_always pass with the C-faithful single-quote
/// handling: a scan pass detects whether every character is compatible
/// with both C and shell quoting; if so the result is restyled to
/// c_quoting_style, otherwise the pass re-runs with
/// pending_shell_escape_end carried over from the scan.
fn quotearg_shell_full(arg: &[u8], qtt_colon: bool) -> Vec<u8> {
    let r = quotearg_pass(arg, false, QStyle::ShellAlways, qtt_colon, false).unwrap_or_default();
    if !r.encountered_sq {
        return r.out;
    }
    if r.all_compat {
        return quotearg_pass(arg, false, QStyle::CQuote, qtt_colon, false)
            .map(|x| x.out)
            .unwrap_or_default();
    }
    quotearg_pass(arg, false, QStyle::ShellAlways, qtt_colon, r.pending_end)
        .map(|x| x.out)
        .unwrap_or_default()
}

/// quotef(): shell-escape quoting with ':' in quote_these_too.
/// Used for file-name diagnostics (coreutils quotef).
pub fn quotef(name: &[u8]) -> Vec<u8> {
    match quotearg_pass(name, true, QStyle::ShellAlways, true, false) {
        Ok(v) => v.out,
        Err(()) => quotearg_shell_full(name, false),
    }
}

/// quoteaf(): shell_escape_always_quoting_style — always '…' quoted,
/// restyled to "…" when a single quote is the only problem.
pub fn quoteaf(name: &[u8]) -> Vec<u8> {
    quotearg_shell_full(name, false)
}

/// quote(): locale_quoting_style — always quoted, C-style escapes.
pub fn quote_locale(name: &[u8]) -> Vec<u8> {
    quotearg_pass(name, false, QStyle::Locale, false, false)
        .map(|x| x.out)
        .unwrap_or_default()
}
/// Mirrors gnulib `emit_ancillary_info`: returns true when the
/// effective LC_MESSAGES locale name starts with "en_" (English
/// locales suppress the --help translation-bugs line). Applies
/// `setlocale(LC_ALL, "")` first, like `initialize_main`.
pub fn lc_messages_is_en() -> bool {
    // SAFETY: setlocale with valid category and ""/NULL pointers is
    // always safe; the returned pointer is a static C string.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
        let p = libc::setlocale(libc::LC_MESSAGES, std::ptr::null());
        if p.is_null() {
            return false;
        }
        std::ffi::CStr::from_ptr(p).to_bytes().starts_with(b"en_")
    }
}

use std::ffi::CStr;
#[cfg(unix)]
#[allow(dead_code)]
fn errno() -> i32 {
    // SAFETY: __errno_location is always available on Linux/glibc.
    unsafe { *libc::__errno_location() }
}

/// strerror(3) text for `errno`, matching error(3) output.
pub fn errno_str(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static C string.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

#[allow(dead_code)]
fn c_str(bytes: &[u8]) -> std::ffi::CString {
    std::ffi::CString::new(bytes).expect("argv strings cannot contain NUL")
}

/// Copy a possibly-null C string into owned bytes.
#[allow(dead_code)]
unsafe fn cstr_bytes(p: *const libc::c_char) -> Option<Vec<u8>> {
    if p.is_null() {
        None
    } else {
        Some(CStr::from_ptr(p).to_bytes().to_vec())
    }
}

fn stderr_write(b: &[u8]) {
    // SAFETY: write stderr.
    unsafe {
        libc::write(libc::STDERR_FILENO, b.as_ptr() as *const _, b.len());
    }
}

fn stdout_write(b: &[u8]) {
    // SAFETY: write stdout.
    unsafe {
        libc::write(libc::STDOUT_FILENO, b.as_ptr() as *const _, b.len());
    }
}

// ==================================================================
// getopt_long("bcp") dispatch — dircolors.c main()
// ==================================================================

fn optclass(c: u8) -> u8 {
    // optstring "bcp": all no-argument letters
    match c {
        b'b' | b'c' | b'p' => 2,
        _ => 0,
    }
}

const GETOPT_HELP_CHAR: i32 = -2;
const GETOPT_VERSION_CHAR: i32 = -3;

struct LongOpt {
    name: &'static [u8],
    has_arg: u8, // 0 none, 1 required
    val: i32,
}

const PRINT_LS_COLORS_OPTION: i32 = 128; // CHAR_MAX + 1

const LONGOPTS: &[LongOpt] = &[
    LongOpt {
        name: b"bourne-shell",
        has_arg: 0,
        val: b'b' as i32,
    },
    LongOpt {
        name: b"sh",
        has_arg: 0,
        val: b'b' as i32,
    },
    LongOpt {
        name: b"csh",
        has_arg: 0,
        val: b'c' as i32,
    },
    LongOpt {
        name: b"c-shell",
        has_arg: 0,
        val: b'c' as i32,
    },
    LongOpt {
        name: b"print-database",
        has_arg: 0,
        val: b'p' as i32,
    },
    LongOpt {
        name: b"print-ls-colors",
        has_arg: 0,
        val: PRINT_LS_COLORS_OPTION,
    },
    LongOpt {
        name: b"help",
        has_arg: 0,
        val: GETOPT_HELP_CHAR,
    },
    LongOpt {
        name: b"version",
        has_arg: 0,
        val: GETOPT_VERSION_CHAR,
    },
];

/// One getopt result for kill's dispatch.
#[allow(dead_code)]
struct GOut {
    c: i32,
    /// attached/next-element argument bytes (required-arg opts, and
    /// optional-arg letters when rest-of-element exists)
    optarg: Option<Vec<u8>>,
    /// for optional-arg letters: byte offset in the element where C's
    /// optarg points (None when optarg was NULL → element end)
    optarg_elem_off: Option<usize>,
    /// the whole option element (argv[optind-1] at return time)
    elem: Vec<u8>,
}

enum GStep {
    Opt(GOut),
    Done,
}

/// Faithful port of glibc getopt state. `perm[k]` is the args index
/// sitting at argv position k+1 (argv[0]=prog is implicit).
struct GOpt {
    perm: Vec<usize>,
    argc: usize, // args.len() + 1
    optind: usize,
    first_nonopt: usize,
    last_nonopt: usize,
    /// (perm index, byte pos) of next unconsumed option char
    nextchar: Option<(usize, usize)>,
    posix: bool,
}

impl GOpt {
    fn new(args: &[Vec<u8>], posix: bool) -> Self {
        GOpt {
            perm: (0..args.len()).collect(),
            argc: args.len() + 1,
            optind: 1,
            first_nonopt: 1,
            last_nonopt: 1,
            nextchar: None,
            posix,
        }
    }

    fn elem<'a>(&self, args: &'a [Vec<u8>], argv_idx: usize) -> &'a [u8] {
        &args[self.perm[argv_idx - 1]]
    }

    /// NONOPTION_P: doesn't start with '-' or is exactly "-".
    fn nonoption_p(&self, args: &[Vec<u8>], argv_idx: usize) -> bool {
        let e = self.elem(args, argv_idx);
        e.first() != Some(&b'-') || e.len() == 1
    }

    /// exchange(): swap nonopt block [first_nonopt,last_nonopt) with
    /// processed-option block [last_nonopt,optind), all argv indices.
    fn exchange(&mut self) {
        let (mut bottom, middle, mut top) =
            (self.first_nonopt - 1, self.last_nonopt - 1, self.optind - 1);
        while top > middle && middle > bottom {
            if top - middle > middle - bottom {
                let len = middle - bottom;
                for i in 0..len {
                    self.perm.swap(bottom + i, top - (middle - bottom) + i);
                }
                top -= len;
            } else {
                let len = top - middle;
                for i in 0..len {
                    self.perm.swap(bottom + i, middle + i);
                }
                bottom += len;
            }
        }
        self.first_nonopt += self.optind - self.last_nonopt;
        self.last_nonopt = self.optind;
    }

    /// The advance-to-next-element block of _getopt_internal_r.
    /// Returns: Some(step) when an option result/error/done is ready,
    /// None when nextchar was set for short-option processing.
    fn advance(&mut self, args: &[Vec<u8>], argv0: &[u8]) -> Result<Option<GStep>, ()> {
        if self.last_nonopt > self.optind {
            self.last_nonopt = self.optind;
        }
        if self.first_nonopt > self.optind {
            self.first_nonopt = self.optind;
        }

        if !self.posix {
            // PERMUTE
            if self.first_nonopt != self.last_nonopt && self.last_nonopt != self.optind {
                self.exchange();
            } else if self.last_nonopt != self.optind {
                self.first_nonopt = self.optind;
            }
            while self.optind < self.argc && self.nonoption_p(args, self.optind) {
                self.optind += 1;
            }
            self.last_nonopt = self.optind;
        }

        // "--" ends options
        if self.optind != self.argc && self.elem(args, self.optind) == b"--" {
            self.optind += 1;
            if !self.posix {
                if self.first_nonopt != self.last_nonopt && self.last_nonopt != self.optind {
                    self.exchange();
                } else if self.first_nonopt == self.last_nonopt {
                    self.first_nonopt = self.optind;
                }
                self.last_nonopt = self.argc;
            }
            self.optind = self.argc;
        }

        if self.optind == self.argc {
            if self.first_nonopt != self.last_nonopt {
                self.optind = self.first_nonopt;
            }
            return Ok(Some(GStep::Done));
        }

        if self.nonoption_p(args, self.optind) {
            if self.posix {
                return Ok(Some(GStep::Done));
            }
            // RETURN_IN_ORDER unreachable for this optstring
            return Err(());
        }

        // option element found
        let e = self.elem(args, self.optind);
        if e.len() > 1 && e[1] == b'-' {
            // "--foo" is always a long option ("--" handled above)
            self.nextchar = Some((self.optind - 1, 2));
            return self.process_long(args, argv0).map(Some);
        }
        // short option cluster
        self.nextchar = Some((self.optind - 1, 1));
        Ok(None)
    }

    /// process_long_option: nextchar points at name start (after "--").
    fn process_long(&mut self, args: &[Vec<u8>], argv0: &[u8]) -> Result<GStep, ()> {
        let (pidx, cpos) = self.nextchar.take().unwrap();
        let aidx = self.perm[pidx];
        let elem = args[aidx].clone();
        // nameend: scan from cpos until '=' or end
        let mut nameend = cpos;
        while nameend < elem.len() && elem[nameend] != b'=' {
            nameend += 1;
        }
        let name = &elem[cpos..nameend];
        let namelen = name.len();
        let rest = &elem[cpos..]; // nextchar to NUL for messages

        // exact match
        let mut pfound: Option<&LongOpt> = None;
        for p in LONGOPTS {
            if p.name.len() == namelen && p.name[..namelen] == *name {
                pfound = Some(p);
                break;
            }
        }

        if pfound.is_none() {
            // abbreviations: first nonexact match + differing later ones
            let mut ambig_set = 0u8;
            let mut any_diff = false;
            let mut f: Option<&LongOpt> = None;
            for (idx, p) in LONGOPTS.iter().enumerate() {
                if p.name.len() >= namelen && p.name[..namelen] == *name {
                    match f {
                        None => {
                            f = Some(p);
                            ambig_set |= 1 << idx;
                        }
                        Some(first) if p.has_arg != first.has_arg || p.val != first.val => {
                            ambig_set |= 1 << idx;
                            any_diff = true;
                        }
                        _ => {}
                    }
                }
            }
            if any_diff {
                let mut msg = argv0.to_vec();
                msg.extend_from_slice(b": option '--");
                msg.extend_from_slice(rest);
                msg.extend_from_slice(b"' is ambiguous; possibilities:");
                for (idx, p) in LONGOPTS.iter().enumerate() {
                    if ambig_set & (1 << idx) != 0 {
                        msg.extend_from_slice(b" '--");
                        msg.extend_from_slice(p.name);
                        msg.push(b'\'');
                    }
                }
                msg.push(b'\n');
                stderr_write(&msg);
                self.optind += 1;
                return Err(());
            }
            pfound = f;
        }

        let p = match pfound {
            Some(p) => p,
            None => {
                let mut msg = argv0.to_vec();
                msg.extend_from_slice(b": unrecognized option '--");
                msg.extend_from_slice(rest);
                msg.push(b'\'');
                msg.push(b'\n');
                stderr_write(&msg);
                self.optind += 1;
                return Err(());
            }
        };

        // matched: consume element
        self.optind += 1;

        let optarg: Option<Vec<u8>>;
        if nameend < elem.len() {
            // '=' present
            if p.has_arg == 1 {
                optarg = Some(elem[nameend + 1..].to_vec());
            } else {
                let mut m = argv0.to_vec();
                m.extend_from_slice(b": option '--");
                m.extend_from_slice(p.name);
                m.extend_from_slice(b"' doesn't allow an argument\n");
                stderr_write(&m);
                return Err(());
            }
        } else if p.has_arg == 1 {
            if self.optind < self.argc {
                let naidx = self.perm[self.optind - 1];
                optarg = Some(args[naidx].clone());
                self.optind += 1;
            } else {
                let mut m = argv0.to_vec();
                m.extend_from_slice(b": option '--");
                m.extend_from_slice(p.name);
                m.extend_from_slice(b"' requires an argument\n");
                stderr_write(&m);
                return Err(());
            }
        } else {
            optarg = None;
        }

        Ok(GStep::Opt(GOut {
            c: p.val,
            optarg,
            optarg_elem_off: None,
            elem,
        }))
    }

    /// One _getopt_internal_r step for short options.
    /// nextchar must be set (by advance).
    fn next_short(&mut self, args: &[Vec<u8>], argv0: &[u8]) -> Result<GStep, ()> {
        let (pidx, mut cpos) = self.nextchar.take().unwrap();
        let aidx = self.perm[pidx];
        let elem = args[aidx].clone();
        let c = elem[cpos];
        cpos += 1;
        self.nextchar = if cpos < elem.len() {
            Some((pidx, cpos))
        } else {
            None
        };
        // "Increment optind when we start to process its last character."
        if cpos >= elem.len() {
            self.optind += 1;
        }

        let cls = optclass(c);
        if cls == 0 {
            let mut msg = argv0.to_vec();
            msg.extend_from_slice(b": invalid option -- '");
            msg.push(c);
            msg.push(b'\'');
            msg.push(b'\n');
            stderr_write(&msg);
            return Err(());
        }

        match cls {
            1 => {
                // optional arg (::)
                let (optarg, off) = if cpos < elem.len() {
                    // rest of element is the arg; element consumed
                    self.optind += 1;
                    self.nextchar = None;
                    (Some(elem[cpos..].to_vec()), Some(cpos))
                } else {
                    (None, None)
                };
                Ok(GStep::Opt(GOut {
                    c: c as i32,
                    optarg,
                    optarg_elem_off: off,
                    elem,
                }))
            }
            2 => Ok(GStep::Opt(GOut {
                c: c as i32,
                optarg: None,
                optarg_elem_off: None,
                elem,
            })),
            _ => {
                // required arg (:)
                let optarg = if cpos < elem.len() {
                    self.optind += 1;
                    self.nextchar = None;
                    elem[cpos..].to_vec()
                } else if self.optind < self.argc {
                    let naidx = self.perm[self.optind - 1];
                    let v = args[naidx].clone();
                    self.optind += 1;
                    v
                } else {
                    let mut msg = argv0.to_vec();
                    msg.extend_from_slice(b": option requires an argument -- '");
                    msg.push(c);
                    msg.push(b'\'');
                    msg.push(b'\n');
                    stderr_write(&msg);
                    return Err(());
                };
                Ok(GStep::Opt(GOut {
                    c: c as i32,
                    optarg: Some(optarg),
                    optarg_elem_off: None,
                    elem,
                }))
            }
        }
    }

    /// One full getopt step.
    fn step(&mut self, args: &[Vec<u8>], argv0: &[u8]) -> Result<GStep, ()> {
        if self.nextchar.is_none() {
            if let Some(s) = self.advance(args, argv0)? {
                return Ok(s);
            }
            // nextchar now set → fall through to next_short
        }
        self.next_short(args, argv0)
    }
}

// ==================================================================
// fnmatch.c (glibc/gnulib) — flags == 0 port
// ==================================================================
// Byte-oriented matcher: '?'/'*'/brackets/backslash. TERM/COLORTERM
// values are ASCII in practice; multibyte collation edge cases are
// outside observable scope for this database.

/// Match bracket expression starting at p[i]=='[' against byte c.
/// Returns Some((negated_result, next_pattern_index)) or None when the
/// bracket is malformed (then '[' is a literal).
fn bracket_match(p: &[u8], i: usize, c: u8) -> Option<(bool, usize)> {
    let n = p.len();
    let mut j = i + 1;
    let mut neg = false;
    if j < n && (p[j] == b'!' || p[j] == b'^') {
        neg = true;
        j += 1;
    }
    let mut matched = false;
    let mut first = true;
    // ']' as first char is a literal member
    while j < n {
        if p[j] == b']' && !first {
            return Some((matched != neg, j + 1));
        }
        first = false;
        // fetch one pattern item (with backslash escape)
        let lo = if p[j] == b'\\' && j + 1 < n {
            j += 1;
            p[j]
        } else if p[j] == b'[' && j + 1 < n && p[j + 1] == b':' {
            // [:class:] — find closing ":]"
            let cls_start = j + 2;
            let mut k = cls_start;
            while k + 1 < n && !(p[k] == b':' && p[k + 1] == b']') {
                k += 1;
            }
            if k + 1 >= n {
                // malformed: treat '[' literally
                if p[j] == c {
                    matched = true;
                }
                j += 1;
                continue;
            }
            let cls = &p[cls_start..k];
            let hit = match cls {
                b"alnum" => c.is_ascii_alphanumeric(),
                b"alpha" => c.is_ascii_alphabetic(),
                b"blank" => c == b' ' || c == b'\t',
                b"cntrl" => c.is_ascii_control(),
                b"digit" => c.is_ascii_digit(),
                b"graph" => c.is_ascii_graphic(),
                b"lower" => c.is_ascii_lowercase(),
                b"print" => c.is_ascii_graphic() || c == b' ',
                b"punct" => c.is_ascii_punctuation(),
                b"space" => matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'),
                b"upper" => c.is_ascii_uppercase(),
                b"xdigit" => c.is_ascii_hexdigit(),
                _ => false,
            };
            if hit {
                matched = true;
            }
            j = k + 2;
            continue;
        } else {
            p[j]
        };
        let lo_j = j;
        j += 1;
        // range?  lo '-' hi  (and hi not ']')
        if j + 1 < n && p[j] == b'-' && p[j + 1] != b']' {
            j += 1;
            let hi = if p[j] == b'\\' && j + 1 < n {
                j += 1;
                p[j]
            } else {
                p[j]
            };
            j += 1;
            if lo <= c && c <= hi {
                matched = true;
            }
            let _ = lo_j;
        } else if lo == c {
            matched = true;
        }
    }
    None // no closing ']'
}

/// glibc fnmatch(pattern, string, 0).
fn fnmatch(p: &[u8], s: &[u8]) -> bool {
    let (mut px, mut sx) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None; // (pattern idx after '*', string idx)
    while sx < s.len() {
        if px < p.len() {
            let pc = p[px];
            if pc == b'*' {
                star = Some((px + 1, sx));
                px += 1;
                continue;
            }
            if pc == b'?' {
                px += 1;
                sx += 1;
                continue;
            }
            if pc == b'[' {
                if let Some((hit, next)) = bracket_match(p, px, s[sx]) {
                    if hit {
                        px = next;
                        sx += 1;
                        continue;
                    }
                } else if pc == s[sx] {
                    // malformed bracket → literal '['
                    px += 1;
                    sx += 1;
                    continue;
                }
            } else if pc == b'\\' && px + 1 < p.len() {
                if p[px + 1] == s[sx] {
                    px += 2;
                    sx += 1;
                    continue;
                }
            } else if pc == s[sx] {
                px += 1;
                sx += 1;
                continue;
            }
        }
        if let Some((sp, ss)) = star {
            // expand the star by one byte
            px = sp;
            sx = ss + 1;
            star = Some((sp, ss + 1));
            if sx > s.len() {
                return false;
            }
            continue;
        }
        return false;
    }
    while px < p.len() && p[px] == b'*' {
        px += 1;
    }
    px == p.len()
}

// ==================================================================
// dircolors.c engine
// ==================================================================

static SLACK_CODES: &[&[u8]] = &[
    b"NORMAL",
    b"NORM",
    b"FILE",
    b"RESET",
    b"DIR",
    b"LNK",
    b"LINK",
    b"SYMLINK",
    b"ORPHAN",
    b"MISSING",
    b"FIFO",
    b"PIPE",
    b"SOCK",
    b"BLK",
    b"BLOCK",
    b"CHR",
    b"CHAR",
    b"DOOR",
    b"EXEC",
    b"LEFT",
    b"LEFTCODE",
    b"RIGHT",
    b"RIGHTCODE",
    b"END",
    b"ENDCODE",
    b"SUID",
    b"SETUID",
    b"SGID",
    b"SETGID",
    b"STICKY",
    b"OTHER_WRITABLE",
    b"OWR",
    b"STICKY_OTHER_WRITABLE",
    b"OWT",
    b"CAPABILITY",
    b"MULTIHARDLINK",
    b"CLRTOEOL",
];

static LS_CODES: &[&[u8]] = &[
    b"no", b"no", b"fi", b"rs", b"di", b"ln", b"ln", b"ln", b"or", b"mi", b"pi", b"pi", b"so",
    b"bd", b"bd", b"cd", b"cd", b"do", b"ex", b"lc", b"lc", b"rc", b"rc", b"ec", b"ec", b"su",
    b"su", b"sg", b"sg", b"st", b"ow", b"ow", b"tw", b"tw", b"ca", b"mh", b"cl",
];

#[derive(PartialEq, Clone, Copy)]
enum ShellSyntax {
    Bourne,
    Csh,
    Unknown,
}

thread_local! {
    static LS_COLORS_BUF: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}
static PRINT_LS_COLORS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn print_ls_colors() -> bool {
    PRINT_LS_COLORS.load(std::sync::atomic::Ordering::SeqCst)
}

fn append_char(c: u8) {
    LS_COLORS_BUF.with(|b| b.borrow_mut().push(c));
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn c_strcasecmp(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// parse_line: split into (keyword, arg); either may be absent.
fn parse_line(line: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let mut p = 0usize;
    let n = line.len();
    while p < n && is_space(line[p]) {
        p += 1;
    }
    if p >= n || line[p] == b'#' {
        return (None, None);
    }
    let kstart = p;
    while p < n && !is_space(line[p]) {
        p += 1;
    }
    let keyword = line[kstart..p].to_vec();
    if p >= n {
        return (Some(keyword), None);
    }
    while p < n && is_space(line[p]) {
        p += 1;
    }
    if p >= n || line[p] == b'#' {
        return (Some(keyword), None);
    }
    let astart = p;
    while p < n && line[p] != b'#' {
        p += 1;
    }
    // trim trailing isspace: p currently at '#' or n; step back
    while p > astart && is_space(line[p - 1]) {
        p -= 1;
    }
    (Some(keyword), Some(line[astart..p].to_vec()))
}

/// append_quoted: escape for shell LS_COLORS accumulation.
fn append_quoted(s: &[u8]) {
    let pls = print_ls_colors();
    let mut need_backslash = true;
    for &ch in s {
        if !pls {
            match ch {
                b'\'' => {
                    append_char(b'\'');
                    append_char(b'\\');
                    append_char(b'\'');
                    need_backslash = true;
                }
                b'\\' | b'^' => {
                    need_backslash = !need_backslash;
                }
                b':' | b'=' => {
                    if need_backslash {
                        append_char(b'\\');
                    }
                    need_backslash = true;
                }
                _ => {
                    need_backslash = true;
                }
            }
        }
        append_char(ch);
    }
}

/// append_entry: prefix + item + '=' + arg (+ terminators).
fn append_entry(prefix: u8, item: &[u8], arg: &[u8]) {
    let pls = print_ls_colors();
    if pls {
        append_quoted(b"\x1B[");
        append_quoted(arg);
        append_char(b'm');
    }
    if prefix != 0 {
        append_char(prefix);
    }
    append_quoted(item);
    append_char(if pls { b'\t' } else { b'=' });
    append_quoted(arg);
    if pls {
        append_quoted(b"\x1B[0m");
    }
    append_char(if pls { b'\n' } else { b':' });
}

const ST_TERMNO: u8 = 0;
const ST_TERMYES: u8 = 1;
const ST_TERMSURE: u8 = 2;
const ST_GLOBAL: u8 = 3;

/// dc_parse_stream over a line iterator. `filename` is the display name
/// (None for the internal database → "<internal>" in diagnostics).
fn dc_parse_stream<I>(lines: I, filename: Option<&[u8]>) -> bool
where
    I: Iterator<Item = Vec<u8>>,
{
    let mut line_number: usize = 0;
    let mut state = ST_GLOBAL;
    let term: Vec<u8> = std::env::var_os("TERM")
        .map(|v| {
            let b = v.as_os_str().as_bytes().to_vec();
            if b.is_empty() {
                b"none".to_vec()
            } else {
                b
            }
        })
        .unwrap_or_else(|| b"none".to_vec());
    let colorterm: Vec<u8> = std::env::var_os("COLORTERM")
        .map(|v| v.as_os_str().as_bytes().to_vec())
        .unwrap_or_default();

    let mut ok = true;
    for line in lines {
        line_number += 1;
        let (keywd, arg) = parse_line(&line);
        let keywd = match keywd {
            Some(k) => k,
            None => continue,
        };
        let arg = match arg {
            Some(a) => a,
            None => {
                let mut m = Vec::new();
                if let Some(f) = filename {
                    m.extend_from_slice(prog_name());
                    m.extend_from_slice(b": ");
                    m.extend_from_slice(&quotef(f));
                } else {
                    // C: quotef(NULL) is unreachable for internal db;
                    // emit the same shape with "<internal>".
                    m.extend_from_slice(prog_name());
                    m.extend_from_slice(b": <internal>");
                }
                m.extend_from_slice(b":");
                m.extend_from_slice(line_number.to_string().as_bytes());
                m.extend_from_slice(b": invalid line;  missing second token\n");
                stderr_write(&m);
                ok = false;
                continue;
            }
        };

        let mut unrecognized = false;
        if c_strcasecmp(&keywd, b"TERM") {
            if state != ST_TERMSURE {
                state = if fnmatch(&arg, &term) {
                    ST_TERMSURE
                } else {
                    ST_TERMNO
                };
            }
        } else if c_strcasecmp(&keywd, b"COLORTERM") {
            if state != ST_TERMSURE {
                state = if fnmatch(&arg, &colorterm) {
                    ST_TERMSURE
                } else {
                    ST_TERMNO
                };
            }
        } else {
            if state == ST_TERMSURE {
                state = ST_TERMYES;
            }
            if state != ST_TERMNO {
                if keywd[0] == b'.' {
                    append_entry(b'*', &keywd, &arg);
                } else if keywd[0] == b'*' {
                    append_entry(0, &keywd, &arg);
                } else if c_strcasecmp(&keywd, b"OPTIONS")
                    || c_strcasecmp(&keywd, b"COLOR")
                    || c_strcasecmp(&keywd, b"EIGHTBIT")
                {
                    // ignore
                } else {
                    let mut i = 0usize;
                    while i < SLACK_CODES.len() && !c_strcasecmp(&keywd, SLACK_CODES[i]) {
                        i += 1;
                    }
                    if i < SLACK_CODES.len() {
                        append_entry(0, LS_CODES[i], &arg);
                    } else {
                        unrecognized = true;
                    }
                }
            } else {
                unrecognized = true;
            }
        }

        if unrecognized && (state == ST_TERMSURE || state == ST_TERMYES) {
            let mut m = Vec::new();
            m.extend_from_slice(prog_name());
            m.extend_from_slice(b": ");
            match filename {
                Some(f) => m.extend_from_slice(&quotef(f)),
                None => m.extend_from_slice(b"<internal>"),
            }
            m.push(b':');
            m.extend_from_slice(line_number.to_string().as_bytes());
            m.extend_from_slice(b": unrecognized keyword ");
            m.extend_from_slice(&keywd);
            m.push(b'\n');
            stderr_write(&m);
            ok = false;
        }
    }
    ok
}

/// last_component: basename after final '/'.
fn last_component(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|&c| c == b'/') {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

/// guess_shell_syntax: SHELL basename csh/tcsh → C, else Bourne.
fn guess_shell_syntax() -> ShellSyntax {
    let shell = match std::env::var_os("SHELL") {
        Some(v) if !v.is_empty() => v.as_os_str().as_bytes().to_vec(),
        _ => return ShellSyntax::Unknown,
    };
    let base = last_component(&shell);
    if base == b"csh" || base == b"tcsh" {
        ShellSyntax::Csh
    } else {
        ShellSyntax::Bourne
    }
}

use std::os::unix::ffi::OsStrExt;
use std::thread_local;

static PROG_NAME: OnceLock<Vec<u8>> = OnceLock::new();

fn prog_name() -> &'static [u8] {
    PROG_NAME
        .get()
        .map(|v| v.as_slice())
        .unwrap_or(b"dircolors")
}

// ==================================================================
// G_line — compiled-in default database (dircolors.h / dcgen output)
// ==================================================================
static G_LINE: &[u8] = b"# Configuration file for dircolors, a utility to help you set the\0# LS_COLORS environment variable used by GNU ls with the --color option.\0# Copyright (C) 1996-2023 Free Software Foundation, Inc.\0# Copying and distribution of this file, with or without modification,\0# are permitted provided the copyright notice and this notice are preserved.\0#\0# The keywords COLOR, OPTIONS, and EIGHTBIT (honored by the\0# slackware version of dircolors) are recognized but ignored.\0# Global config options can be specified before TERM or COLORTERM entries\0# ===================================================================\0# Terminal filters\0# ===================================================================\0# Below are TERM or COLORTERM entries, which can be glob patterns, which\0# restrict following config to systems with matching environment variables.\0COLORTERM ?*\0TERM Eterm\0TERM ansi\0TERM *color*\0TERM con[0-9]*x[0-9]*\0TERM cons25\0TERM console\0TERM cygwin\0TERM *direct*\0TERM dtterm\0TERM gnome\0TERM hurd\0TERM jfbterm\0TERM konsole\0TERM kterm\0TERM linux\0TERM linux-c\0TERM mlterm\0TERM putty\0TERM rxvt*\0TERM screen*\0TERM st\0TERM terminator\0TERM tmux*\0TERM vt100\0TERM xterm*\0# ===================================================================\0# Basic file attributes\0# ===================================================================\0# Below are the color init strings for the basic file types.\0# One can use codes for 256 or more colors supported by modern terminals.\0# The default color codes use the capabilities of an 8 color terminal\0# with some additional attributes as per the following codes:\0# Attribute codes:\0# 00=none 01=bold 04=underscore 05=blink 07=reverse 08=concealed\0# Text color codes:\0# 30=black 31=red 32=green 33=yellow 34=blue 35=magenta 36=cyan 37=white\0# Background color codes:\0# 40=black 41=red 42=green 43=yellow 44=blue 45=magenta 46=cyan 47=white\0#NORMAL 00 # no color code at all\0#FILE 00 # regular file: use no color at all\0RESET 0 # reset to \"normal\" color\0DIR 01;34 # directory\0LINK 01;36 # symbolic link. (If you set this to 'target' instead of a\0 # numerical value, the color is as for the file pointed to.)\0MULTIHARDLINK 00 # regular file with more than one link\0FIFO 40;33 # pipe\0SOCK 01;35 # socket\0DOOR 01;35 # door\0BLK 40;33;01 # block device driver\0CHR 40;33;01 # character device driver\0ORPHAN 40;31;01 # symlink to nonexistent file, or non-stat'able file ...\0MISSING 00 # ... and the files they point to\0SETUID 37;41 # file that is setuid (u+s)\0SETGID 30;43 # file that is setgid (g+s)\0CAPABILITY 00 # file with capability (very expensive to lookup)\0STICKY_OTHER_WRITABLE 30;42 # dir that is sticky and other-writable (+t,o+w)\0OTHER_WRITABLE 34;42 # dir that is other-writable (o+w) and not sticky\0STICKY 37;44 # dir with the sticky bit set (+t) and not other-writable\0# This is for files with execute permission:\0EXEC 01;32\0# ===================================================================\0# File extension attributes\0# ===================================================================\0# List any file extensions like '.gz' or '.tar' that you would like ls\0# to color below. Put the suffix, a space, and the color init string.\0# (and any comments you want to add after a '#').\0# Suffixes are matched case insensitively, but if you define different\0# init strings for separate cases, those will be honored.\0#\0# If you use DOS-style suffixes, you may want to uncomment the following:\0#.cmd 01;32 # executables (bright green)\0#.exe 01;32\0#.com 01;32\0#.btm 01;32\0#.bat 01;32\0# Or if you want to color scripts even if they do not have the\0# executable bit actually set.\0#.sh 01;32\0#.csh 01;32\0# archives or compressed (bright red)\0.tar 01;31\0.tgz 01;31\0.arc 01;31\0.arj 01;31\0.taz 01;31\0.lha 01;31\0.lz4 01;31\0.lzh 01;31\0.lzma 01;31\0.tlz 01;31\0.txz 01;31\0.tzo 01;31\0.t7z 01;31\0.zip 01;31\0.z 01;31\0.dz 01;31\0.gz 01;31\0.lrz 01;31\0.lz 01;31\0.lzo 01;31\0.xz 01;31\0.zst 01;31\0.tzst 01;31\0.bz2 01;31\0.bz 01;31\0.tbz 01;31\0.tbz2 01;31\0.tz 01;31\0.deb 01;31\0.rpm 01;31\0.jar 01;31\0.war 01;31\0.ear 01;31\0.sar 01;31\0.rar 01;31\0.alz 01;31\0.ace 01;31\0.zoo 01;31\0.cpio 01;31\0.7z 01;31\0.rz 01;31\0.cab 01;31\0.wim 01;31\0.swm 01;31\0.dwm 01;31\0.esd 01;31\0# image formats\0.avif 01;35\0.jpg 01;35\0.jpeg 01;35\0.mjpg 01;35\0.mjpeg 01;35\0.gif 01;35\0.bmp 01;35\0.pbm 01;35\0.pgm 01;35\0.ppm 01;35\0.tga 01;35\0.xbm 01;35\0.xpm 01;35\0.tif 01;35\0.tiff 01;35\0.png 01;35\0.svg 01;35\0.svgz 01;35\0.mng 01;35\0.pcx 01;35\0.mov 01;35\0.mpg 01;35\0.mpeg 01;35\0.m2v 01;35\0.mkv 01;35\0.webm 01;35\0.webp 01;35\0.ogm 01;35\0.mp4 01;35\0.m4v 01;35\0.mp4v 01;35\0.vob 01;35\0.qt 01;35\0.nuv 01;35\0.wmv 01;35\0.asf 01;35\0.rm 01;35\0.rmvb 01;35\0.flc 01;35\0.avi 01;35\0.fli 01;35\0.flv 01;35\0.gl 01;35\0.dl 01;35\0.xcf 01;35\0.xwd 01;35\0.yuv 01;35\0.cgm 01;35\0.emf 01;35\0# https://wiki.xiph.org/MIME_Types_and_File_Extensions\0.ogv 01;35\0.ogx 01;35\0# audio formats\0.aac 00;36\0.au 00;36\0.flac 00;36\0.m4a 00;36\0.mid 00;36\0.midi 00;36\0.mka 00;36\0.mp3 00;36\0.mpc 00;36\0.ogg 00;36\0.ra 00;36\0.wav 00;36\0# https://wiki.xiph.org/MIME_Types_and_File_Extensions\0.oga 00;36\0.opus 00;36\0.spx 00;36\0.xspf 00;36\0# backup files\0*~ 00;90\0*# 00;90\0.bak 00;90\0.crdownload 00;90\0.dpkg-dist 00;90\0.dpkg-new 00;90\0.dpkg-old 00;90\0.dpkg-tmp 00;90\0.old 00;90\0.orig 00;90\0.part 00;90\0.rej 00;90\0.rpmnew 00;90\0.rpmorig 00;90\0.rpmsave 00;90\0.swp 00;90\0.tmp 00;90\0.ucf-dist 00;90\0.ucf-new 00;90\0.ucf-old 00;90\0#\0# Subsequent TERM or COLORTERM entries, can be used to add / override\0# config specific to those matching environment variables.\0";

// ==================================================================
// usage / version / main flow
// ==================================================================

const DIRC_COLORS_HELP: &str = "\
Output commands to set the LS_COLORS environment variable.\n\
\n\
Determine format of output:\n\
  -b, --sh, --bourne-shell    output Bourne shell code to set LS_COLORS\n\
  -c, --csh, --c-shell        output C shell code to set LS_COLORS\n\
  -p, --print-database        output defaults\n\
      --print-ls-colors       output fully escaped colors for display\n\
      --help        display this help and exit\n\
      --version     output version information and exit\n\
\n\
If FILE is specified, read it to determine which colors to use for which\n\
file types and extensions.  Otherwise, a precompiled database is used.\n\
For details on the format of these files, run 'dircolors --print-database'.\n";

const DIRC_COLORS_VERSION: &str = "dircolors (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by H. Peter Anvin.\n";

fn usage_success(prog: &[u8]) -> ! {
    let mut out = Vec::new();
    out.extend_from_slice(b"Usage: ");
    out.extend_from_slice(prog);
    out.extend_from_slice(b" [OPTION]... [FILE]\n");
    out.extend_from_slice(DIRC_COLORS_HELP.as_bytes());
    out.extend_from_slice(
        b"\nGNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n",
    );
    if !lc_messages_is_en() {
        out.extend_from_slice(
            b"Report any translation bugs to <https://translationproject.org/team/>\n",
        );
    }
    out.extend_from_slice(
        b"Full documentation <https://www.gnu.org/software/coreutils/dircolors>\n",
    );
    out.extend_from_slice(b"or available locally via: info '(coreutils) dircolors invocation'\n");
    stdout_write(&out);
    std::process::exit(0);
}

/// usage(EXIT_FAILURE): emit_try_help + exit 1.
fn usage_fail(prog: &[u8]) -> ! {
    let mut t = b"Try '".to_vec();
    t.extend_from_slice(prog);
    t.extend_from_slice(b" --help' for more information.\n");
    stderr_write(&t);
    std::process::exit(1);
}

fn error_msg(prog: &[u8], msg: &[u8]) {
    let mut m = prog.to_vec();
    m.extend_from_slice(b": ");
    m.extend_from_slice(msg);
    m.push(b'\n');
    stderr_write(&m);
}

/// dc_parse_file: freopen + getline loop + fclose, mirroring the C
/// diagnostics: open failure → "%s: <err>", read failure →
/// "%s: read error: <err>".
fn dc_parse_file(prog: &[u8], filename: &[u8]) -> bool {
    use std::io::Read;
    let mut data = Vec::new();
    let res = if filename == b"-" {
        std::io::stdin().lock().read_to_end(&mut data)
    } else {
        match std::fs::File::open(std::ffi::OsStr::from_bytes(filename)) {
            Ok(mut f) => f.read_to_end(&mut data),
            Err(e) => {
                let mut m = prog.to_vec();
                m.extend_from_slice(b": ");
                m.extend_from_slice(&quotef(filename));
                m.extend_from_slice(b": ");
                m.extend_from_slice(&errno_str(e.raw_os_error().unwrap_or(libc::EIO)));
                m.push(b'\n');
                stderr_write(&m);
                return false;
            }
        }
    };
    if let Err(e) = res {
        let mut m = prog.to_vec();
        m.extend_from_slice(b": ");
        m.extend_from_slice(&quotef(filename));
        m.extend_from_slice(b": read error: ");
        m.extend_from_slice(&errno_str(e.raw_os_error().unwrap_or(libc::EIO)));
        m.push(b'\n');
        stderr_write(&m);
        return false;
    }
    // getline semantics: split on '\n'; a trailing '\n' does not
    // produce an extra empty line.
    let mut lines: Vec<Vec<u8>> = data.split(|&b| b == b'\n').map(|l| l.to_vec()).collect();
    if lines.last().map(|l| l.is_empty()).unwrap_or(false) && data.ends_with(b"\n") {
        lines.pop();
    }
    // C fclose(stdin) failure: a read fd cannot fail fclose here.
    dc_parse_stream(lines.into_iter(), Some(filename))
}

pub fn dircolors_run(argv0: &[u8], args: &[Vec<u8>]) -> ! {
    PROG_NAME.set(argv0.to_vec()).ok();
    let prog = argv0;
    let posix = std::env::var_os("POSIXLY_CORRECT").is_some();
    let mut g = GOpt::new(args, posix);
    let mut syntax = ShellSyntax::Unknown;
    let mut print_database = false;

    loop {
        let step = match g.step(args, argv0) {
            Ok(s) => s,
            Err(()) => usage_fail(prog),
        };
        let out = match step {
            GStep::Done => break,
            GStep::Opt(o) => o,
        };
        match out.c {
            c if c == b'b' as i32 => syntax = ShellSyntax::Bourne,
            c if c == b'c' as i32 => syntax = ShellSyntax::Csh,
            c if c == b'p' as i32 => print_database = true,
            c if c == PRINT_LS_COLORS_OPTION => {
                PRINT_LS_COLORS.store(true, std::sync::atomic::Ordering::SeqCst)
            }
            c if c == GETOPT_HELP_CHAR => usage_success(prog),
            c if c == GETOPT_VERSION_CHAR => {
                stdout_write(DIRC_COLORS_VERSION.as_bytes());
                std::process::exit(0);
            }
            _ => usage_fail(prog),
        }
    }

    let operands: Vec<Vec<u8>> = g.perm[g.optind - 1..]
        .iter()
        .map(|&p| args[p].clone())
        .collect();

    // mutual-exclusion checks (dircolors.c order)
    if (print_database || print_ls_colors()) && syntax != ShellSyntax::Unknown {
        error_msg(
            prog,
            b"the options to output non shell syntax,\nand to select a shell syntax are mutually exclusive",
        );
        usage_fail(prog);
    }
    if print_database && print_ls_colors() {
        error_msg(
            prog,
            b"options --print-database and --print-ls-colors are mutually exclusive",
        );
        usage_fail(prog);
    }

    let argc = operands.len();
    if (!print_database) as usize <= argc && (argc > 0 || !print_database) {
        // (!print_database) < argc in C: 1<argc when no -p, 0<argc with -p.
        // Equivalent: error iff argc >= 2 + (print_database as usize) - 1
        // i.e. argc > (if print_database {0} else {1})
    }
    // faithful: (!print_database) < argc
    let lhs: usize = (!print_database) as usize;
    if lhs < argc {
        let idx = if print_database { 0 } else { 1 };
        let mut m = prog.to_vec();
        m.extend_from_slice(b": extra operand ");
        m.extend_from_slice(&quote_locale(&operands[idx]));
        m.push(b'\n');
        stderr_write(&m);
        if print_database {
            error_msg(
                prog,
                b"file operands cannot be combined with --print-database (-p)",
            );
        }
        usage_fail(prog);
    }

    if print_database {
        // dump G_LINE via puts-equivalent
        let mut off = 0usize;
        while off < G_LINE.len() {
            let end = G_LINE[off..]
                .iter()
                .position(|&b| b == 0)
                .map(|i| off + i)
                .unwrap_or(G_LINE.len());
            stdout_write(&G_LINE[off..end]);
            stdout_write(b"\n");
            off = end + 1;
        }
        std::process::exit(0);
    }

    // guess shell syntax when not explicit and not --print-ls-colors
    if syntax == ShellSyntax::Unknown && !print_ls_colors() {
        syntax = guess_shell_syntax();
        if syntax == ShellSyntax::Unknown {
            error_msg(
                prog,
                b"no SHELL environment variable, and no shell type option given",
            );
            std::process::exit(1);
        }
    }

    LS_COLORS_BUF.with(|b| b.borrow_mut().clear());
    let ok = if operands.is_empty() {
        // internal database: iterate G_LINE as NUL-separated lines
        let mut v = Vec::new();
        let mut off = 0usize;
        while off < G_LINE.len() {
            let end = G_LINE[off..]
                .iter()
                .position(|&b| b == 0)
                .map(|i| off + i)
                .unwrap_or(G_LINE.len());
            v.push(G_LINE[off..end].to_vec());
            off = end + 1;
        }
        dc_parse_stream(v.into_iter(), None)
    } else {
        dc_parse_file(prog, &operands[0])
    };

    if ok {
        LS_COLORS_BUF.with(|b| {
            let s = b.borrow();
            if !print_ls_colors() {
                if syntax == ShellSyntax::Bourne {
                    stdout_write(b"LS_COLORS='");
                } else {
                    stdout_write(b"setenv LS_COLORS '");
                }
            }
            stdout_write(&s);
            if !print_ls_colors() {
                if syntax == ShellSyntax::Bourne {
                    stdout_write(b"';\nexport LS_COLORS\n");
                } else {
                    stdout_write(b"'\n");
                }
            }
        });
    }
    std::process::exit(if ok { 0 } else { 1 });
}
