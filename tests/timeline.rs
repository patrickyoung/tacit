use std::collections::{BTreeMap, BTreeSet};
use tacit::{
    artifact::{ArtifactEvent, Node, Op, Question},
    model::{Role, Session},
    session_event::SessionEvent,
    timeline::{Event, Journal, Projection, VERSION},
};

#[test]
fn live_content_equals_replay_without_any_presentation_track() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    journal
        .append(
            10,
            Event::SessionChanged {
                change: SessionEvent::capture(
                    &journal.projection.session,
                    "First thought. Another idea.",
                ),
            },
        )
        .unwrap();
    let first = journal.projection.clone();
    journal
        .append(
            20,
            Event::SessionChanged {
                change: SessionEvent::Split {
                    source_id: 1,
                    original: "First thought. Another idea.".into(),
                    chunks: vec!["First thought. ".into(), "Another idea.".into()],
                },
            },
        )
        .unwrap();
    assert_eq!(journal.projection.splits[0].thought_ids, vec![1, 2]);
    journal
        .append(
            30,
            Event::SessionChanged {
                change: SessionEvent::PlacementCorrected {
                    id: 2,
                    role: Role::Question,
                    category: None,
                },
            },
        )
        .unwrap();
    let corrected = journal.projection.clone();
    journal
        .append(
            40,
            Event::SessionChanged {
                change: SessionEvent::Removed { id: 1 },
            },
        )
        .unwrap();
    journal
        .append(
            50,
            Event::SessionChanged {
                change: SessionEvent::Restored {
                    session: Box::new(corrected.session.clone()),
                    reason: "undo".into(),
                },
            },
        )
        .unwrap();
    // A renderer's opaque state cannot change the shared content, even when unknown to Rune.
    let content = serde_json::to_value(journal.projection.content()).unwrap();
    journal
        .append(
            60,
            Event::Presentation {
                renderer: "future-3d".into(),
                version: 99,
                state: serde_json::json!({"camera": [1,2,3]}),
            },
        )
        .unwrap();
    assert_eq!(
        serde_json::to_value(journal.projection.content()).unwrap(),
        content
    );
    assert!(content.get("presentations").is_none());
    assert!(
        !journal
            .projection
            .presentations
            .contains_key(tacit::timeline::RENDERER)
    );
    assert_eq!(journal.at(15).unwrap(), first);
    assert_eq!(journal.at(30).unwrap(), corrected);
    let expected = journal.projection.clone();
    drop(journal);
    let loaded = Journal::read(&path).unwrap();
    assert_eq!(loaded.projection, expected);
    assert_eq!(loaded.at(60).unwrap(), expected);
    assert!(
        !loaded
            .entries
            .iter()
            .any(|e| matches!(e.event, Event::Scene { .. }))
    );
}

#[test]
fn invalid_event_is_atomic_and_pins_survive_organization() {
    let mut p = Projection {
        session: Session::demo(),
        ..Default::default()
    };
    p.apply(&Event::SessionChanged {
        change: SessionEvent::PlacementCorrected {
            id: 1,
            role: Role::Tension,
            category: None,
        },
    })
    .unwrap();
    let before = p.clone();
    assert!(
        p.apply(&Event::SessionChanged {
            change: SessionEvent::Split {
                source_id: 1,
                original: p.session.thoughts[0].text.clone(),
                chunks: vec!["rewritten".into()]
            }
        })
        .is_err()
    );
    assert_eq!(p, before);
    let interpretation = tacit::model::Interpretation {
        categories: vec![],
        title: "A new reading".into(),
        narrative: "Original words, revised organization".into(),
        assignments: p
            .session
            .thoughts
            .iter()
            .map(|t| tacit::model::Assignment {
                concept: t.concept.clone(),
                id: t.id,
                role: Role::Observation,
                category: None,
            })
            .collect(),
        relationships: vec![],
    };
    p.apply(&Event::SessionChanged {
        change: SessionEvent::Organized {
            interpretation,
            pass: "review".into(),
        },
    })
    .unwrap();
    assert_eq!(p.session.thoughts[0].role, Role::Tension);
    assert!(p.session.thoughts[0].pinned);
}

#[test]
fn timeline_version_is_independent_of_renderer_version() {
    let mut p = Projection::default();
    p.apply(&Event::Opened {
        version: VERSION,
        renderer: "a-renderer-we-have-never-seen".into(),
        origin_unix_ms: 0,
    })
    .unwrap();
    assert!(
        p.apply(&Event::Opened {
            version: VERSION + 1,
            renderer: "anything".into(),
            origin_unix_ms: 0
        })
        .is_err()
    );
    let legacy = tacit::presentation::Scene {
        session: Session::demo(),
        draft: "Unfinished".into(),
        ..Default::default()
    };
    p.apply(&Event::Opened {
        version: 1,
        renderer: tacit::timeline::RENDERER.into(),
        origin_unix_ms: 0,
    })
    .unwrap();
    p.apply(&Event::Scene {
        reason: "legacy".into(),
        scene: Box::new(legacy.clone()),
    })
    .unwrap();
    assert_eq!(p.session, legacy.session);
    assert_eq!(p.scene(), legacy);
}

#[test]
fn checkpoint_seeks_match_full_reduction_including_same_timestamp_events() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    for n in 0..150 {
        journal
            .append(
                n / 3 + 1,
                Event::SessionChanged {
                    change: SessionEvent::capture(
                        &journal.projection.session,
                        &format!("Thought {n}"),
                    ),
                },
            )
            .unwrap();
    }
    drop(journal);
    let journal = Journal::read(&path).unwrap();
    for at in [0, 1, 20, 21, 22, 42, 43, 50, 999] {
        let mut expected = Projection::default();
        for entry in journal.entries.iter().filter(|e| e.at_ms <= at) {
            expected.apply(&entry.event).unwrap();
        }
        assert_eq!(journal.at(at).unwrap(), expected);
    }
}

#[test]
fn undo_does_not_reuse_historical_thought_ids() {
    let mut p = Projection::default();
    let initial = p.session.clone();
    p.apply(&Event::SessionChanged {
        change: SessionEvent::capture(&p.session, "Original"),
    })
    .unwrap();
    p.apply(&Event::SessionChanged {
        change: SessionEvent::Restored {
            session: Box::new(initial),
            reason: "undo".into(),
        },
    })
    .unwrap();
    p.apply(&Event::SessionChanged {
        change: SessionEvent::capture(&p.session, "Different thought"),
    })
    .unwrap();
    assert_eq!(p.session.thoughts[0].id, 2);
}

#[test]
fn rune_can_adapt_content_authored_without_a_rune_presentation() {
    let mut session = Session::default();
    session.categories.push(tacit::model::Category {
        parent: None,
        id: "learning".into(),
        name: "Learning".into(),
        motif: None,
        illustration: None,
    });
    let mut p = Projection {
        session,
        ..Default::default()
    };
    p.apply(&Event::ArtworkAvailable {
        artwork: tacit::timeline::SessionArtwork {
            mural: None,
            scope: tacit::timeline::ArtworkScope::Theme,
            theme: "learning".into(),
            fingerprint: "first".into(),
            asset: "first.png".into(),
        },
    })
    .unwrap();
    p.apply(&Event::ArtworkAvailable {
        artwork: tacit::timeline::SessionArtwork {
            mural: None,
            scope: tacit::timeline::ArtworkScope::Theme,
            theme: "learning".into(),
            fingerprint: "second".into(),
            asset: "second.png".into(),
        },
    })
    .unwrap();
    let scene = p.scene();
    assert_eq!(scene.session, p.session);
    assert_eq!(scene.artwork.len(), 1);
    assert_eq!(scene.artwork[0].asset, "second.png");
    assert_eq!(scene.artwork[0].key, "theme-learning");
    assert_eq!(p.artwork.len(), 2); // History remains available to other renderers.
}

#[test]
fn transactions_are_atomic_and_presentation_pins_the_displayed_revision_and_clock() {
    let dir = tempfile::tempdir().unwrap();
    let mut j = Journal::open(&dir.path().join("session.json"), Session::default()).unwrap();
    let mut scene = j.projection.scene();
    scene.render_time = Some(0.25);
    j.present_scene(250, scene.clone()).unwrap();
    let before = j.projection.clone();
    let count = j.entries.len();
    let capture = Event::SessionChanged {
        change: SessionEvent::capture(&j.projection.session, "New thought"),
    };
    assert!(
        j.append(
            300,
            Event::Transaction {
                events: vec![
                    capture.clone(),
                    Event::Transcript {
                        recording: "missing".into(),
                        text: "no audio".into(),
                        cues: vec![]
                    }
                ]
            }
        )
        .is_err()
    );
    assert_eq!(j.projection, before);
    assert_eq!(j.entries.len(), count);
    j.append(300, capture).unwrap();
    assert_eq!(j.at(350).unwrap().session.thoughts.len(), 1);
    let original = j.replay_scene_at(350).unwrap();
    assert!(original.session.thoughts.is_empty()); // Not displayed until the next presentation.
    assert_eq!(original.render_time, Some(0.25));
    scene.session = j.projection.session.clone();
    scene.render_time = Some(0.4);
    j.present_scene(400, scene).unwrap();
    assert_eq!(j.replay_scene_at(450).unwrap().session.thoughts.len(), 1);
    assert_eq!(j.replay_scene_at(450).unwrap().render_time, Some(0.4));
    j.validate_replay().unwrap();
}

/// One pixel as a PNG, the way a frame of an older session's recording was kept.
fn one_pixel_png(rgba: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgba).unwrap();
    drop(writer);
    out
}
#[test]
fn pixel_transactions_preserve_presentation_format_and_roll_back_invalid_frames() {
    use tacit::timeline::{PixelFrame, RENDERER, content_hash};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::demo()).unwrap();
    let mut scene = journal.projection.scene();
    scene.draft = "Not yet captured".into();
    scene.render_time = Some(1.25);
    scene.session_title = "A saved map".into();
    let expected = scene.presentation_value().unwrap();
    let png = one_pixel_png([12, 34, 56, 255]);
    let frame = PixelFrame {
        asset: journal.import_bytes(&png, "png").unwrap(),
        width: 1,
        height: 1,
        scale: 2.0,
        content_hash: content_hash(&scene.session).unwrap(),
    };
    let before = journal.projection.clone();
    let count = journal.entries.len();
    let log = journal.root.join("events.jsonl");
    let bytes = std::fs::read(&log).unwrap();
    let mut invalid = frame.clone();
    invalid.content_hash = "stale content".into();
    assert!(
        journal
            .present_pixels(1250, scene.clone(), invalid)
            .is_err()
    );
    assert_eq!(journal.projection, before);
    assert_eq!(journal.entries.len(), count);
    assert_eq!(std::fs::read(&log).unwrap(), bytes);

    journal
        .present_pixels(1250, scene.clone(), frame.clone())
        .unwrap();
    assert_eq!(journal.entries.len(), count + 1);
    assert_eq!(journal.projection.presentations[RENDERER].state, expected);
    assert_eq!(journal.projection.pixel_frame, Some(frame));
    assert_eq!(journal.projection.replay_scene().unwrap(), scene);
    let loaded = Journal::read(&path).unwrap();
    assert_eq!(loaded.projection, journal.projection);
    assert_eq!(loaded.replay_scene_at(1250).unwrap(), scene);
    loaded.validate_replay().unwrap();
}

#[test]
fn strict_replay_rejects_missing_or_incompatible_presentation_instead_of_inventing_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut j = Journal::open(&dir.path().join("session.json"), Session::demo()).unwrap();
    assert!(j.validate_replay().is_err());
    assert!(j.replay_scene_at(0).is_err());
    j.append(
        10,
        Event::Presentation {
            renderer: tacit::timeline::RENDERER.into(),
            version: 999,
            state: serde_json::json!({}),
        },
    )
    .unwrap();
    assert!(j.validate_replay().is_err());
}

#[test]
fn concepts_replay_with_original_words_and_split_invalidates_old_label() {
    use tacit::model::{Assignment, Interpretation};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut j = Journal::open(&path, Session::default()).unwrap();
    let original = "Meetings take all day. Hosting costs doubled.";
    j.append(
        1,
        Event::SessionChanged {
            change: SessionEvent::capture(&j.projection.session, original),
        },
    )
    .unwrap();
    j.append(
        2,
        Event::SessionChanged {
            change: SessionEvent::Organized {
                interpretation: Interpretation {
                    title: "Operating pressures".into(),
                    narrative: "Time and cost pressures [1].".into(),
                    categories: vec![],
                    relationships: vec![],
                    assignments: vec![Assignment {
                        id: 1,
                        role: Role::Observation,
                        category: None,
                        concept: Some("Time and cost pressures".into()),
                    }],
                },
                pass: "review".into(),
            },
        },
    )
    .unwrap();
    j.append(
        3,
        Event::SessionChanged {
            change: SessionEvent::Split {
                source_id: 1,
                original: original.into(),
                chunks: vec![
                    "Meetings take all day. ".into(),
                    "Hosting costs doubled.".into(),
                ],
            },
        },
    )
    .unwrap();
    drop(j);
    let j = Journal::read(&path).unwrap();
    let before = j.at(2).unwrap();
    assert_eq!(
        before.session.thoughts[0].map_label(),
        "Time and cost pressures"
    );
    assert_eq!(before.session.thoughts[0].text, original);
    let after = j.at(3).unwrap();
    assert_eq!(after.session.thoughts.len(), 2);
    assert!(after.session.thoughts.iter().all(|t| t.concept.is_none()));
}

#[test]
fn whole_map_artwork_has_portable_scope_and_cannot_replace_a_same_named_theme() {
    use tacit::timeline::{ArtworkScope, SessionArtwork};
    let mut p = Projection::default();
    p.session.categories.push(tacit::model::Category {
        id: "map-synthesis".into(),
        name: "Map synthesis".into(),
        parent: None,
        motif: None,
        illustration: None,
    });
    for (scope, asset) in [
        (ArtworkScope::Theme, "theme.png"),
        (ArtworkScope::Map, "central.png"),
    ] {
        p.apply(&Event::ArtworkAvailable {
            artwork: SessionArtwork {
                mural: None,
                scope,
                theme: "map-synthesis".into(),
                fingerprint: asset.into(),
                asset: asset.into(),
            },
        })
        .unwrap();
    }
    let scene = p.scene();
    assert_eq!(
        scene
            .artwork
            .iter()
            .find(|a| a.key == "theme-map-synthesis")
            .unwrap()
            .asset,
        "theme.png"
    );
    assert_eq!(
        scene
            .artwork
            .iter()
            .find(|a| a.key == "map-synthesis")
            .unwrap()
            .asset,
        "central.png"
    );
    let legacy: SessionArtwork =
        serde_json::from_str(r#"{"theme":"time","fingerprint":"old","asset":"old.png"}"#).unwrap();
    assert_eq!(legacy.scope, ArtworkScope::Theme);
    assert!(serde_json::to_value(legacy).unwrap().get("scope").is_none());
}

#[test]
fn a_dropped_file_replays_from_the_journal_without_being_read_again() {
    use tacit::{ingest::Kind, timeline::Attachment};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    let before = serde_json::to_value(journal.projection.content()).unwrap();
    assert!(
        before.get("attachments").is_none() && before.get("attachment_links").is_none(),
        "a session with no files reads as it did before files could be dropped"
    );
    let source = dir.path().join("Plan.PDF");
    std::fs::write(&source, b"%PDF-1.4 not really").unwrap();
    // A file that may not be written to is kept like any other.
    let mut permissions = std::fs::metadata(&source).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&source, permissions).unwrap();
    let asset = tacit::timeline::store(&journal.root.join("media"), &source, "pdf").unwrap();
    assert_eq!(
        asset,
        format!("{}.pdf", blake3::hash(b"%PDF-1.4 not really").to_hex())
    );
    // The same contents are kept once, whatever the file was called.
    let again = dir.path().join("copy.pdf");
    std::fs::copy(&source, &again).unwrap();
    assert_eq!(
        tacit::timeline::store(&journal.root.join("media"), &again, "pdf").unwrap(),
        asset
    );
    assert_eq!(
        std::fs::read_dir(journal.root.join("media"))
            .unwrap()
            .count(),
        1
    );
    let attachment = Attachment {
        id: "attachment-1".into(),
        name: "Plan.PDF".into(),
        kind: Kind::Pdf,
        asset,
    };
    journal
        .append(
            10,
            Event::AttachmentSaved {
                attachment: attachment.clone(),
            },
        )
        .unwrap();
    // Read, captured and linked together, or not at all.
    assert!(
        journal
            .append(
                15,
                Event::Transaction {
                    events: vec![
                        Event::AttachmentRead {
                            attachment: "attachment-1".into(),
                            text: "We ship in March.".into(),
                        },
                        Event::AttachmentLinked {
                            attachment: "attachment-9".into(),
                            thought_id: 1,
                        },
                    ],
                },
            )
            .is_err()
    );
    assert!(journal.projection.readings.is_empty());
    journal
        .append(
            20,
            Event::Transaction {
                events: vec![
                    Event::AttachmentRead {
                        attachment: "attachment-1".into(),
                        text: "We ship in March.".into(),
                    },
                    Event::SessionChanged {
                        change: SessionEvent::capture(
                            &journal.projection.session,
                            "We ship in March.",
                        ),
                    },
                    Event::AttachmentLinked {
                        attachment: "attachment-1".into(),
                        thought_id: 1,
                    },
                ],
            },
        )
        .unwrap();
    for refused in [
        Event::AttachmentSaved {
            attachment: attachment.clone(),
        },
        Event::AttachmentSaved {
            attachment: Attachment {
                id: "attachment-2".into(),
                asset: "../outside.pdf".into(),
                ..attachment.clone()
            },
        },
        Event::AttachmentRead {
            attachment: "attachment-2".into(),
            text: "Words from nowhere.".into(),
        },
    ] {
        assert!(journal.append(30, refused).is_err());
    }
    let original = journal.original(&attachment).unwrap();
    // An original may be removed to save space: the journal holds what it said.
    std::fs::remove_file(original).unwrap();
    let replayed = Journal::read(&path).unwrap();
    assert_eq!(replayed.projection, journal.projection);
    assert_eq!(replayed.projection.attachments, vec![attachment.clone()]);
    assert_eq!(
        &*replayed.projection.readings["attachment-1"],
        "We ship in March."
    );
    assert_eq!(replayed.projection.attachment_links["attachment-1"], 1);
    assert_eq!(
        replayed.projection.session.thoughts[0].text,
        "We ship in March."
    );
    assert_eq!(replayed.original(&attachment), None);
    let content = serde_json::to_value(replayed.projection.content()).unwrap();
    assert_eq!(content["attachments"][0]["kind"], "pdf");
    assert_eq!(content["attachment_links"]["attachment-1"], 1);
}

fn task(id: &str, label: &str, cites: &[u64]) -> Op {
    Op::Add(Node {
        id: id.into(),
        kind: "task".into(),
        label: label.into(),
        cites: cites.to_vec(),
        ..Default::default()
    })
}
fn plan_changed(change: ArtifactEvent) -> Event {
    Event::ArtifactChanged {
        artifact: "plan".into(),
        change,
    }
}
fn plan_built(ops: Vec<Op>, seen: u64) -> Event {
    plan_changed(ArtifactEvent::Built {
        expert: "planner".into(),
        method: 1,
        ops,
        seen,
        note: String::new(),
    })
}
fn plan_guided(instruction: &str, ops: Vec<Op>) -> Event {
    plan_changed(ArtifactEvent::Guided {
        expert: "planner".into(),
        method: 1,
        instruction: instruction.into(),
        ops,
        note: String::new(),
    })
}

#[test]
fn an_artifact_replays_from_the_journal_and_leaves_the_conversation_alone() {
    use tacit::timeline::content_hash;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    for (at, said) in [
        (10, "Open the shop in December."),
        (20, "Sam signs the lease first."),
    ] {
        journal
            .append(
                at,
                Event::SessionChanged {
                    change: SessionEvent::capture(&journal.projection.session, said),
                },
            )
            .unwrap();
    }
    let talk = journal.projection.clone();
    // Without an artifact the shared content is what it always was.
    let content = serde_json::to_value(talk.content()).unwrap();
    assert!(content.get("artifacts").is_none());

    journal
        .append(
            30,
            plan_built(vec![task("open-shop", "Open the shop", &[1])], 2),
        )
        .unwrap();
    let first = journal.projection.clone();
    journal
        .append(
            40,
            plan_built(vec![task("sign-lease", "Sign the lease", &[2])], 3),
        )
        .unwrap();
    let second = journal.projection.clone();
    assert_eq!(second.artifacts["plan"].expert, "planner");
    assert_eq!(second.artifacts["plan"].nodes.len(), 2);
    assert_eq!(second.artifacts["plan"].seen, 3);

    // The plan sits beside the conversation: the session is as it was, and so is everything
    // else a renderer is given.
    assert_eq!(second.session, talk.session);
    assert_eq!(
        content_hash(&second.session).unwrap(),
        content_hash(&talk.session).unwrap()
    );
    let mut with = serde_json::to_value(second.content()).unwrap();
    let plan = &with["artifacts"]["plan"];
    assert_eq!(plan["nodes"][0]["label"], "Open the shop");
    assert_eq!(plan["nodes"][1]["cites"], serde_json::json!([2]));
    with.as_object_mut().unwrap().remove("artifacts");
    assert_eq!(with, content);

    // Undo puts a snapshot back, and what the plan had read with it. Discarding leaves none.
    let snapshot = Box::new((*first.artifacts["plan"]).clone());
    journal
        .append(
            50,
            plan_changed(ArtifactEvent::Restored {
                artifact: Some(snapshot),
                reason: "undo".into(),
            }),
        )
        .unwrap();
    assert_eq!(journal.projection, first);
    journal
        .append(
            60,
            plan_changed(ArtifactEvent::Restored {
                artifact: None,
                reason: "discard".into(),
            }),
        )
        .unwrap();
    assert_eq!(journal.projection, talk);

    assert_eq!(journal.at(25).unwrap(), talk);
    assert_eq!(journal.at(35).unwrap(), first);
    assert_eq!(journal.at(45).unwrap(), second);
    assert_eq!(journal.at(55).unwrap(), first);
    let count = journal.entries.len();
    drop(journal);
    let loaded = Journal::read(&path).unwrap();
    assert_eq!(loaded.entries.len(), count);
    assert_eq!(loaded.projection, talk);
    assert_eq!(loaded.at(35).unwrap(), first);
    assert_eq!(loaded.at(45).unwrap(), second);
}

#[test]
fn an_invalid_artifact_event_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    journal
        .append(
            10,
            plan_built(vec![task("open-shop", "Open the shop", &[])], 5),
        )
        .unwrap();
    let before = journal.projection.clone();
    let count = journal.entries.len();
    let log = journal.root.join("events.jsonl");
    let bytes = std::fs::read(&log).unwrap();
    let gone = Op::Remove { id: "gone".into() };
    let by = |artifact: &str, expert: &str| Event::ArtifactChanged {
        artifact: artifact.into(),
        change: ArtifactEvent::Built {
            expert: expert.into(),
            method: 1,
            ops: vec![],
            seen: 5,
            note: String::new(),
        },
    };
    let invalid = [
        // The ID is taken by another node.
        plan_built(vec![task("open-shop", "Open a shop", &[])], 5),
        // One edit that cannot apply refuses the edits around it.
        plan_built(vec![task("hire", "Hire staff", &[]), gone.clone()], 6),
        plan_built(vec![task("Hire Staff", "Hire staff", &[])], 6),
        // A build never reads less than the one before.
        plan_built(vec![], 4),
        by("plan", "process-designer"),
        by("The Plan", "planner"),
        // An instruction is journaled as it was given, with edits that fit.
        plan_guided(" Sam opens the shop. ", vec![]),
        plan_guided("Sam opens the shop.", vec![gone.clone()]),
        // Only a build makes an artifact: an instruction changes one that is there.
        Event::ArtifactChanged {
            artifact: "process".into(),
            change: ArtifactEvent::Guided {
                expert: "process-designer".into(),
                method: 1,
                instruction: "Start with the order.".into(),
                ops: vec![],
                note: String::new(),
            },
        },
    ];
    for event in invalid {
        assert!(journal.append(20, event.clone()).is_err(), "{event:?}");
        // In a transaction it takes the valid events with it.
        let capture = Event::SessionChanged {
            change: SessionEvent::capture(&journal.projection.session, "A thought"),
        };
        let events = vec![capture, event];
        assert!(journal.append(20, Event::Transaction { events }).is_err());
        assert_eq!(journal.projection, before);
        assert_eq!(journal.entries.len(), count);
    }
    assert_eq!(std::fs::read(&log).unwrap(), bytes);

    // A projection reduced on its own, as another renderer would, is as careful.
    let mut p = before.clone();
    let turn = plan_built(vec![task("hire", "Hire staff", &[]), gone], 6);
    assert!(p.apply(&turn).is_err());
    assert_eq!(p, before);
    drop(journal);
    assert_eq!(Journal::read(&path).unwrap().projection, before);
}

#[test]
fn checkpoint_seeks_match_full_reduction_of_artifact_events() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    for n in 0..150u64 {
        let thought = n / 3 + 1;
        let event = match n % 3 {
            0 => Event::SessionChanged {
                change: SessionEvent::capture(
                    &journal.projection.session,
                    &format!("Thought {thought}"),
                ),
            },
            1 => {
                let id = format!("task-{thought}");
                let label = format!("Task {thought}");
                plan_built(vec![task(&id, &label, &[thought])], thought + 1)
            }
            _ => {
                let title = format!("A plan of {thought} tasks");
                plan_built(vec![Op::Title { title }], thought + 1)
            }
        };
        journal.append(thought, event).unwrap();
    }
    assert_eq!(journal.projection.artifacts["plan"].nodes.len(), 50);
    let live: Vec<Projection> = [0, 1, 20, 21, 22, 42, 43, 50, 999]
        .into_iter()
        .map(|at| journal.at(at).unwrap())
        .collect();
    drop(journal);
    let journal = Journal::read(&path).unwrap();
    for (at, live) in [0, 1, 20, 21, 22, 42, 43, 50, 999].into_iter().zip(live) {
        let mut expected = Projection::default();
        for entry in journal.entries.iter().filter(|e| e.at_ms <= at) {
            expected.apply(&entry.event).unwrap();
        }
        assert_eq!(journal.at(at).unwrap(), expected);
        assert_eq!(live, expected);
    }
}

/// The journal's hash check serialises each parsed event again, so this line is the format.
#[test]
fn an_artifact_event_is_journaled_as_the_same_bytes_for_good() {
    let journaled = r#"{"type":"artifact_changed","artifact":"plan","change":{"kind":"built","expert":"planner","method":1,"ops":[{"op":"add","id":"open-shop","kind":"task","label":"Open the shop","cites":[1]}],"seen":2,"note":""}}"#;
    let event: Event = serde_json::from_str(journaled).unwrap();
    assert_eq!(
        event,
        plan_built(vec![task("open-shop", "Open the shop", &[1])], 2)
    );
    assert_eq!(serde_json::to_string(&event).unwrap(), journaled);

    let journaled = r#"{"type":"artifact_changed","artifact":"plan","change":{"kind":"guided","expert":"planner","method":1,"instruction":"Sam opens the shop.","ops":[{"op":"keep","id":"open-shop","parts":["label"]}],"note":"Kept"}}"#;
    let event: Event = serde_json::from_str(journaled).unwrap();
    let keep = Op::Keep {
        id: "open-shop".into(),
        parts: BTreeSet::from(["label".to_string()]),
    };
    let change = ArtifactEvent::Guided {
        expert: "planner".into(),
        method: 1,
        instruction: "Sam opens the shop.".into(),
        ops: vec![keep],
        note: "Kept".into(),
    };
    assert_eq!(event, plan_changed(change));
    assert_eq!(serde_json::to_string(&event).unwrap(), journaled);
}

#[test]
fn an_instruction_replays_from_the_journal_with_what_it_decided() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    journal
        .append(
            10,
            Event::SessionChanged {
                change: SessionEvent::capture(&journal.projection.session, "Sign the lease."),
            },
        )
        .unwrap();
    journal
        .append(
            20,
            plan_built(vec![task("sign-lease", "Sign the lease", &[1])], 2),
        )
        .unwrap();
    let built = journal.projection.clone();

    let told = "Sam signs the lease.";
    let owner = Op::Edit {
        id: "sign-lease".into(),
        kind: None,
        label: None,
        body: None,
        attrs: BTreeMap::from([("owner".to_string(), "Sam".to_string())]),
        cites: None,
        follows: None,
    };
    let keep = Op::Keep {
        id: "sign-lease".into(),
        parts: BTreeSet::from(["owner".to_string()]),
    };
    journal
        .append(30, plan_guided(told, vec![owner, keep]))
        .unwrap();
    let guided = journal.projection.clone();
    let plan = &guided.artifacts["plan"];
    let lease = plan.node("sign-lease").unwrap();
    assert_eq!(lease.attrs["owner"], "Sam");
    assert_eq!(lease.kept, BTreeSet::from(["owner".to_string()]));
    assert_eq!(plan.directions, [told]);
    // Nothing was read and nothing was said: the plan is as far along as it was.
    assert_eq!(plan.seen, 2);
    assert_eq!(guided.session, built.session);

    drop(journal);
    let loaded = Journal::read(&path).unwrap();
    assert_eq!(loaded.projection, guided);
    assert_eq!(loaded.at(25).unwrap(), built);
    assert_eq!(loaded.at(35).unwrap(), guided);
}

#[test]
fn what_follows_a_note_replays_from_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.json");
    let mut journal = Journal::open(&path, Session::default()).unwrap();
    journal
        .append(
            10,
            Event::SessionChanged {
                change: SessionEvent::capture(&journal.projection.session, "Open the shop."),
            },
        )
        .unwrap();
    // Nobody said to insure the shop: a note the user keeps calls for it, and the journal
    // holds the id it is filed under.
    let insure = Op::Add(Node {
        id: "insure".into(),
        kind: "task".into(),
        label: "Take out insurance".into(),
        follows: vec!["k4d1aa".into()],
        ..Default::default()
    });
    let who = Op::Ask(Question {
        id: "who-insures".into(),
        about: vec!["insure".into()],
        text: "Who takes out the insurance?".into(),
        cites: vec![],
        follows: vec!["k4d1aa".into()],
    });
    let ops = vec![task("open-shop", "Open the shop", &[1]), insure, who];
    journal.append(20, plan_built(ops, 2)).unwrap();
    let built = journal.projection.clone();
    let plan = &built.artifacts["plan"];
    assert_eq!(plan.node("insure").unwrap().follows, ["k4d1aa"]);
    assert!(plan.node("insure").unwrap().cites.is_empty());
    assert!(plan.node("open-shop").unwrap().follows.is_empty());
    assert_eq!(plan.questions[0].follows, ["k4d1aa"]);

    // A later edit says anew which notes the node follows.
    let more = Op::Edit {
        id: "insure".into(),
        kind: None,
        label: None,
        body: None,
        attrs: BTreeMap::new(),
        cites: None,
        follows: Some(vec!["k4d1aa".into(), "k9e0b2".into()]),
    };
    journal.append(30, plan_built(vec![more], 2)).unwrap();
    let grown = journal.projection.clone();
    let follows = &grown.artifacts["plan"].node("insure").unwrap().follows;
    assert_eq!(follows, &["k4d1aa", "k9e0b2"]);

    // Reading the journal checks each event against its hash by writing it out again: what
    // follows a note is written as it was, and what follows none is written as it always was.
    let saved = std::fs::read_to_string(journal.root.join("events.jsonl")).unwrap();
    drop(journal);
    assert_eq!(saved.matches(r#""follows":["k4d1aa"]"#).count(), 2);
    assert_eq!(saved.matches(r#""follows":["k4d1aa","k9e0b2"]"#).count(), 1);
    assert_eq!(saved.matches("follows").count(), 3);
    let loaded = Journal::read(&path).unwrap();
    assert_eq!(loaded.projection, grown);
    assert_eq!(loaded.at(25).unwrap(), built);
}
