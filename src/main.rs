#![forbid(unsafe_code)]
use sigmaos_dircolors::shell_output;
use std::env;
use std::fs;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "--version") {
        println!("Usage: dircolors [OPTION]... [FILE]\n\nOutput commands to set the LS_COLORS environment variable.\n\n  -b, --sh, --bourne-shell    output Bourne shell code to set LS_COLORS\n  -c, --csh, --c-shell        output C shell code to set LS_COLORS\n  -p, --print-database        output defaults\n      --help        display this help and exit\n      --version     output version information and exit");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--version") {
        println!("dircolors (SigmaOS) 0.1.0");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-p" || a == "--print-database") {
        for (k, v) in sigmaos_dircolors::DEFAULT_COLORS {
            println!("{k} {v}");
        }
        return ExitCode::SUCCESS;
    }
    let _ = fs::metadata("/dev/null");
    print!("{}", shell_output());
    ExitCode::SUCCESS
}
