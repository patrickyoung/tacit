mod ui;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if let Some(index) = args.iter().position(|a| a == "--check-audio") {
        let result = (|| -> Result<(), String> {
            let path = std::path::Path::new(
                args.get(index + 1)
                    .ok_or("--check-audio needs a 16 kHz mono WAV path")?,
            );
            let (text, cues) = tacit::hex::transcribe_file(path)?;
            println!(
                "Validated {} timed segments from saved audio ({} characters)",
                cues.len(),
                text.chars().count()
            );
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|a| a == "--restyle") {
        let result = (|| -> Result<(), String> {
            let usage = "--restyle needs a PNG, then --style WORDS, and --out FILE.png to write (default: beside the PNG)";
            let after = |flag: &str| {
                args.iter()
                    .position(|a| a == flag)
                    .and_then(|at| args.get(at + 1))
            };
            let from = std::path::PathBuf::from(args.get(index + 1).ok_or(usage)?);
            let style = after("--style").ok_or(usage)?;
            let out = after("--out")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    from.with_file_name(format!(
                        "{}-styled.png",
                        from.file_stem().unwrap_or_default().to_string_lossy()
                    ))
                });
            let config = tacit::organizer::CloudConfig::from_env()?
                .ok_or("Restyling needs an OpenRouter key (see the README)")?;
            let png = std::fs::read(&from).map_err(|e| format!("Cannot read the picture: {e}"))?;
            eprintln!("Repainting in the style of {style}…");
            let styled = tacit::restyle::restyle_blocking(&config, &png, style)?;
            std::fs::write(&out, styled).map_err(|e| format!("Cannot save the picture: {e}"))?;
            println!("Saved {}", out.display());
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|a| a == "--export-image") {
        let result = (|| -> Result<(), String> {
            let usage = "--export-image needs a scene name, then the PNG to write; add --style WORDS to repaint it, and --size WxH";
            let scene = args.get(index + 1).ok_or(usage)?;
            let out = std::path::PathBuf::from(args.get(index + 2).ok_or(usage)?);
            let after = |flag: &str| {
                args.iter()
                    .position(|a| a == flag)
                    .and_then(|at| args.get(at + 1))
            };
            let style = after("--style")
                .map(|s| tacit::restyle::style_of(s))
                .transpose()?;
            let size = after("--size").map_or("1280x860", |s| s.as_str());
            // Without a style the picture is the export; with one it is the plain picture's source.
            let plain = match style {
                Some(_) => out.with_extension("plain.png"),
                None => out.clone(),
            };
            let status =
                std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
                    .args(["--scene", scene, "--snap"])
                    .arg(&plain)
                    .args(["--size", size])
                    .status()
                    .map_err(|e| format!("Cannot draw the view: {e}"))?;
            if !status.success() {
                return Err(format!("Cannot draw the view {scene}"));
            }
            if let Some(style) = style {
                let config = tacit::organizer::CloudConfig::from_env()?
                    .ok_or("Restyling needs an OpenRouter key (see the README)")?;
                let png = std::fs::read(&plain).map_err(|e| e.to_string())?;
                eprintln!("Repainting in the style of {style}…");
                let styled = tacit::restyle::restyle_blocking(&config, &png, &style)?;
                std::fs::write(&out, styled)
                    .map_err(|e| format!("Cannot save the picture: {e}"))?;
            }
            println!("Saved {}", out.display());
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|a| a == "--check-file") {
        let result = (|| -> Result<(), String> {
            let path = std::path::Path::new(
                args.get(index + 1)
                    .ok_or("--check-file needs a file path, then --local to stay on this Mac")?,
            );
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or("--check-file needs a file path")?;
            let kind =
                tacit::ingest::Kind::of(path).ok_or(format!("Tacit cannot read {name} yet"))?;
            let config = if args.iter().any(|a| a == "--local") {
                None
            } else {
                tacit::organizer::CloudConfig::from_env()?
            };
            let reader = tacit::ingest::Reader::new(config);
            let reading = reader.read(path, &name, kind, &|note| eprintln!("{note}"))?;
            println!(
                "Read {name} as {kind:?}: {} words in the file, {} on the map",
                reading.text.split_whitespace().count(),
                reading.thought.split_whitespace().count()
            );
            println!("{}", reading.thought);
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|a| a == "--ask-knowledge") {
        let result = (|| -> Result<(), String> {
            use tacit::knowledge::research::{Lead, Outcome, Request, Worker};
            let usage = "--ask-knowledge needs the folder the notes are in, then a question";
            let root = std::path::PathBuf::from(args.get(index + 1).ok_or(usage)?);
            let question = args.get(index + 2).ok_or(usage)?.clone();
            let library = std::sync::Arc::new(tacit::knowledge::Library::load(&root));
            let title = |id: &str| match library.get(id) {
                Some(note) => format!("{} [[{id}]]", note.title),
                None => format!("[[{id}]]"),
            };
            let researcher = Worker::start(tacit::organizer::CloudConfig::from_env()?, || {});
            let request = Request {
                job: 1,
                question,
                library: library.clone(),
            };
            researcher.send.send(request).map_err(|e| e.to_string())?;
            let finding = loop {
                let heard = researcher.receive.recv().map_err(|e| e.to_string())?;
                match heard.outcome {
                    Outcome::Progress(note) => eprintln!("{note}"),
                    Outcome::Found(found) => break found?,
                }
            };
            println!("{}", finding.reply);
            for (at, point) in finding.points.iter().enumerate() {
                println!("  [{}] {} · {}", at + 1, title(&point.note), point.says);
            }
            for clash in &finding.clashes {
                let sides = clash.notes.iter().map(|id| title(id)).collect::<Vec<_>>();
                println!("Disagree · {} · {}", clash.over, sides.join(" / "));
            }
            for gap in &finding.gaps {
                println!("Not in the notes · {gap}");
            }
            for onward in &finding.next {
                let to = match &onward.to {
                    Lead::Note(id) => title(id),
                    Lead::Topic(name) => format!("the topic {name}"),
                };
                println!("Read next · {to} · {}", onward.why);
            }
            for step in &finding.trail {
                println!("Way · {}", step.text);
            }
            println!("{} note(s) read in full · {}", finding.read, finding.spent);
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|a| a == "--check-knowledge") {
        let result = (|| -> Result<(), String> {
            use tacit::knowledge::librarian::{Outcome, Request, Worker};
            let usage = "--check-knowledge needs a folder for the notes, then files to file there, then --say THOUGHT for each thought to map with them and --ask INSTRUCTION to direct that map";
            let mut rest = args[index + 1..].iter();
            let root = std::path::PathBuf::from(rest.next().ok_or(usage)?);
            let (mut files, mut said, mut asked) = (vec![], vec![], vec![]);
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--say" => said.push(rest.next().ok_or(usage)?),
                    "--ask" => asked.push(rest.next().ok_or(usage)?),
                    _ => files.push(std::path::PathBuf::from(arg)),
                }
            }
            let config = tacit::organizer::CloudConfig::from_env()?;
            let librarian = Worker::start(root.clone(), config.clone(), || {});
            for (job, path) in files.iter().enumerate() {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                let name = name.ok_or(usage)?;
                let kind =
                    tacit::ingest::Kind::of(path).ok_or(format!("Tacit cannot read {name} yet"))?;
                let (job, path) = (job as u64 + 1, path.clone());
                let request = Request {
                    job,
                    name: name.clone(),
                    kind,
                    path,
                };
                librarian.send.send(request).map_err(|e| e.to_string())?;
                loop {
                    let heard = librarian.receive.recv().map_err(|e| e.to_string())?;
                    match heard.outcome {
                        Outcome::Library(_) => {}
                        Outcome::Progress(note) => eprintln!("{name}: {note}"),
                        Outcome::Filed(filed) => break println!("{name}: {} note(s)", filed?),
                    }
                }
            }
            let library = tacit::knowledge::Library::load(&root);
            print!("{}", library.index());
            for note in library.notes() {
                println!("{}", library.card(note));
            }
            for (topic, _) in library.topics() {
                if let Some(outline) = library.outline(topic) {
                    print!("\n{outline}");
                }
            }
            // What the librarian did, as the user reads it.
            if let Ok(log) = std::fs::read_to_string(root.join("changes.md")) {
                print!("\n{log}");
            }
            if said.is_empty() {
                return Ok(());
            }
            // What is said next is mapped with the notes in hand.
            let config = config.ok_or("OpenRouter key is not configured")?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let client = config.client()?;
            let mut session = tacit::model::Session::default();
            for thought in said {
                session.add(thought);
            }
            let known = Some(&library);
            for tier in [tacit::agent::Tier::Place, tacit::agent::Tier::Steward] {
                turn(&runtime, &client, &config, tier, &mut session, "", known)?;
            }
            let direct = tacit::agent::Tier::Direct;
            for wish in asked {
                turn(
                    &runtime,
                    &client,
                    &config,
                    direct,
                    &mut session,
                    wish,
                    known,
                )?;
            }
            for thought in &session.thoughts {
                println!("{}: {}", session.placement_path(thought), thought.text);
            }
            filed(&session)
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|a| a == "--check-recording") {
        let result = (|| -> Result<(), String> {
            let config = tacit::organizer::CloudConfig::from_env()?
                .ok_or("OpenRouter key is not configured")?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let client = config.client()?;
            let mut session = tacit::model::Session::demo();
            let transcript = "We spend too long in meetings. We could collect updates beforehand so that time is used for decisions. On another topic, our hosting costs have doubled. We should audit unused servers. Coming back to meetings, having one owner for each decision would help too.";
            let usage = &mut tacit::ask::Usage::default();
            let heard = tacit::recording::sift(&client, &config, transcript, &session, usage);
            let chunks = runtime.block_on(heard)?;
            if chunks.concat() != transcript {
                return Err("Transcript preservation failed".into());
            }
            println!(
                "Recording split into {} thoughts; original words validated",
                chunks.len()
            );
            let said = session.next_id;
            for chunk in &chunks {
                session.add(chunk);
            }
            settle(&runtime, &client, &config, &mut session)?;
            for thought in session.thoughts.iter().filter(|t| t.id >= said) {
                println!("{}: {}", session.placement_path(thought), thought.text);
            }
            for parked in session.parked.iter().filter(|p| p.thought.id >= said) {
                let (kind, text) = (parked.kind.label(), &parked.thought.text);
                println!("Parked, {kind} ({}): {text}", parked.topic);
            }
            // Said before: the words stay with the thought they were combined into.
            for gone in session.retired.iter().filter(|r| r.thought.id >= said) {
                let into = |id: &u64| session.thoughts.iter().find(|t| t.id == *id);
                let label = gone.replaced_by.iter().find_map(into);
                let label = label.map_or("another thought", |t| t.map_label());
                println!("Combined into {label}: {}", gone.thought.text);
            }
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|a| a == "--check-openrouter") {
        let result = (|| -> Result<(), String> {
            let config = tacit::organizer::CloudConfig::from_env()?
                .ok_or("OpenRouter key is not configured")?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let client = config.client()?;
            let mut session = tacit::model::Session::demo();
            settle(&runtime, &client, &config, &mut session)?;
            // What is said next is filed at once, and what the user asks for is done as asked.
            session.add("We could protect an hour each morning for focused work.");
            let place = tacit::agent::Tier::Place;
            turn(&runtime, &client, &config, place, &mut session, "", None)?;
            let asked = "Call this map Room for focused work.";
            let direct = tacit::agent::Tier::Direct;
            turn(
                &runtime,
                &client,
                &config,
                direct,
                &mut session,
                asked,
                None,
            )?;
            filed(&session)
        })();
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|a| a == "--check-hex") {
        match tacit::hex::check_installed() {
            Ok(()) => println!("Hex is ready to transcribe dropped audio and video."),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    rune::set_app_id("app.tacit.Desktop");
    // The app's own scenes, then what each expert makes: those come from the experts' own
    // demos (`ui::MADE`), so a new expert's scene is added with its definition.
    let own: &[ui::Scene] = &[
        ("demo", |s| *s = ui::State::demo()),
        ("themes", |s| *s = ui::State::themed_demo()),
        ("hierarchy", |s| *s = ui::State::hierarchy_demo()),
        ("mapped", |s| *s = ui::State::mapped_demo()),
        ("parked", |s| *s = ui::State::parked_demo()),
        ("dropping", |s| *s = ui::State::dropping_demo()),
        ("knowledge", |s| *s = ui::State::knowledge_demo()),
        ("room", |s| *s = ui::State::room_demo()),
        ("planned", |s| *s = ui::State::planned_demo()),
        ("plan-tasks", |s| *s = ui::State::plan_view_demo("Tasks")),
        ("plan-timeline", |s| {
            *s = ui::State::plan_view_demo("Timeline")
        }),
        ("plan-directed", |s| *s = ui::State::directed_demo()),
        ("plan-reviewed", |s| {
            *s = ui::State::reviewed_demo().staffed()
        }),
        ("make", |s| *s = ui::State::make_demo()),
        ("increment-agreed", |s| {
            *s = ui::State::agreed_demo().staffed()
        }),
        ("saved", |s| *s = ui::State::saved_demo()),
        ("answer", |s| *s = ui::State::answer_demo()),
        ("file", |s| *s = ui::State::file_demo()),
        ("artifact-file", |s| *s = ui::State::exported_demo()),
    ];
    rune::run(rune::AppSpec {
        min_size: Some((820.0, 640.0)),
        scenes: Vec::leak([own, ui::MADE].concat()),
        on_key: Some(ui::on_key),
        setup: Some(ui::setup),
        poll: Some(ui::poll),
        ..rune::AppSpec::new(
            "Tacit — a thought taking shape",
            (1280.0, 860.0),
            ui::State::load,
            ui::view,
        )
    });
}

/// One turn of the map agent, asked of its tier's model, with the knowledge base when there
/// is one. Its edits go onto the map the way the journal replays them, so a turn the journal
/// could not keep fails the check.
fn turn(
    runtime: &tokio::runtime::Runtime,
    client: &openrouter_rs::OpenRouterClient,
    config: &tacit::organizer::CloudConfig,
    tier: tacit::agent::Tier,
    session: &mut tacit::model::Session,
    instruction: &str,
    knowledge: Option<&tacit::knowledge::Library>,
) -> Result<(), String> {
    use tacit::agent::{guided, health, replay, turn};
    let holds = std::collections::BTreeSet::new();
    let stands = &mut Default::default();
    let asked = turn::run(
        client,
        config,
        tier,
        session,
        &holds,
        instruction,
        knowledge,
        stands,
    );
    let done = runtime.block_on(asked)?;
    *session = if tier.user() {
        guided(session, instruction, &done.ops)?
    } else {
        replay(session, &done.ops)?
    };
    let shape = health::shape(session);
    println!(
        "{}: {:.2}s over {} call(s), {} edit(s); {} thoughts on {} branches, {} waiting, {} parked",
        tier.name(),
        done.usage.elapsed.as_secs_f32(),
        done.usage.calls,
        done.ops.len(),
        shape.filed,
        shape.branches,
        shape.unfiled,
        shape.parked
    );
    if !done.opened.is_empty() {
        println!("  opened {}", done.opened.join(", "));
    }
    Ok(())
}
/// File what waits, then step back and read the whole map, as the app does when the talk
/// pauses.
fn settle(
    runtime: &tokio::runtime::Runtime,
    client: &openrouter_rs::OpenRouterClient,
    config: &tacit::organizer::CloudConfig,
    session: &mut tacit::model::Session,
) -> Result<(), String> {
    use tacit::agent::Tier;
    turn(runtime, client, config, Tier::Place, session, "", None)?;
    turn(runtime, client, config, Tier::Steward, session, "", None)?;
    filed(session)
}
/// Every thought ends on a branch or in the parking lot.
fn filed(session: &tacit::model::Session) -> Result<(), String> {
    match tacit::agent::health::shape(session).unfiled {
        0 => Ok(()),
        left => Err(format!(
            "The map agent left {left} thought(s) without a branch"
        )),
    }
}
