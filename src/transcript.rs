//! A transcript somebody saved from a meeting, read by code: who spoke, when, and what they
//! said. Pure: text goes in and turns come out, with no model asked and no file opened.
//!
//! WebVTT is what Microsoft Teams, Zoom and Meet save. Teams names the speaker of each cue
//! in a voice tag: `<v Priya Shah>The tests passed.</v>`.

/// One stretch of a transcript by one speaker. Cues that follow each other from the same
/// speaker are one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Who spoke, as the file names them. `None` where it does not say.
    pub speaker: Option<String>,
    /// When the turn began, from the start of the meeting.
    pub start_ms: Option<u64>,
    pub text: String,
}

/// A cue's time in milliseconds: `00:01:02.500`, or `01:02.500` in a file under an hour.
fn time(stamp: &str) -> Option<u64> {
    let (clock, millis) = stamp.trim().split_once('.')?;
    let parts = clock.split(':').map(|part| part.parse::<u64>().ok());
    let seconds = match parts.collect::<Option<Vec<_>>>()?[..] {
        [minutes, seconds] => minutes * 60 + seconds,
        [hours, minutes, seconds] => hours * 3600 + minutes * 60 + seconds,
        _ => return None,
    };
    Some(seconds * 1000 + millis.parse::<u64>().ok()?)
}

/// What a character reference stands for, where it is one a transcript holds.
fn named(reference: &str) -> Option<&'static str> {
    Some(match reference {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" | "#39" => "'",
        "nbsp" => " ",
        "lrm" | "rlm" => "",
        _ => return None,
    })
}

/// A cue's words with the references in them read as what they stand for.
fn plain(words: &str) -> String {
    let mut out = String::new();
    let mut rest = words;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let known = after.find(';').filter(|end| *end <= 6);
        match known.and_then(|end| Some((end, named(&after[..end])?))) {
            Some((end, stands)) => {
                out.push_str(stands);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What a cue says, as the stretches each speaker has of it. A voice tag names who speaks
/// until it closes; every other tag is dropped.
fn said(payload: &str) -> Vec<(Option<String>, String)> {
    let mut out: Vec<(Option<String>, String)> = vec![(None, String::new())];
    let mut rest = payload;
    let mut put = |speaker: Option<Option<String>>, words: &str| {
        if let Some(speaker) = speaker {
            out.push((speaker, String::new()));
        }
        if let Some((_, text)) = out.last_mut() {
            text.push_str(&plain(words));
        }
    };
    while let Some(open) = rest.find('<') {
        put(None, &rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            rest = &rest[open + 1..];
            continue;
        };
        let tag = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        if tag == "/v" {
            put(Some(None), "");
        } else if let Some(voice) = tag.strip_prefix('v') {
            // `<v Name>`, or `<v.loud Name>` with classes before the name.
            let named = voice.starts_with([' ', '\t', '.']);
            let name = voice
                .split_once([' ', '\t'])
                .map(|(_, name)| plain(name.trim()));
            if named {
                put(Some(name.filter(|name| !name.is_empty())), "");
            }
        }
    }
    put(None, rest);
    let tidy = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let out = out.into_iter().map(|(speaker, text)| (speaker, tidy(text)));
    out.filter(|(_, text)| !text.is_empty()).collect()
}

/// The turns of a WebVTT file. `None`: the text is not WebVTT.
pub fn vtt(text: &str) -> Option<Vec<Turn>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let after = text.strip_prefix("WEBVTT")?;
    if !after.is_empty() && !after.starts_with([' ', '\t', '\n']) {
        return None;
    }
    let mut turns: Vec<Turn> = vec![];
    // The first block is the header, and a block with no timing is a note, a style or a region.
    for block in text.split("\n\n").skip(1) {
        let mut lines = block.lines().skip_while(|line| !line.contains("-->"));
        let Some(timing) = lines.next() else {
            continue;
        };
        let start_ms = timing.split_once("-->").and_then(|(start, _)| time(start));
        let payload = lines.collect::<Vec<_>>().join(" ");
        for (speaker, words) in said(&payload) {
            match turns.last_mut() {
                Some(last) if last.speaker == speaker && speaker.is_some() => {
                    last.text.push(' ');
                    last.text.push_str(&words);
                }
                _ => turns.push(Turn {
                    speaker,
                    start_ms,
                    text: words,
                }),
            }
        }
    }
    Some(turns)
}

/// A transcript as the app keeps it: a line to a turn, the speaker's name before the words.
/// A turn nobody is named for stands as its words, with a bare `: ` before them where they
/// would otherwise read as somebody's, so that [`turn`] reads every line back as it was.
pub fn written(turns: &[Turn]) -> String {
    let line = |turn: &Turn| match &turn.speaker {
        Some(speaker) => format!("{speaker}: {}", turn.text),
        None if turn.text.starts_with(": ") || named_line(&turn.text).is_some() => {
            format!(": {}", turn.text)
        }
        None => turn.text.clone(),
    };
    turns.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The name a kept line opens with, and the words after it. A name is a few words with no
/// question or exclamation in them: anything else before a colon is part of what was said.
fn named_line(line: &str) -> Option<(&str, &str)> {
    let (name, words) = line.split_once(": ")?;
    let plain = !name.is_empty() && name.len() <= 80 && !name.contains(['?', '!', ':']);
    (plain && name.split_whitespace().count() <= 6).then_some((name, words))
}

/// One line of a kept transcript ([`written`]), read back: who spoke, and their words.
pub fn turn(line: &str) -> (Option<&str>, &str) {
    if let Some(words) = line.strip_prefix(": ") {
        return (None, words);
    }
    match named_line(line) {
        Some((name, words)) => (Some(name), words),
        None => (None, line),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The opening of a transcript as Teams saves one.
    const TEAMS: &str = "WEBVTT\n\n\
        00:00:01.200 --> 00:00:06.400\n\
        <v Alex Morgan>Good morning, everyone. Today we're reviewing the rollout.</v>\n\n\
        00:00:06.800 --> 00:00:12.100\n\
        <v Priya Shah>Thanks, Alex. The Azure environment is ready.</v>\n\n\
        00:00:12.500 --> 00:00:18.300\n\
        <v Priya Shah>We still need the final access review.</v>\n\n\
        00:00:26.400 --> 00:00:34.200\n\
        <v Alex Morgan>Priya owns the access review, due Wednesday.</v>\n";

    fn turn(speaker: &str, start_ms: u64, text: &str) -> Turn {
        Turn {
            speaker: Some(speaker.into()),
            start_ms: Some(start_ms),
            text: text.into(),
        }
    }

    #[test]
    fn a_teams_transcript_is_read_as_who_said_what_and_when() {
        let turns = vtt(TEAMS).unwrap();
        assert_eq!(
            turns,
            [
                turn(
                    "Alex Morgan",
                    1200,
                    "Good morning, everyone. Today we're reviewing the rollout."
                ),
                turn(
                    "Priya Shah",
                    6800,
                    "Thanks, Alex. The Azure environment is ready. We still need the final access review."
                ),
                turn(
                    "Alex Morgan",
                    26_400,
                    "Priya owns the access review, due Wednesday."
                ),
            ]
        );
    }

    #[test]
    fn cues_that_follow_each_other_from_one_speaker_are_one_turn() {
        let turns = vtt(TEAMS).unwrap();
        assert_eq!(turns.len(), 3);
        assert_eq!(turns[1].start_ms, Some(6800));
    }

    #[test]
    fn text_that_is_not_webvtt_is_not_read_as_a_transcript() {
        assert_eq!(vtt("Notes from Monday\n\n00:01 --> 00:02\nHello"), None);
        assert_eq!(vtt("WEBVTTX\n\n00:00:01.000 --> 00:00:02.000\nHello"), None);
        assert_eq!(vtt(""), None);
    }

    #[test]
    fn a_cue_with_an_id_a_note_and_windows_line_ends_is_read() {
        let text = "\u{feff}WEBVTT - meeting\r\n\r\nNOTE made by a tool\r\n\r\n\
            3f2a-01\r\n00:01:02.500 --> 00:01:04.000 align:start\r\n<v Sam>First line\r\nsecond line</v>\r\n";
        assert_eq!(
            vtt(text).unwrap(),
            [turn("Sam", 62_500, "First line second line")]
        );
    }

    #[test]
    fn a_cue_that_names_nobody_keeps_its_words_and_is_never_joined_to_another() {
        let text =
            "WEBVTT\n\n00:01.000 --> 00:02.000\nHello there\n\n00:02.000 --> 00:03.000\nAnd again";
        let turns = vtt(text).unwrap();
        assert_eq!(turns.len(), 2);
        assert_eq!(
            (turns[0].speaker.as_deref(), turns[0].start_ms),
            (None, Some(1000))
        );
        assert_eq!(written(&turns), "Hello there\nAnd again");
    }

    #[test]
    fn markup_is_dropped_and_references_are_read_as_what_they_stand_for() {
        let text = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n\
            <v.loud O&apos;Neil, Dana><i>R&amp;D</i> is <00:00:01.500>at 5 &lt; 6 &amp; rising</v>";
        assert_eq!(
            vtt(text).unwrap(),
            [turn("O'Neil, Dana", 1000, "R&D is at 5 < 6 & rising")]
        );
    }

    #[test]
    fn two_voices_in_one_cue_are_two_turns() {
        let text = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<v Ann>Ready?</v> <v Ben>Yes.</v>";
        let turns = vtt(text).unwrap();
        assert_eq!(written(&turns), "Ann: Ready?\nBen: Yes.");
    }

    #[test]
    fn a_kept_line_reads_back_as_who_said_what() {
        let nobody = |text: &str| Turn {
            speaker: None,
            start_ms: None,
            text: text.into(),
        };
        let turns = [
            turn("O'Neil, Dana", 0, "Note: we ship on the ninth."),
            nobody("And again"),
            nobody("Note: bring laptops"),
            nobody(": odd, but said"),
            nobody("Why now? Reason: the audit."),
        ];
        let kept = written(&turns);
        let back: Vec<_> = kept.lines().map(super::turn).collect();
        let was = turns
            .iter()
            .map(|turn| (turn.speaker.as_deref(), turn.text.as_str()));
        assert_eq!(back, was.collect::<Vec<_>>());
    }

    #[test]
    fn a_transcript_is_kept_as_a_line_to_a_turn() {
        let turns = vtt(TEAMS).unwrap();
        assert!(written(&turns).starts_with("Alex Morgan: Good morning, everyone."));
        assert_eq!(written(&turns).lines().count(), 3);
    }
}
