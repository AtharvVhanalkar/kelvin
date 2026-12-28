use super::*;
use crate::core::pcb_route_check::Joins;
use crate::core::pcb_route_limits::CopperIds;
use crate::core::pcb_route_verify::{board_with, violations};
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::report::{MarkerLayer, Violation};
use crate::pcb::padstack::PadShape;
use crate::pcb::track::{Track, via_layer_set};

fn junctions(
    plan: &Plan, board: &Board, rules: &Spec, added: &HashSet<Kiid>, current: &[Violation], ids: &mut CopperIds,
    replacements: &mut BTreeMap<Kiid, BoardTrack>, extra: &mut Vec<BoardChange>,
) -> BTreeSet<(Kiid, PcbLayerId)> {
    let mut centered = BTreeSet::new();
    for issue in current.iter().filter(|v| v.code == DrcCode::TrackNotCenteredOnVia && !v.excluded) {
        let [trace, hole] = issue.items.as_slice() else { continue };
        let MarkerLayer::Board(layer) = issue.layer else { continue };
        if !added.contains(trace) || !added.contains(hole) || centered.contains(&(*hole, layer)) || replacements.contains_key(trace) {
            continue;
        }
        let track = board.tracks.iter().find(|item| item.uuid() == *trace);
        let via = board.tracks.iter().find(|item| item.uuid() == *hole);
        let (Some(item @ BoardTrack::Track(t)), Some(drill @ BoardTrack::Via(v))) = (track, via) else { continue };
        if t.mid.is_some() || t.layer != layer || t.net != v.net || t.net <= 0 || !plan.allows(t.net, layer)
            || plan.protect.kept(board, item) || plan.protect.kept(board, drill)
            || plan.net_intent(t.net).is_some_and(|i| i.skip || i.protect)
            || (v.pos - t.start).cross(v.pos - t.end) != 0 || (v.pos - t.start).dot(v.pos - t.end) >= 0
        {
            continue;
        }
        let mut main = t.clone();
        let tip = if issue.position == t.start {
            std::mem::replace(&mut main.start, v.pos)
        } else if issue.position == t.end {
            std::mem::replace(&mut main.end, v.pos)
        } else {
            continue;
        };
        let shared = board.tracks.iter().any(|other| matches!(other, BoardTrack::Track(s)
            if s.uuid != t.uuid && s.layer == layer && s.net == t.net && (s.start == tip || s.end == tip)));
        if !shared && (plan.windows.contains_key(&t.net) || plan.net_intent(t.net).is_some_and(|i| i.pair_mate.is_some())
            || rules.net(t.net).is_none_or(|n| n.partner.is_some() || n.counted)) {
            continue;
        }
        if shared {
            let mut arm = BoardTrack::Track(Track { start: v.pos, end: tip, ..t.clone() });
            ids.assign(&mut arm);
            extra.push(BoardChange::Add { item: arm, group: None });
        }
        replacements.insert(*trace, BoardTrack::Track(main));
        centered.insert((*hole, layer));
    }
    centered
}

fn placed(log: &[Entry]) -> HashSet<Kiid> {
    let mut added = HashSet::new();
    for change in log.iter().flat_map(|entry| &entry.changes) {
        match change {
            BoardChange::Add { item, group: None } => { added.insert(item.uuid()); }
            BoardChange::Modify(item) => { added.remove(&item.uuid()); }
            BoardChange::Remove(id) => { added.remove(id); }
            _ => {}
        }
    }
    added
}

pub(in crate::core) fn repair(
    plan: &Plan, base: &Board, inputs: &RouterInputs, log: &[Entry],
    rules: &mut Spec, current: &[Violation], zones: &[u32], job: &Job, before: Option<&Joins>,
) -> Option<(Vec<Entry>, Vec<Violation>, Joins)> {
    if !plan.whole || plan.repair.is_some() || inputs.original_rules.is_some() || job.stop() != Stop::Run
        || !current.iter().any(|v| matches!(v.code, DrcCode::ConnectionWidth | DrcCode::TrackNotCenteredOnVia) && !v.excluded)
    {
        return None;
    }
    let board = board_with(base, log);
    let added = placed(log);
    let mut ids = CopperIds::new(&board, &[]);
    let mut changes = Vec::new();
    let mut replacements = BTreeMap::new();
    let centered = junctions(plan, &board, rules, &added, current, &mut ids, &mut replacements, &mut changes);
    let mut links = BTreeMap::new();
    for issue in current.iter().filter(|v| v.code == DrcCode::ConnectionWidth && !v.excluded) {
        let MarkerLayer::Board(layer) = issue.layer else { continue };
        let Some(pad) = base.footprints.iter().flat_map(|fp| &fp.pads)
            .find(|pad| issue.items.contains(&pad.uuid) && pad.is_on_layer(layer)) else { continue };
        let net = pad.net;
        if net <= 0 || !plan.allows(net, layer) || plan.windows.contains_key(&net)
            || plan.net_intent(net).is_some_and(|i| i.skip || i.protect || i.pair_mate.is_some())
            || rules.net(net).is_none_or(|n| n.skew.is_some() || !n.length.is_empty() || n.partner.is_some())
        {
            continue;
        }
        for item in &board.tracks {
            let BoardTrack::Via(via) = item else { continue };
            if via.net != net || !added.contains(&via.uuid) || !via_layer_set(&board, via).contains(layer)
                || plan.protect.kept(base, item) { continue; }
            let start = via.pos;
            let radius = via.width(layer) / 2;
            let width = rules.sizes(net, layer, start).width;
            let width = plan.net_intent(net).map_or(width, |i| i.width(width));
            if width <= 0 || (apart(start, issue.position) - f64::from(radius)).abs() > f64::from(width / 2)
                || !issue.items.contains(&via.uuid) && !pad.hit_test_on_layer(start, radius.checked_add(board.design.max_error)?, layer, board.design.max_error)
            {
                continue;
            }
            let direction = crate::geom::direction45::Direction45::from_vector(issue.position - start, false);
            let reach = if pad.shape(layer) == PadShape::Custom { radius.checked_mul(2)? } else { radius };
            let delta = direction.to_vector().resize(reach.checked_add(width)?);
            let end = V2::new(start.x.checked_add(delta.x)?, start.y.checked_add(delta.y)?);
            if !pad.hit_test_on_layer(end, 0, layer, board.design.max_error)
                || !rules.permits_track(net, layer, start, width) || !rules.permits_track(net, layer, end, width)
            {
                continue;
            }
            let link = BoardTrack::Track(Track { start, end, mid: None, width, layer, net, locked: false, has_solder_mask: false, local_solder_mask_margin: None, uuid: Kiid::NIL });
            if !plan.protect.kept(base, &link) {
                links.insert((via.uuid, layer, pad.uuid), (link, issue));
                break;
            }
        }
    }
    if links.is_empty() && replacements.is_empty() || job.stop() != Stop::Run { return None; }
    let mut remaining: Vec<_> = current.iter().filter(|v| {
        let MarkerLayer::Board(layer) = v.layer else { return true };
        v.code != DrcCode::TrackNotCenteredOnVia || v.excluded || v.items.get(1).is_none_or(|id| !centered.contains(&(*id, layer)))
    }).collect();
    for (mut item, issue) in links.into_values() {
        let index = remaining.iter().position(|&old| old == issue)?;
        remaining.swap_remove(index);
        ids.assign(&mut item);
        changes.push(BoardChange::Add { item, group: None });
    }
    let mut trial = log.to_vec();
    for change in trial.iter_mut().flat_map(|entry| &mut entry.changes) {
        if let BoardChange::Add { item, group: None } = change && let Some(updated) = replacements.remove(&item.uuid()) {
            *item = updated;
        }
    }
    if !changes.is_empty() {
        trial.push(Entry { of: Vec::new(), changes, narrowed: None });
    }
    let mut board = board_with(base, &trial);
    planes::refill(&mut board, inputs, job, true).ok()?;
    let joins = Joins::new(&board);
    if let Some(prior) = before {
        if prior.lost_pad(&joins).is_some() { return None; }
        let mut old: Vec<_> = prior.unconnected_nets().collect();
        let mut new: Vec<_> = joins.unconnected_nets().collect();
        old.sort_unstable();
        new.sort_unstable();
        if old != new { return None; }
    } else if joins.unconnected_nets().next().is_some() {
        return None;
    }
    let checked = violations(&plan.file, inputs.project_file(), inputs.rules(), board, None, zones, job);
    if job.stop() != Stop::Run || checked.len() != remaining.len() { return None; }
    for issue in &checked {
        let index = remaining.iter().position(|&old| old == issue)?;
        remaining.swap_remove(index);
    }
    Some((trial, checked, joins))
}
