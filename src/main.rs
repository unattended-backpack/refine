use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process;

fn print_help(program: &str) {
    println!("refine is our opinionated Rust cosmetic formatter, layered on rustfmt.");
    println!();
    println!("Usage: {program} [OPTIONS] <file>");
    println!("       {program} --all [OPTIONS]");
    println!();
    println!("In file mode, reads <file> (or stdin if `-`), applies refine's rules,");
    println!("and writes the result to stdout. In --all mode, walks the current Cargo");
    println!("workspace and rewrites every `.rs` file in place.");
    println!();
    println!("Options:");
    println!("  --all            Walk the current workspace and rewrite files in place.");
    println!("  --rule <name>    Run only the named rule (repeatable).");
    println!("  --list-rules     List registered rules and exit.");
    println!("  -h, --help       Show this help message.");
    println!("  -V, --version    Show version and exit.");
}

fn cmd_format(filename: &str, only_rules: &[String]) {
    let source = if filename == "-" {
        let mut buf = String::new();
        if let Err(err) = io::stdin().read_to_string(&mut buf) {
            eprintln!("Error reading stdin: {err}");
            process::exit(1);
        }
        buf
    } else {
        match fs::read_to_string(filename) {
            Ok(content) => content,
            Err(err) => {
                eprintln!("Error reading file '{filename}': {err}");
                process::exit(1);
            }
        }
    };

    match refine::format_rust_with_rules(&source, only_rules) {
        Ok(formatted) => {
            let mut out = io::stdout().lock();
            if let Err(err) = out.write_all(formatted.as_bytes()) {
                eprintln!("Error writing output: {err}");
                process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("refine: {err:#}");
            process::exit(1);
        }
    }
}

fn cmd_all(only_rules: &[String]) {
    let files = match refine::walk::discover_workspace() {
        Ok(fs) => fs,
        Err(err) => {
            eprintln!("refine: {err:#}");
            process::exit(1);
        }
    };

    let cwd = env::current_dir().ok();
    let mut had_error = false;

    for path in files {
        match refine_file_in_place(&path, only_rules) {
            Ok(changed) => {
                if changed {
                    let display = cwd
                        .as_ref()
                        .and_then(|c| path.strip_prefix(c).ok())
                        .unwrap_or(&path);
                    eprintln!("refined {}", display.display());
                }
            }
            Err(err) => {
                had_error = true;
                eprintln!("refine: {}: {err:#}", path.display());
            }
        }
    }

    if had_error {
        process::exit(1);
    }
}

fn refine_file_in_place(path: &Path, only_rules: &[String]) -> anyhow::Result<bool> {
    let source = fs::read_to_string(path)?;
    let formatted = refine::format_rust_with_rules(&source, only_rules)?;
    if formatted == source {
        return Ok(false);
    }
    fs::write(path, &formatted)?;
    Ok(true)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("refine");

    let mut rules_filter = Vec::<String>::new();
    let mut positional = Vec::<PathBuf>::new();
    let mut all = false;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => {
                print_help(program);
                return;
            }
            "-V" | "--version" => {
                println!("refine {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--list-rules" => {
                for rule in refine::rules() {
                    println!("{}", rule.name());
                }
                return;
            }
            "--all" => {
                all = true;
            }
            "--rule" => {
                i += 1;
                match args.get(i) {
                    Some(name) => rules_filter.push(name.clone()),
                    None => {
                        eprintln!("--rule requires a name argument");
                        process::exit(1);
                    }
                }
            }
            s if s.starts_with("--rule=") => {
                rules_filter.push(s["--rule=".len()..].to_string());
            }
            "--" => {
                i += 1;
                while i < args.len() {
                    positional.push(PathBuf::from(&args[i]));
                    i += 1;
                }
                break;
            }
            s if s.starts_with('-') && s != "-" => {
                eprintln!("Unknown option: {s}");
                eprintln!();
                print_help(program);
                process::exit(1);
            }
            _ => {
                positional.push(PathBuf::from(arg));
            }
        }
        i += 1;
    }

    if all {
        if !positional.is_empty() {
            eprintln!("--all does not take positional file arguments");
            process::exit(1);
        }
        cmd_all(&rules_filter);
        return;
    }

    if positional.len() != 1 {
        eprintln!("Usage: {program} [OPTIONS] <file>");
        eprintln!("       {program} --all [OPTIONS]");
        process::exit(1);
    }

    cmd_format(&positional[0].to_string_lossy(), &rules_filter);
}
