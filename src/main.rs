#![forbid(unsafe_code)]
use sigmaos_dircolors::{csh_output, parse_database, print_database, shell_output};
use std::env;
use std::fs;
use std::process::ExitCode;

fn usage() {
    println!("Usage: dircolors [OPTION]... [FILE]\n\nOutput commands to set the LS_COLORS environment variable.\n\n  -b, --sh, --bourne-shell    output Bourne shell code to set LS_COLORS\n  -c, --csh, --c-shell        output C shell code to set LS_COLORS\n  -p, --print-database        output defaults\n      --help        display this help and exit\n      --version     output version information and exit");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") {
        usage();
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--version") {
        println!("dircolors (SigmaOS) 0.1.0");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-p" || a == "--print-database") {
        print!("{}", print_database());
        return ExitCode::SUCCESS;
    }
    let csh = args
        .iter()
        .any(|a| a == "-c" || a == "--csh" || a == "--c-shell");
    let file = args
        .iter()
        .find(|a| !a.starts_with('-') && *a != "-b" && *a != "--sh" && *a != "--bourne-shell")
        .cloned();
    if let Some(path) = file {
        match fs::read_to_string(&path) {
            Ok(text) => {
                let entries = parse_database(&text);
                if entries.is_empty() {
                    eprintln!("dircolors: {path}: no color definitions found");
                    return ExitCode::from(1);
                }
                let value = entries
                    .iter()
                    .map(|(k, v)| {
                        if v.is_empty() {
                            k.clone()
                        } else {
                            format!("{k}={v}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(":");
                if csh {
                    println!("setenv LS_COLORS '{value}'");
                } else {
                    println!("LS_COLORS='{value}'\nexport LS_COLORS");
                }
            }
            Err(e) => {
                eprintln!("dircolors: cannot read {path}: {e}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }
    if csh {
        print!("{}", csh_output());
    } else {
        print!("{}", shell_output());
    }
    ExitCode::SUCCESS
}
