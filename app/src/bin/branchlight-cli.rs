//! คำสั่งสำหรับ CMD ใช้ส่วน Git เดียวกับหน้าจอโดยไม่ต้องติดตั้ง Git
use branchlight::repository;
use std::path::Path;
fn execute(args: &[String]) -> Result<(), String> {
    let command = args.first().map(String::as_str).unwrap_or("--help");
    if matches!(command, "--help" | "-h" | "help") {
        println!("Branchlight CLI (Windows portable)\nUsage: branchlight-cli <command> <repository>\nCommands: init, status, log, fetch; clone <https-url> <new-folder>\nExample: branchlight-cli status \"C:\\My Project\"\nHTTPS clone and fetch supported. Push/pull and account sign-in are not supported yet.");
        return Ok(());
    }
    if command == "clone" && args.len() == 3 {
        branchlight::network::clone_repository(&args[1], Path::new(&args[2]))?;
        println!("Repository cloned");
        return Ok(());
    }
    if args.len() != 2 {
        return Err("Expected a command and repository path. Use --help.".into());
    }
    let root = Path::new(&args[1]);
    match command {
        "fetch" => {
            branchlight::network::fetch_origin(root)?;
            println!("Fetch completed");
        }
        "init" => {
            repository::initialize(root)?;
            println!("Created repository: {}", root.display());
        }
        "status" => {
            let state = repository::inspect(root)?;
            println!("Current branch: {}", state.branch);
            if state.changes.is_empty() {
                println!("No local changes");
            }
            for file in state.changes {
                println!(
                    "{}\t{}\t{}",
                    if file.staged { "staged" } else { "unstaged" },
                    file.kind,
                    file.path
                );
            }
        }
        "log" => {
            for commit in repository::history(root)? {
                println!("{} {} ({})", commit.id, commit.summary, commit.author);
            }
        }
        _ => return Err(format!("Unknown command: {command}. Use --help.")),
    }
    Ok(())
}
fn main() {
    if let Err(message) = execute(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("Error: {message}");
        std::process::exit(1);
    }
}
