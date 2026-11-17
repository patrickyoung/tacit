//! The talk laid out as a mind map before the expert builds, as the app lays it out: the real
//! map agent files each thought as it is said and steps back to tidy when its pace says so
//! (`agent::pace`). What it leaves, parked thoughts and all, is the session the expert builds
//! from. A map saved to a file is read from there afterwards, so that every run with the map
//! builds from the same one and only the first pays for it.
use openrouter_rs::OpenRouterClient;
use std::collections::BTreeSet;
use std::path::Path;
use tacit::agent::pace::{Due, Pace};
use tacit::agent::turn::{self, Stands};
use tacit::agent::{self, Tier, brief, health};
use tacit::ask::Usage;
use tacit::model::Session;
use tacit::organizer::CloudConfig;

/// Seconds from one thought to the next. Words are heard all the while, so the talk pauses
/// only once it ends: until then the steward steps in when the map strains, when the placer
/// calls for it, or when enough has been said, as it would while somebody talks on.
const SPOKEN: f64 = 6.0;
/// Turns the map agent may take over one talk. A pace that never rests stops here.
const TURNS: usize = 60;
/// Failed turns in a row after which the map is given up: the rest would only spend credits
/// on the same fault.
const FAILURES: u32 = 3;

/// What laying out the map spent, by tier.
#[derive(Default)]
struct Spent {
    place: usize,
    steward: usize,
    usage: Usage,
}

/// The session the expert builds from: the talk laid out by the map agent, or read from
/// `file` where it was laid out before. Says what the map came to and what it cost.
pub fn session(
    talk: &[&str],
    file: Option<&Path>,
    (client, config): (&OpenRouterClient, &CloudConfig),
    runtime: &tokio::runtime::Runtime,
) -> Result<Session, String> {
    let session = match file.filter(|file| file.exists()) {
        Some(file) => {
            let session = read(talk, file)?;
            println!(
                "\nThe map was read from {}, as laid out before: nothing spent on it.",
                file.display()
            );
            session
        }
        None => {
            println!("\n--- the map agent lays out the talk ---");
            let (session, spent) = runtime.block_on(lay(talk, client, config))?;
            let Usage {
                calls,
                prompt_tokens,
                completion_tokens,
                cost,
                elapsed,
            } = spent.usage;
            println!(
                "The map cost {} placer and {} steward turn(s): {calls} call(s), {prompt_tokens} tokens in, {completion_tokens} out, ${cost:.4}, {:.1}s (not the expert's)",
                spent.place,
                spent.steward,
                elapsed.as_secs_f64(),
            );
            if let Some(file) = file {
                write(talk, &session, file)?;
                println!("Saved to {}.", file.display());
            }
            session
        }
    };
    describe(&session, talk.len());
    Ok(session)
}

/// Every turn the pace asks for until `until`, each taken at once on the talk's clock.
async fn tend(
    (client, config): (&OpenRouterClient, &CloudConfig),
    (session, pace, stands): (&mut Session, &mut Pace, &mut Stands),
    (clock, until): (&mut f64, f64),
    spent: &mut Spent,
) -> Result<(), String> {
    let none = BTreeSet::new();
    let mut failures = 0;
    loop {
        let tier = match pace.due(session, &none, *clock) {
            Due::Ask(tier) => tier,
            Due::At(at) if at <= until => {
                *clock = at;
                continue;
            }
            Due::At(_) | Due::Rest => return Ok(()),
        };
        if spent.place + spent.steward >= TURNS {
            return Err(format!("The map agent took {TURNS} turns and never rested"));
        }
        pace.sent(tier, session, *clock);
        let waiting = brief::waiting(session, &none).len();
        let turn = turn::run(client, config, tier, session, &none, "", None, stands).await;
        let turn = match turn {
            Ok(turn) => turn,
            // The app backs off and asks again; so does this, a few times.
            Err(error) => {
                println!("  {} failed: {error}", tier.name());
                pace.failed(tier, *clock);
                failures += 1;
                if failures >= FAILURES {
                    return Err(format!("The map agent failed {FAILURES} times in a row"));
                }
                continue;
            }
        };
        failures = 0;
        match tier {
            Tier::Steward => spent.steward += 1,
            _ => spent.place += 1,
        }
        let usage = &mut spent.usage;
        usage.calls += turn.usage.calls;
        usage.prompt_tokens += turn.usage.prompt_tokens;
        usage.completion_tokens += turn.usage.completion_tokens;
        usage.cost += turn.usage.cost;
        usage.elapsed += turn.usage.elapsed;
        // As the app takes a turn in: its edits tried on the map as it stands.
        let outcome = agent::apply(session, &turn.ops, tier, &none);
        *session = outcome.session;
        let filed = brief::waiting(session, &none).len() < waiting;
        pace.landed(tier, session, filed, *clock);
        if turn.escalate.is_some() {
            pace.call();
        }
        println!(
            "  {:<8} {} edit(s), {} waiting, {} parked, ${:.4}",
            tier.name(),
            outcome.ops.len(),
            brief::waiting(session, &none).len(),
            session.parked.len(),
            turn.usage.cost
        );
    }
}

/// The talk said a thought at a time, with the map agent at work as the app would set it.
async fn lay(
    talk: &[&str],
    client: &OpenRouterClient,
    config: &CloudConfig,
) -> Result<(Session, Spent), String> {
    let (mut session, mut pace, mut stands) =
        (Session::default(), Pace::default(), Stands::default());
    let (mut clock, mut spent) = (0.0, Spent::default());
    let cloud = (client, config);
    for (at, words) in talk.iter().enumerate() {
        let said = at as f64 * SPOKEN;
        // Somebody is talking right up to the next thought.
        pace.speaking(said);
        let state = (&mut session, &mut pace, &mut stands);
        tend(cloud, state, (&mut clock, said), &mut spent).await?;
        clock = clock.max(said);
        session.add(words).ok_or("An empty line in the talk")?;
    }
    // Then the talk pauses, and the map agent finishes what it would do in the quiet.
    let state = (&mut session, &mut pace, &mut stands);
    tend(cloud, state, (&mut clock, f64::INFINITY), &mut spent).await?;
    Ok((session, spent))
}

/// What the map came to: its branches, the thoughts filed on them, and those parked.
fn describe(session: &Session, said: usize) {
    let filed = session.thoughts.iter().filter(|t| t.category.is_some());
    let main: Vec<String> = session
        .categories
        .iter()
        .filter(|c| c.parent.is_none())
        .map(|c| format!("{} ({})", c.name, health::weight(session, &c.id)))
        .collect();
    println!(
        "The map: {} branch(es), {} main; {} of the {said} thought(s) filed, {} parked, {} on the map in all",
        session.categories.len(),
        main.len(),
        filed.count(),
        session.parked.len(),
        session.thoughts.len()
    );
    println!("  main branches: {}", main.join(" · "));
    for parked in &session.parked {
        let thought = &parked.thought;
        println!(
            "  parked {} ({:?}): {}",
            thought.id, parked.kind, thought.text
        );
    }
}

/// A map laid out before, refused when it was laid out of another talk.
fn read(talk: &[&str], file: &Path) -> Result<Session, String> {
    let unread = |error: String| format!("Could not read the map in {}: {error}", file.display());
    let saved = std::fs::read_to_string(file).map_err(|error| unread(error.to_string()))?;
    let saved: serde_json::Value =
        serde_json::from_str(&saved).map_err(|error| unread(error.to_string()))?;
    if saved["talk"] != serde_json::json!(talk) {
        return Err(unread("it was laid out of another talk".into()));
    }
    serde_json::from_value(saved["session"].clone()).map_err(|error| unread(error.to_string()))
}

/// The map as laid out, with the talk it was laid out of.
fn write(talk: &[&str], session: &Session, file: &Path) -> Result<(), String> {
    let saved = serde_json::json!({ "talk": talk, "session": session });
    let failed = |error: std::io::Error| format!("Could not save the map: {error}");
    if let Some(dir) = file.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    std::fs::write(file, saved.to_string()).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_map_is_read_back_only_for_the_talk_it_was_laid_out_of() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("kept/map.json");
        let talk = ["We ship on Friday.", "Dana owns the release."];
        let mut session = Session::default();
        for words in talk {
            session.add(words);
        }
        write(&talk, &session, &file).unwrap();
        assert_eq!(read(&talk, &file).unwrap(), session);
        let other = read(&["We ship on Monday."], &file).unwrap_err();
        assert!(
            other.ends_with("it was laid out of another talk"),
            "{other}"
        );
    }
}
