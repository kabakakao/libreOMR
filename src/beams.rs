//! Shared beam grouping for the preview and MusicXML export.
use crate::model::{BeamState, Score};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct BeamGroup {
    /// Each entry contains all note indices on one stem, in score order.
    pub chords: Vec<Vec<usize>>,
}

impl BeamGroup {
    /// Secondary beams stop at changes of value; isolated levels become hooks.
    pub fn value(&self, score: &Score, chord: usize, level: usize) -> &'static str {
        let has_level = |i: usize| score.notes[self.chords[i][0]].duration.flag_count() >= level;
        let left = chord > 0 && has_level(chord - 1);
        let right = chord + 1 < self.chords.len() && has_level(chord + 1);
        match (left, right) {
            (true, true) => "continue",
            (false, true) => "begin",
            (true, false) => "end",
            (false, false) if chord == 0 => "forward hook",
            (false, false) => "backward hook",
        }
    }
}

/// Resolve complete start/middle/end groups within one staff, voice and measure.
/// Incomplete edits retain their stored state and display as individual notes.
pub fn groups(score: &Score, staff: usize) -> Vec<BeamGroup> {
    let Some(row) = score.staves.get(staff) else {
        return vec![];
    };
    let voices: BTreeSet<_> = score
        .notes
        .iter()
        .filter(|n| n.staff == staff)
        .map(|n| (n.voice, n.grace))
        .collect();
    let mut groups = Vec::new();
    for (voice, grace) in voices {
        let mut notes: Vec<_> = score
            .notes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.staff == staff && n.voice == voice && n.grace == grace)
            .map(|(i, _)| i)
            .collect();
        notes.sort_by(|&a, &b| score.notes[a].x.total_cmp(&score.notes[b].x));
        let mut chords: Vec<Vec<usize>> = Vec::new();
        for index in notes {
            let note = &score.notes[index];
            if let Some(chord) = chords.last_mut() {
                let first = &score.notes[chord[0]];
                if (note.x - first.x).abs() <= row.spacing() * 0.35
                    && note.duration == first.duration
                {
                    chord.push(index);
                    continue;
                }
            }
            chords.push(vec![index]);
        }
        let mut pending: Vec<Vec<usize>> = Vec::new();
        for chord in chords {
            let note = &score.notes[chord[0]];
            if let Some(previous) = pending.last() {
                let x = score.notes[previous[0]].x;
                if score
                    .barlines
                    .iter()
                    .any(|bar| bar.staff == staff && bar.x > x && bar.x <= note.x)
                    || score.rests.iter().any(|rest| {
                        rest.staff == staff && rest.voice == voice && rest.x > x && rest.x <= note.x
                    })
                {
                    pending.clear();
                }
            }
            if note.duration.flag_count() == 0 {
                pending.clear();
                continue;
            }
            match note.beam {
                BeamState::Begin => {
                    pending.clear();
                    pending.push(chord);
                }
                BeamState::Continue if !pending.is_empty() => pending.push(chord),
                BeamState::End if !pending.is_empty() => {
                    pending.push(chord);
                    groups.push(BeamGroup {
                        chords: std::mem::take(&mut pending),
                    });
                }
                _ => pending.clear(),
            }
        }
    }
    groups
}
