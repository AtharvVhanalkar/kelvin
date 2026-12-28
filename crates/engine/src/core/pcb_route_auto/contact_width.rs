use super::*;
use crate::core::pcb_route_check::Joins;
use crate::core::pcb_route_limits::CopperIds;
use crate::core::pcb_route_verify::{board_with, new_items, violations};
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::report::{MarkerLayer, Violation};
use crate::pcb::track::{Track, via_layer_set};

pub(in crate::core) fn repair(
    plan: &Plan, base: &Board, inputs: &RouterInputs, log: &[Entry],
    rules: &mut Spec, current: &[Violation], zones: &[u32], job: &Job,
) -> Option<(Entry, Vec<Violation>, Joins)> {
    if !plan.whole || plan.repair.is_some() || inputs.original_rules.is_some() || job.stop() != Stop::Run
        || !current.iter().any(|v| v.code == DrcCode::ConnectionWidth && !v.excluded)
        || current.iter().any(|v| v.code == DrcCode::UnconnectedItems)
    {
        return None;
    }
    let mut board = board_with(base, log);
    let added = new_items(log);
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
                || !pad.hit_test_on_layer(start, radius.checked_add(board.design.max_error)?, layer, board.design.max_error)
            {
                continue;
            }
            let direction = crate::geom::direction45::Direction45::from_vector(issue.position - start, false);
            let delta = direction.to_vector().resize(radius.checked_add(width)?);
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
    if links.is_empty() || job.stop() != Stop::Run { return None; }
    let mut ids = CopperIds::new(&board, &[]);
    let mut changes = Vec::new();
    let mut remaining: Vec<_> = current.iter().collect();
    for (mut item, issue) in links.into_values() {
        let index = remaining.iter().position(|&old| old == issue)?;
        remaining.swap_remove(index);
        ids.assign(&mut item);
        board.tracks.push(item.clone());
        changes.push(BoardChange::Add { item, group: None });
    }
    planes::refill(&mut board, inputs, job, true).ok()?;
    let joins = Joins::new(&board);
    if joins.unconnected_nets().next().is_some() { return None; }
    let checked = violations(&plan.file, inputs.project_file(), inputs.rules(), board, None, zones, job);
    if job.stop() != Stop::Run || checked.len() != remaining.len() { return None; }
    for issue in &checked {
        let index = remaining.iter().position(|&old| old == issue)?;
        remaining.swap_remove(index);
    }
    Some((Entry { of: Vec::new(), changes, narrowed: None }, checked, joins))
}
