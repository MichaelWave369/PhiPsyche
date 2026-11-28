use phipsyche::{append_journal, read_bounded_line, safe_display, Mode, Ollama, Psyche, Result, PRINCIPLE};
use std::io::{self, Write};
use std::path::Path;

fn main() {
    if let Err(error) = run() {
        eprintln!("PhiPsyche: {}", safe_display(&error.to_string()));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let model = match args.next() {
        Some(flag) if flag == "--help" || flag == "-h" => {
            println!("Usage: phipsyche [OLLAMA_MODEL]\nCommands: /mode chat|depth|flow|novelty|council, /dream SEED, /save PATH, /clear, /quit");
            return Ok(());
        }
        Some(model) => model,
        None => "qwen3:4b".to_owned(),
    };
    if args.next().is_some() { return Err("expected at most one model argument".into()); }
    let mut psyche = Psyche::new(Ollama::new(model.clone())?);
    let mut mode = Mode::Chat;
    let mut last = None;
    println!("Φ PhiPsyche 0.1 | {}\n{PRINCIPLE}\nIn-memory chat. /save PATH appends the last reflection to a plaintext journal. /help lists commands.", safe_display(&model));
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    loop {
        print!("you ({mode:?})> ");
        io::stdout().flush()?;
        let Some(line) = read_bounded_line(&mut reader)? else { break };
        let line = line.trim();
        if line.is_empty() { continue; }
        if line == "/quit" { break; }
        if line == "/help" {
            println!("/mode chat|depth|flow|novelty|council\n/dream SEED (no chat history)\n/save PATH (explicit plaintext export of last result)\n/clear (clears RAM history and last result)\n/quit");
            continue;
        }
        if line == "/clear" { psyche.clear(); last = None; println!("Session cleared. Existing exports are unchanged."); continue; }
        if let Some(name) = line.strip_prefix("/mode ") {
            match Mode::parse(name) {
                Some(m) if m != Mode::Dream => mode = m,
                _ => println!("Unknown conversation mode; use /dream SEED for dreaming."),
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("/save ") {
            if let Some(record) = &last {
                match append_journal(Path::new(path), record) {
                    Ok(()) => println!("Last reflection appended to plaintext journal."),
                    Err(e) => eprintln!("Save failed: {}", safe_display(&e.to_string())),
                }
            } else { println!("No completed reflection to save."); }
            continue;
        }
        let (selected, input) = if let Some(seed) = line.strip_prefix("/dream ") {
            (Mode::Dream, seed)
        } else if line.starts_with('/') {
            println!("Unknown command; type /help.");
            continue;
        } else { (mode, line) };
        // Do not accidentally export a prior result after a failed request.
        last = None;
        match psyche.reflect(selected, input) {
            Ok(record) => {
                for p in &record.perspectives { println!("\n{:?}: {}", p.mode, safe_display(&p.text)); }
                println!("\nPhiPsyche ({selected:?}): {}\n", safe_display(&record.exchange.output));
                last = Some(record);
            }
            Err(e) => eprintln!("Reflection failed: {}", safe_display(&e.to_string())),
        }
    }
    Ok(())
}
