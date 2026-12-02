//! Page-local rest candidates before completion checks and duplicate suppression.
use super::{
    GrayImage, Rest, RestMatch, Staff, SymbolBounds, finish_rests, recognize_multimeasure_rests,
    recognize_rests, rest_matches,
};

#[cfg(test)]
mod tests;

pub(crate) struct RestCandidates<'a> {
    binary: &'a GrayImage,
    geometry: [u32; 7],
    staff_index: usize,
    exclusions: Vec<SymbolBounds>,
    matches: Vec<RestMatch>,
    multimeasure: Vec<Rest>,
}

fn geometry(staff: &Staff) -> [u32; 7] {
    [
        staff.lines[0].to_bits(),
        staff.lines[1].to_bits(),
        staff.lines[2].to_bits(),
        staff.lines[3].to_bits(),
        staff.lines[4].to_bits(),
        staff.left.to_bits(),
        staff.right.to_bits(),
    ]
}

impl<'a> RestCandidates<'a> {
    pub(crate) fn new(binary: &'a GrayImage, staff: &Staff, staff_index: usize) -> Self {
        Self {
            binary,
            geometry: geometry(staff),
            staff_index,
            exclusions: staff.header.symbol_bounds().cloned().collect(),
            matches: rest_matches(binary, staff),
            // Counted multimeasure rests depend on source pixels and geometry,
            // not clefs or header exclusions, and keep their original priority.
            multimeasure: recognize_multimeasure_rests(binary, staff, staff_index),
        }
    }

    pub(crate) fn recognize(&self, staff: &Staff, staff_index: usize) -> Vec<Rest> {
        let exclusions: Vec<_> = staff.header.symbol_bounds().collect();
        if self.geometry != geometry(staff)
            || self.staff_index != staff_index
            || !self
                .exclusions
                .iter()
                .all(|previous| exclusions.contains(&previous))
        {
            // Reuse is valid only for the same geometry/index and growing masks.
            // An edit/removal must restore candidates absent from this cache.
            return recognize_rests(self.binary, staff, staff_index);
        }
        let matches = self
            .matches
            .iter()
            .filter(|(_, _, bounds)| {
                let x = (bounds.left + bounds.right) / 2.0;
                let y = (bounds.top + bounds.bottom) / 2.0;
                !exclusions.iter().any(|bounds| bounds.contains(x, y))
            })
            .cloned()
            .collect();
        finish_rests(matches, self.multimeasure.clone(), staff, staff_index)
    }
}
