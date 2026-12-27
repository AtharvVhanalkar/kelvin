use std::collections::BTreeMap;

use super::{Extra, Island, NetKind, Part, REACH, Role, Rows};
use crate::core::sch_tidy::world::{LEFT, Pt, RIGHT, Rect, UP, distance};

const TWIN_REACH: i32 = 4;

pub(super) type Flanks = BTreeMap<(usize, bool), Vec<usize>>;

impl Island<'_> {
    pub(super) fn join_twins(&mut self) {
        let nets: Vec<usize> = self.pins.keys().copied().filter(|&net| !self.nets[net].tagged).collect();
        for net in nets {
            let pins: Vec<(usize, Pt, Pt, usize)> = self.pins[&net].iter().map(|pin| (pin.part, pin.at, pin.outward, pin.group)).collect();
            for (index, &(part, at, outward, group)) in pins.iter().enumerate() {
                let twin = pins[index + 1..].iter().find(|&&(other, spot, side, held)| other == part && side == outward && distance(at, spot) <= TWIN_REACH && self.root(group) != self.root(held));
                let Some(&(_, spot, _, held)) = twin else { continue };
                let goals = BTreeMap::from([(spot, Some(outward))]);
                if let Some((path, _)) = self.world.route(net, at, outward, &goals, &Extra::default(), REACH) {
                    self.world.add_path(net, &path);
                    self.join(group, held);
                }
            }
        }
    }

    pub(super) fn flank(&mut self, chip: usize, parts: &[usize], rightward: bool) {
        for &part in parts {
            let Some(level) = self.placed.iter().find(|placed| placed.part == chip).map(|placed| placed.at.1) else { return };
            let held = &self.parts[part];
            let facing: Pt = if rightward { LEFT } else { RIGHT };
            let shape = (0..held.shapes.len())
                .min_by_key(|&shape| {
                    let drawn = &held.shapes[shape];
                    let wrong = drawn.pins.iter().zip(&held.nets).filter(|((_, points), net)| {
                        if held.role == Role::Port { *points != facing } else { net.is_some_and(|net| self.nets[net].kind == NetKind::Supply) && *points != UP }
                    }).count();
                    (wrong, drawn.penalty, shape)
                })
                .unwrap_or(0);
            let own = held.shapes[shape].solids.iter().copied().reduce(Rect::merge).unwrap_or(Rect::point((0, 0)));
            let around = self.bounds().unwrap_or(Rect::point((0, 0)));
            let found = (0..200).find_map(|gap| {
                let x = if rightward { around.x1.div_euclid(2) - own.x0.div_euclid(2) + 3 + gap } else { around.x0.div_euclid(2) - own.x1.div_euclid(2) - 3 - gap };
                self.trial(part, shape, (x, level))
            });
            match found {
                Some(trial) => self.settle(part, trial, Vec::new()),
                None => self.place_free(part),
            }
        }
    }
}

pub(super) fn flanks(parts: &[Part], nets: &[super::Net], within: &[usize], rows: &mut BTreeMap<usize, Rows>) -> Flanks {
    let mut flanks = Flanks::new();
    let feeders: Vec<(usize, usize)> = within
        .iter()
        .map(|&index| (index, &parts[index]))
        .filter(|(_, part)| part.role == Role::Port && part.nets.iter().flatten().all(|&net| nets[net].tagged && nets[net].kind != NetKind::Signal))
        .filter_map(|(index, part)| part.nets.iter().flatten().copied().find(|&net| nets[net].kind == NetKind::Supply).map(|rail| (index, rail)))
        .collect();
    for &(feeder, rail) in &feeders {
        let Some(chip) = within.iter().copied().find(|&part| parts[part].role == Role::Chip && parts[part].nets.contains(&Some(rail))) else { continue };
        let side = (chip, nets[rail].driven);
        for row in rows.values_mut() {
            let (near, far): (Rows, Rows) = row.iter().copied().partition(|&(supply, _, _)| supply == rail);
            *row = far;
            flanks.entry(side).or_default().extend(near.iter().map(|&(_, _, part)| part));
        }
        flanks.entry(side).or_default().push(feeder);
    }
    flanks
}
