use phipsyche::{append_journal, read_bounded_line, safe_display, Journal, Mode, Ollama, Psyche, Result, PRINCIPLE};
use phipsyche::garden::{Association, Garden};
use phipsyche::metamorphosis::Lineage;
use std::io::{self, Write};
use std::path::Path;

fn show_hits(hits: Vec<Association>) {
    if hits.is_empty() { println!("No lexical matches; nothing selected."); }
    for h in hits {
        println!("Line {} | score {} | {}", h.line, h.score, safe_display(&h.terms.join(", ")));
    }
}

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
            println!("Usage: phipsyche [OLLAMA_MODEL]\nCommands: /mode chat|depth|flow|novelty|council, /dream SEED, /save PATH, /load PATH, /memories, /find QUERY, /related ID, /themes, /garden, /inspect ID, /restore IDS, /dream-memory IDS SEED, /reframe ID, /revise PARENT TEXT, /propose PARENT LENS QUESTION, /accept, /reject, /lineage, /save-lineage PATH, /load-lineage PATH, /close-lineage, /clear, /quit");
            return Ok(());
        }
        Some(model) => model,
        None => "qwen3:4b".to_owned(),
    };
    if args.next().is_some() { return Err("expected at most one model argument".into()); }
    let mut psyche = Psyche::new(Ollama::new(model.clone())?);
    let mut mode = Mode::Chat;
    let mut last = None;
    let mut journal: Option<Journal> = None;
    let mut lineage: Option<Lineage> = None;
    println!("Φ PhiPsyche 0.4 | {}\n{PRINCIPLE}\nIn-memory chat. /save PATH appends the last reflection to a plaintext journal. /help lists commands.", safe_display(&model));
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
            println!("/mode chat|depth|flow|novelty|council\n/dream SEED (no chat history)\n/save PATH (explicit plaintext export of last result)\n/load PATH (stage local journal, no inference)\n/memories (list staged line IDs)\n/find QUERY (local lexical discovery)\n/related ID (related user inputs)\n/themes (recurring words)\n/garden (strongest lexical links)\n/inspect ID (read exact staged exchange)\n/restore 1,2 (replace chat context with selected entries)\n/dream-memory 1,2 SEED (one-shot selected excerpts)\n/reframe ID (start lineage from staged non-dream entry)\n/revise PARENT TEXT (append operator note; root is 0)\n/propose PARENT LENS QUESTION (reviewable model proposal)\n/accept | /reject (resolve pending proposal)\n/lineage (show root and interpretations)\n/save-lineage PATH (new plaintext file; accepted only)\n/load-lineage PATH (explicit restore of separate workspace)\n/close-lineage (discard RAM lineage)\n/clear (clear RAM, staged journal, lineage and last result)\n/quit");
            continue;
        }
        if line == "/clear" { psyche.clear(); last = None; journal = None; lineage = None; println!("Session cleared. Existing exports are unchanged."); continue; }
        if let Some(id) = line.strip_prefix("/reframe ") {
            if lineage.is_some() { println!("A lineage is already active; /close-lineage before replacing it."); continue; }
            match (journal.as_ref(), id.trim().parse::<usize>()) {
                (Some(j), Ok(id)) => match Lineage::start(j, id) {
                    Ok(l) => { lineage = Some(l); println!("Lineage opened. Root 0 is an unverified source excerpt, not a fact."); }
                    Err(e) => eprintln!("Reframe failed: {}", safe_display(&e.to_string())),
                },
                _ => println!("Stage a journal and supply one numeric line ID."),
            }
            continue;
        }
        if line == "/close-lineage" {
            lineage = None;
            println!("Lineage closed; unsaved work discarded. Existing exports unchanged.");
            continue;
        }
        if let Some(path) = line.strip_prefix("/load-lineage ") {
            if lineage.is_some() { println!("A lineage is already active; /close-lineage before replacing it."); continue; }
            match Lineage::load(Path::new(path)) {
                Ok(l) => { lineage = Some(l); println!("Unverified lineage staged; no chat or model changes."); }
                Err(e) => eprintln!("Load failed: {}", safe_display(&e.to_string())),
            }
            continue;
        }
        if line == "/lineage" || line == "/accept" || line == "/reject" ||
            line.starts_with("/revise ") || line.starts_with("/propose ") || line.starts_with("/save-lineage ") {
            let Some(l) = lineage.as_mut() else { println!("No active lineage."); continue; };
            let result: Result<()> = (|| {
                if line == "/lineage" {
                    let root = l.root();
                    println!("Root 0 | {} line {} | unverified excerpt\nUser: {}\nGenerated: {}", safe_display(&root.journal), root.line, safe_display(&root.input_excerpt), safe_display(&root.output_excerpt));
                    for r in l.revisions() {
                        println!("Revision {} <- {} | {}\n{}", r.id, r.parent, safe_display(&format!("{:?}", r.origin)), safe_display(&r.text));
                    }
                    if let Some(r) = l.pending() { println!("Pending {} <- {} | NOT accepted\n{}", r.id, r.parent, safe_display(&r.text)); }
                } else if line == "/accept" {
                    println!("Accepted revision {}; not added to chat.", l.accept()?);
                } else if line == "/reject" {
                    l.reject(); println!("Pending proposal discarded.");
                } else if let Some(args) = line.strip_prefix("/revise ") {
                    let (parent, text) = args.split_once(' ').ok_or("usage: /revise PARENT TEXT")?;
                    println!("Operator revision {} added.", l.revise(parent.parse()?, text)?);
                } else if let Some(args) = line.strip_prefix("/propose ") {
                    let mut parts = args.splitn(3, ' ');
                    let parent = parts.next().ok_or("missing parent")?.parse()?;
                    let lens = Mode::parse(parts.next().ok_or("missing lens")?).ok_or("unknown lens")?;
                    let question = parts.next().ok_or("missing question")?;
                    let p = l.propose(&psyche, parent, lens, question)?;
                    println!("Pending interpretation (unverified):\n{}\nUse /accept or /reject.", safe_display(&p.text));
                } else if let Some(path) = line.strip_prefix("/save-lineage ") {
                    l.save(Path::new(path))?;
                    println!("Accepted lineage exported; pending proposal excluded.");
                }
                Ok(())
            })();
            if let Err(e) = result { eprintln!("Lineage command failed: {}", safe_display(&e.to_string())); }
            continue;
        }
        if let Some(path) = line.strip_prefix("/load ") {
            // Fail closed: do not keep a previous journal after a failed load.
            journal = None;
            match Journal::load(Path::new(path)) {
                Ok(j) => {
                    println!("Staged {} entries; no model call or history change. Use /memories.", j.entries().count());
                    journal = Some(j);
                }
                Err(e) => eprintln!("Load failed: {}", safe_display(&e.to_string())),
            }
            continue;
        }
        if line == "/memories" {
            if let Some(j) = &journal {
                for (id, r) in j.entries() {
                    let preview: String = r.exchange.input.chars().take(100).collect();
                    println!("{id}: {:?} | {}", r.exchange.mode, safe_display(&preview.replace(['\n', '\r', '\t'], " ")));
                }
            } else { println!("No journal staged."); }
            continue;
        }
        if line == "/themes" || line == "/garden" || line.starts_with("/find ") || line.starts_with("/related ") || line.starts_with("/inspect ") {
            let Some(j) = &journal else { println!("No journal staged."); continue; };
            if let Some(id) = line.strip_prefix("/inspect ") {
                match id.trim().parse::<usize>().ok().and_then(|id| j.entries().find(|(n, _)| *n == id)) {
                    Some((n, r)) => println!("Line {n} | {:?} | unverified journal record\nUser: {}\nGenerated: {}", r.exchange.mode, safe_display(&r.exchange.input), safe_display(&r.exchange.output)),
                    None => println!("Journal line not found."),
                }
                continue;
            }
            let garden = Garden::new(j);
            if let Some(query) = line.strip_prefix("/find ") {
                match garden.discover(query) {
                    Ok(hits) => show_hits(hits),
                    Err(e) => eprintln!("Discovery failed: {}", safe_display(&e.to_string())),
                }
            } else if let Some(id) = line.strip_prefix("/related ") {
                match id.trim().parse::<usize>() {
                    Ok(id) => match garden.related(id) {
                        Ok(hits) => show_hits(hits),
                        Err(e) => eprintln!("Discovery failed: {}", safe_display(&e.to_string())),
                    },
                    Err(_) => println!("Expected one numeric line ID."),
                }
            } else if line == "/themes" {
                let themes = garden.themes();
                if themes.is_empty() { println!("No recurring terms."); }
                for (term, count) in themes { println!("{} | {count} entries", safe_display(&term)); }
            } else {
                let links = garden.links();
                if links.is_empty() { println!("No shared terms between entries."); }
                for link in links {
                    println!("{} <-> {} | score {} | {}", link.left, link.right, link.score, safe_display(&link.terms.join(", ")));
                }
            }
            println!("Local lexical suggestions only; no model call or memory selection.");
            continue;
        }
        if let Some(ids) = line.strip_prefix("/restore ") {
            if let Some(j) = &journal {
                match psyche.restore(j, ids) {
                    Ok(()) => { last = None; println!("Selected chat history restored; existing RAM chat replaced."); }
                    Err(e) => eprintln!("Restore failed: {}", safe_display(&e.to_string())),
                }
            } else { println!("No journal staged."); }
            continue;
        }
        if let Some(args) = line.strip_prefix("/dream-memory ") {
            last = None;
            match (journal.as_ref(), args.split_once(' ')) {
                (Some(j), Some((ids, seed))) => match psyche.dream_with_memory(j, ids, seed) {
                    Ok(record) => {
                        println!("\nPhiPsyche (Dream; imaginative fiction): {}\n", safe_display(&record.exchange.output));
                        for source in &record.sources {
                            println!("Source: {} line {} (unverified journal excerpt)", safe_display(&source.journal), source.line);
                        }
                        last = Some(record);
                    }
                    Err(e) => eprintln!("Dream failed: {}", safe_display(&e.to_string())),
                },
                _ => println!("Stage a journal first; usage: /dream-memory 1,2 SEED"),
            }
            continue;
        }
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
