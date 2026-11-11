use libreomr::{beams, model::*, musicxml};

fn score(values: &[Duration]) -> Score {
    let mut score = Score {
        staves: vec![Staff {
            lines: [60.0, 72.0, 84.0, 96.0, 108.0],
            left: 20.0,
            right: 600.0,
            header: StaffHeader {
                clef: Clef::Treble,
                key_signature: Some(KeySignature { fifths: 0 }),
                time_signature: Some(TimeSignature::Common),
                ..Default::default()
            },
        }],
        ..Default::default()
    };
    for (i, &duration) in values.iter().enumerate() {
        let index = score.add_note(100.0 + i as f32 * 80.0, 96.0).unwrap();
        let note = &mut score.notes[index];
        note.duration = duration;
        note.beam = if i == 0 {
            BeamState::Begin
        } else if i + 1 == values.len() {
            BeamState::End
        } else {
            BeamState::Continue
        };
    }
    score
}

#[test]
fn beam_choices_roundtrip_and_legacy_notes_default_to_single() {
    let mut score = score(&[Duration::Eighth; 4]);
    for (note, state) in score.notes.iter_mut().zip(BeamState::ALL) {
        note.beam = state;
    }
    let data = serde_json::to_value(&score).unwrap();
    let restored: Score = serde_json::from_value(data.clone()).unwrap();
    restored.validate().unwrap();
    assert_eq!(
        restored.notes.iter().map(|n| n.beam).collect::<Vec<_>>(),
        BeamState::ALL
    );
    let mut legacy = data;
    for note in legacy["notes"].as_array_mut().unwrap() {
        note.as_object_mut().unwrap().remove("beam");
    }
    let legacy: Score = serde_json::from_value(legacy).unwrap();
    assert!(legacy.notes.iter().all(|n| n.beam == BeamState::Single));
}

#[test]
fn export_preserves_primary_beams_and_mixed_secondary_levels() {
    let score = score(&[
        Duration::Sixteenth,
        Duration::Eighth,
        Duration::ThirtySecond,
        Duration::ThirtySecond,
    ]);
    let xml = musicxml::export(&score, "Beams").unwrap().xml;
    let notes: Vec<_> = xml
        .split("<note>")
        .skip(1)
        .map(|n| n.split("</note>").next().unwrap())
        .collect();
    assert_eq!(notes.len(), 4);
    for (note, value) in notes.iter().zip(["begin", "continue", "continue", "end"]) {
        assert!(
            note.contains(&format!("<beam number=\"1\">{value}</beam>")),
            "{note}"
        );
    }
    assert!(notes[0].contains("<beam number=\"2\">forward hook</beam>"));
    assert!(!notes[1].contains("<beam number=\"2\">"));
    for level in [2, 3] {
        assert!(notes[2].contains(&format!("<beam number=\"{level}\">begin</beam>")));
        assert!(notes[3].contains(&format!("<beam number=\"{level}\">end</beam>")));
    }
    let score = score_with_backward_hooks();
    let xml = musicxml::export(&score, "Hooks").unwrap().xml;
    for level in [2, 3, 4] {
        assert!(xml.contains(&format!("<beam number=\"{level}\">backward hook</beam>")));
    }
}

fn score_with_backward_hooks() -> Score {
    score(&[Duration::Eighth, Duration::SixtyFourth])
}

#[test]
fn groups_stop_at_bars_rests_single_notes_and_incomplete_edits() {
    let original = score(&[Duration::Eighth; 3]);
    assert_eq!(beams::groups(&original, 0).len(), 1);
    let mut changed = original.clone();
    changed.barlines.push(Barline {
        staff: 0,
        x: 140.0,
        kind: BarlineKind::Single,
        confirmed: true,
    });
    assert!(beams::groups(&changed, 0).is_empty());
    let mut changed = original.clone();
    changed.add_rest(140.0, 84.0, Duration::Eighth);
    assert!(beams::groups(&changed, 0).is_empty());
    changed.rests[0].voice = 2;
    assert_eq!(beams::groups(&changed, 0).len(), 1);
    for state in [BeamState::Single, BeamState::Begin, BeamState::End] {
        let mut changed = original.clone();
        changed.notes[1].beam = state;
        let groups = beams::groups(&changed, 0);
        if state == BeamState::Single {
            assert!(groups.is_empty());
        } else {
            assert_eq!(groups[0].chords.len(), 2);
        }
    }
    let mut changed = original.clone();
    changed.notes[2].beam = BeamState::Continue;
    assert!(beams::groups(&changed, 0).is_empty());
    assert!(
        !musicxml::export(&changed, "Incomplete")
            .unwrap()
            .xml
            .contains("<beam ")
    );
    changed.notes[2].beam = BeamState::End;
    changed.notes[1].duration = Duration::Quarter;
    assert!(beams::groups(&changed, 0).is_empty());
}

#[test]
fn chords_and_parallel_voices_keep_independent_beam_groups() {
    let mut score = score(&[Duration::Sixteenth; 3]);
    for i in 0..3 {
        let mut chord = score.notes[i].clone();
        chord.pitch += 2;
        chord.y -= 12.0;
        score.notes.push(chord);
        let mut other = score.notes[i].clone();
        other.voice = 2;
        other.pitch -= 3;
        score.notes.push(other);
    }
    let groups = beams::groups(&score, 0);
    assert_eq!(groups.len(), 2);
    assert!(groups[0].chords.iter().all(|c| c.len() == 2));
    assert!(groups[1].chords.iter().all(|c| c.len() == 1));
    let xml = musicxml::export(&score, "Voices").unwrap().xml;
    assert_eq!(xml.matches("<chord/>").count(), 3);
    assert_eq!(xml.matches("<beam number=\"1\">begin</beam>").count(), 2);
    assert_eq!(xml.matches("<beam number=\"2\">end</beam>").count(), 2);
    let mut grace = score.notes[..3].to_vec();
    for note in &mut grace {
        note.grace = true;
        note.x += 20.0;
    }
    score.notes.extend(grace);
    assert_eq!(beams::groups(&score, 0).len(), 3);
}
