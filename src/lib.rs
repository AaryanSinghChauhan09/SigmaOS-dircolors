//! dircolors — output commands to set LS_COLORS.
#![forbid(unsafe_code)]

/// Default LS_COLORS database (subset).
pub const DEFAULT_COLORS: &[(&str, &str)] = &[
    ("no", "00"),
    ("fi", "00"),
    ("di", "01;34"),
    ("ln", "01;36"),
    ("pi", "33"),
    ("so", "01;35"),
    ("bd", "01;33"),
    ("cd", "01;33"),
    ("or", "40;31;01"),
    ("mi", "00"),
    ("ex", "01;32"),
    ("do", "01;35"),
    ("su", "37;41"),
    ("sg", "30;43"),
    ("st", "37;44"),
    ("ow", "34;42"),
    ("tw", "30;42"),
    ("ca", "30;41"),
    ("mh", "00"),
    ("cl", "00"),
    ("*.tar", "01;31"),
    ("*.tgz", "01;31"),
    ("*.arj", "01;31"),
    ("*.taz", "01;31"),
    ("*.lzh", "01;31"),
    ("*.lzma", "01;31"),
    ("*.tlz", "01;31"),
    ("*.txz", "01;31"),
    ("*.tzo", "01;31"),
    ("*.t7z", "01;31"),
    ("*.zip", "01;31"),
    ("*.z", "01;31"),
    ("*.dz", "01;31"),
    ("*.gz", "01;31"),
    ("*.lrz", "01;31"),
    ("*.lz", "01;31"),
    ("*.lzo", "01;31"),
    ("*.xz", "01;31"),
    ("*.zst", "01;31"),
    ("*.tzst", "01;31"),
    ("*.bz2", "01;31"),
    ("*.bz", "01;31"),
    ("*.tbz", "01;31"),
    ("*.tbz2", "01;31"),
    ("*.tz", "01;31"),
    ("*.deb", "01;31"),
    ("*.rpm", "01;31"),
    ("*.jar", "01;31"),
    ("*.war", "01;31"),
    ("*.ear", "01;31"),
    ("*.sar", "01;31"),
    ("*.rar", "01;31"),
    ("*.alz", "01;31"),
    ("*.ace", "01;31"),
    ("*.zoo", "01;31"),
    ("*.cpio", "01;31"),
    ("*.7z", "01;31"),
    ("*.rz", "01;31"),
    ("*.cab", "01;31"),
    ("*.wim", "01;31"),
    ("*.swm", "01;31"),
    ("*.dwm", "01;31"),
    ("*.esd", "01;31"),
    ("*.jpg", "01;35"),
    ("*.jpeg", "01;35"),
    ("*.mjpg", "01;35"),
    ("*.mjpeg", "01;35"),
    ("*.gif", "01;35"),
    ("*.bmp", "01;35"),
    ("*.pbm", "01;35"),
    ("*.pgm", "01;35"),
    ("*.ppm", "01;35"),
    ("*.tga", "01;35"),
    ("*.xbm", "01;35"),
    ("*.xpm", "01;35"),
    ("*.tif", "01;35"),
    ("*.tiff", "01;35"),
    ("*.png", "01;35"),
    ("*.svg", "01;35"),
    ("*.svgz", "01;35"),
    ("*.mng", "01;35"),
    ("*.pcx", "01;35"),
    ("*.mov", "01;35"),
    ("*.mpg", "01;35"),
    ("*.mpeg", "01;35"),
    ("*.m2v", "01;35"),
    ("*.mkv", "01;35"),
    ("*.webm", "01;35"),
    ("*.webp", "01;35"),
    ("*.ogm", "01;35"),
    ("*.mp4", "01;35"),
    ("*.m4v", "01;35"),
    ("*.mp4v", "01;35"),
    ("*.vob", "01;35"),
    ("*.qt", "01;35"),
    ("*.nuv", "01;35"),
    ("*.wmv", "01;35"),
    ("*.asf", "01;35"),
    ("*.rm", "01;35"),
    ("*.rmvb", "01;35"),
    ("*.flc", "01;35"),
    ("*.avi", "01;35"),
    ("*.fli", "01;35"),
    ("*.flv", "01;35"),
    ("*.gl", "01;35"),
    ("*.dl", "01;35"),
    ("*.xcf", "01;35"),
    ("*.xwd", "01;35"),
    ("*.yuv", "01;35"),
    ("*.cgm", "01;35"),
    ("*.emf", "01;35"),
    ("*.ogv", "01;35"),
    ("*.ogx", "01;35"),
    ("*.aac", "00;36"),
    ("*.au", "00;36"),
    ("*.flac", "00;36"),
    ("*.m4a", "00;36"),
    ("*.mid", "00;36"),
    ("*.midi", "00;36"),
    ("*.mka", "00;36"),
    ("*.mp3", "00;36"),
    ("*.mpc", "00;36"),
    ("*.ogg", "00;36"),
    ("*.ra", "00;36"),
    ("*.wav", "00;36"),
    ("*.oga", "00;36"),
    ("*.opus", "00;36"),
    ("*.spx", "00;36"),
    ("*.xspf", "00;36"),
    ("*.txt", "00"),
    ("*.conf", "00"),
    ("*.asf", "01;35"),
    ("*.asp", "01;35"),
    ("*.aspx", "01;35"),
    ("*.css", "00;35"),
    ("*.js", "00;35"),
    ("*.json", "00;35"),
    ("*.jsp", "01;35"),
    ("*.c", "00;32"),
    ("*.cpp", "00;32"),
    ("*.cxx", "00;32"),
    ("*.h", "00;32"),
    ("*.hh", "00;32"),
    ("*.hpp", "00;32"),
    ("*.rs", "00;32"),
    ("*.go", "00;32"),
    ("*.py", "00;32"),
    ("*.sh", "00;32"),
    ("*.pl", "00;32"),
    ("*.rb", "00;32"),
    ("*.java", "00;32"),
    ("*.html", "01;34"),
    ("*.htm", "01;34"),
    ("*.xml", "01;34"),
    ("*.xhtml", "01;34"),
    ("*.pdf", "00;31"),
    ("*.ps", "00;31"),
    ("*.eps", "00;31"),
    ("*.doc", "00;34"),
    ("*.docx", "00;34"),
    ("*.xls", "00;34"),
    ("*.xlsx", "00;34"),
    ("*.ppt", "00;34"),
    ("*.pptx", "00;34"),
    ("*.odt", "00;34"),
    ("*.ods", "00;34"),
    ("*.odp", "00;34"),
    ("*.md", "00;36"),
    ("*.markdown", "00;36"),
    ("*.log", "00;90"),
    ("*.ini", "00;90"),
    ("*.cfg", "00;90"),
    ("*.toml", "00;90"),
    ("*.yaml", "00;90"),
    ("*.yml", "00;90"),
];

/// Build LS_COLORS value string.
pub fn build_ls_colors() -> String {
    DEFAULT_COLORS
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Bourne shell snippet to eval.
pub fn shell_output() -> String {
    format!("LS_COLORS='{}'\nexport LS_COLORS\n", build_ls_colors())
}

/// C shell snippet to eval.
pub fn csh_output() -> String {
    format!("setenv LS_COLORS '{}'\n", build_ls_colors())
}

/// `-p` output: the built-in database rendered as an editable
/// dircolors configuration file (TERM/COLORTERM filters + KEY value
/// lines), matching the format `dircolors FILE` accepts.
pub fn print_database() -> String {
    let mut out = String::from(
        "# SigmaOS dircolors database.\n\
         # Edit and load with: eval \"$(dircolors /path/to/this/file)\"\n\
         # Lines starting with # are comments; TERM/COLORTERM lines are\n\
         # terminal filters; other lines are KEY value pairs.\n\
         \n\
         # ===================================================================\n\
         # Terminal filters\n\
         # ===================================================================\n\
         COLORTERM ?*\n\
         TERM Eterm\n\
         TERM ansi\n\
         TERM *color*\n\
         TERM con[0-9]*x[0-9]*\n\
         TERM cons25\n\
         TERM console\n\
         TERM cygwin\n\
         TERM dtterm\n\
         TERM gnome\n\
         TERM hurd\n\
         TERM jfbterm\n\
         TERM konsole\n\
         TERM kterm\n\
         TERM linux\n\
         TERM linux-c\n\
         TERM mlterm\n\
         TERM putty\n\
         TERM rxvt*\n\
         TERM screen*\n\
         TERM st*\n\
         TERM tmux*\n\
         TERM vt100\n\
         TERM xterm*\n\
         \n\
         # ===================================================================\n\
         # Below are the color definitions\n\
         # ===================================================================\n",
    );
    for (k, v) in DEFAULT_COLORS {
        out.push_str(&format!("{k} {v}\n"));
    }
    out
}

/// Parse a dircolors config file into KEY -> value pairs.
/// Handles `KEY value` lines, `#` comments, and blank lines;
/// TERM/COLORTERM filter lines are skipped (database subset applies
/// unconditionally, matching a permissive terminal match).
pub fn parse_database(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        match (it.next(), it.next()) {
            (Some(key), Some(val)) if key != "TERM" && key != "COLORTERM" => {
                out.push((key.to_string(), val.to_string()));
            }
            (Some(key), None) if key != "TERM" && key != "COLORTERM" => {
                out.push((key.to_string(), String::new()));
            }
            _ => {}
        }
    }
    out
}
