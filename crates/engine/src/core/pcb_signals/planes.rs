use super::{BTreeMap, Board, PcbLayerId, Report, ShapeArc, Track, V2, copper_stack, ground, mm};
use crate::pcb::board_stackup::board_stackup;
use crate::pcb::setup::StackupItemType;

#[derive(Default)]
struct Fill {
    rows: BTreeMap<i32, Vec<(V2, V2)>>,
}

impl Fill {
    fn add(&mut self, points: &[V2]) {
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            if a.y == b.y {
                continue;
            }
            for row in a.y.min(b.y).div_euclid(1_000_000)..=a.y.max(b.y).div_euclid(1_000_000) {
                self.rows.entry(row).or_default().push((a, b));
            }
        }
    }

    fn covers(&self, p: V2) -> bool {
        self.rows.get(&p.y.div_euclid(1_000_000)).is_some_and(|edges| {
            edges.iter().fold(false, |inside, &(a, b)| {
                inside
                    ^ ((a.y > p.y) != (b.y > p.y)
                        && f64::from(p.x)
                            < f64::from(a.x)
                                + (f64::from(b.x) - f64::from(a.x)) * (f64::from(p.y) - f64::from(a.y)) / (f64::from(b.y) - f64::from(a.y)))
            })
        })
    }
}

pub(super) struct Planes {
    fills: BTreeMap<PcbLayerId, Vec<Fill>>,
    references: BTreeMap<PcbLayerId, Vec<(i32, PcbLayerId)>>,
}

impl Planes {
    pub(super) fn new(board: &Board, report: &mut Report) -> Self {
        let mut fills = BTreeMap::<_, Vec<Fill>>::new();
        for zone in &board.zones {
            if zone.is_rule_area || zone.is_teardrop_area() || !ground(board.net_name(zone.net)) {
                continue;
            }
            for layer in zone.layers.cu_stack() {
                if let Some(pour) = zone.fills.get(&layer) {
                    for outline in &pour.outlines {
                        let mut fill = Fill::default();
                        fill.add(&outline.points);
                        fills.entry(layer).or_default().push(fill);
                    }
                } else if !zone.is_filled {
                    let mut fill = Fill::default();
                    for outline in &zone.outline {
                        fill.add(&outline.points);
                    }
                    fills.entry(layer).or_default().push(fill);
                    report.notes.insert("Unfilled ground zones use their outlines. Refill for actual clearances.".into());
                }
            }
        }
        let mut depth = BTreeMap::new();
        let mut thickness = 0;
        for item in board_stackup(board).items {
            if item.item_type == StackupItemType::Copper {
                depth.insert(item.layer, thickness);
            } else if item.item_type == StackupItemType::Dielectric {
                thickness += item.sublayers.iter().map(|s| s.thickness).sum::<i32>();
            }
        }
        let mut references = BTreeMap::new();
        for layer in copper_stack(board.copper_layer_count) {
            let mut refs: Vec<_> = fills
                .keys()
                .copied()
                .filter(|&other| other != layer)
                .filter_map(|other| Some((i32::abs(*depth.get(&layer)? - *depth.get(&other)?), other)))
                .collect();
            refs.sort_unstable();
            references.insert(layer, refs);
        }
        Self { fills, references }
    }

    pub(super) fn height(&self, layer: PcbLayerId) -> Option<i32> {
        self.references.get(&layer)?.first().map(|r| r.0)
    }

    pub(super) fn inspect(&self, track: &Track, report: &mut Report) {
        let layer = track.layer;
        let Some(height) = self.height(layer) else {
            report.notes.insert(format!("No ground plane found for {}.", report.board.layer_name(layer)));
            report.warn("gap", &[track.net], track.start, layer, "No ground plane beneath this trace.".into());
            return;
        };
        let mut run = Vec::new();
        let mut previous = None;
        let mut length = 0.0;
        let mut finish = |samples: &mut Vec<V2>, distance: f64, reference: Option<i32>| {
            if distance >= 1e6 {
                let at = samples[samples.len() / 2];
                if reference.is_none_or(|h| h > height) {
                    report.warn("gap", &[track.net], at, layer, format!("The nearest ground plane is missing for {:.2} mm.", distance / 1e6));
                }
                if let Some(h) = reference.filter(|&h| h > height) {
                    report.warn(
                        "impedance",
                        &[track.net],
                        samples[0],
                        layer,
                        format!("Distance to ground increases from {:.3} to {:.3} mm.", mm(height), mm(h)),
                    );
                }
            }
            samples.clear();
        };
        let mut sample = |a: V2, b: V2| {
            let distance = a.distance(b);
            let steps = (distance / 200_000.0).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = (i as f64 + 0.5) / steps as f64;
                let lerp = |a, b| (f64::from(a) * (1.0 - t) + f64::from(b) * t).round() as i32;
                let p = V2::new(lerp(a.x, b.x), lerp(a.y, b.y));
                let reference = self.references[&layer].iter().find(|(_, id)| self.fills[id].iter().any(|fill| fill.covers(p))).map(|r| r.0);
                if previous != reference {
                    finish(&mut run, length, previous);
                    previous = reference;
                    length = 0.0;
                }
                run.push(p);
                length += distance / steps as f64;
            }
        };
        if let Some(mid) = track.mid {
            let curve = ShapeArc::new(track.start, mid, track.end, 0).convert_to_polyline(10_000, None);
            for edge in curve.cpoints().windows(2) {
                sample(edge[0], edge[1]);
            }
        } else {
            sample(track.start, track.end);
        }
        finish(&mut run, length, previous);
    }
}
