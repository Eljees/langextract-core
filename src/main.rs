#![forbid(unsafe_code)]

mod align;
mod chunk;
mod clean;

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process;

fn print_error(msg: &str) -> ! {
    eprintln!("Error: {}", msg);
    process::exit(1);
}

fn read_input(input_path: Option<&str>) -> String {
    match input_path {
        Some(path) => match fs::read_to_string(path) {
            Ok(content) => content,
            Err(e) => print_error(&format!("Failed to read input file '{}': {}", path, e)),
        },
        None => {
            let mut buffer = String::new();
            if let Err(e) = io::stdin().read_to_string(&mut buffer) {
                print_error(&format!("Failed to read stdin: {}", e));
            }
            buffer
        }
    }
}

fn parse_snippets(val: &str) -> Vec<String> {
    let json_str = match fs::read_to_string(val) {
        Ok(content) => content,
        Err(_) => val.to_string(),
    };

    match serde_json::from_str::<Vec<String>>(&json_str) {
        Ok(snippets) => snippets,
        Err(e) => print_error(&format!("Failed to parse snippets JSON: {}", e)),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_error("Missing subcommand. Usage: langextract-core <clean|chunk|align> [options]");
    }

    let subcommand = args[1].as_str();
    let mut input_path: Option<String> = None;
    let mut max_chars: usize = 4000;
    let mut overlap: usize = 200;
    let mut snippets_arg: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => {
                if i + 1 < args.len() {
                    input_path = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    print_error("Missing value for --input");
                }
            }
            "--max-chars" => {
                if i + 1 < args.len() {
                    max_chars = match args[i + 1].parse::<usize>() {
                        Ok(v) => v,
                        Err(_) => print_error("Invalid number for --max-chars"),
                    };
                    i += 2;
                } else {
                    print_error("Missing value for --max-chars");
                }
            }
            "--overlap" => {
                if i + 1 < args.len() {
                    overlap = match args[i + 1].parse::<usize>() {
                        Ok(v) => v,
                        Err(_) => print_error("Invalid number for --overlap"),
                    };
                    i += 2;
                } else {
                    print_error("Missing value for --overlap");
                }
            }
            "--snippets" => {
                if i + 1 < args.len() {
                    snippets_arg = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    print_error("Missing value for --snippets");
                }
            }
            opt => {
                print_error(&format!("Unknown option: {}", opt));
            }
        }
    }

    let input_text = read_input(input_path.as_deref());

    match subcommand {
        "clean" => {
            let res = clean::clean_text(&input_text);
            let json = serde_json::to_string(&res).unwrap_or_else(|e| print_error(&e.to_string()));
            println!("{}", json);
        }
        "chunk" => match chunk::chunk_text(&input_text, max_chars, overlap) {
            Ok(res) => {
                let json =
                    serde_json::to_string(&res).unwrap_or_else(|e| print_error(&e.to_string()));
                println!("{}", json);
            }
            Err(e) => print_error(&e),
        },
        "align" => {
            let snippets_str =
                snippets_arg.unwrap_or_else(|| print_error("Missing required option --snippets"));
            let snippets = parse_snippets(&snippets_str);
            let res = align::align_snippets(&input_text, &snippets);
            let json = serde_json::to_string(&res).unwrap_or_else(|e| print_error(&e.to_string()));
            println!("{}", json);
        }
        cmd => {
            print_error(&format!(
                "Unknown subcommand '{}'. Valid options are clean, chunk, align",
                cmd
            ));
        }
    }
}
