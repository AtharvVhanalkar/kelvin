use std::collections::BTreeSet;

use crate::pcb::layer::F_CU;

use super::super::pcb_route_check::Joins;
use super::{Checkpoints, Desk, Mesh, couples, lay};

pub(super) fn extend(desk: &Desk<'_>, mesh: &Mesh<'_>, checkpoints: &mut Checkpoints) {
    let request = desk.request;
    let mut spec = request.spec.borrow_mut();
    let mut pending = BTreeSet::new();
    for c in &request.plan.connections {
        if spec.net(c.net).is_some_and(|n| n.counted && n.partner.is_some()) && spec.pair_delay(c.net, F_CU, c.from).is_some() {
            pending.insert(c.net);
        }
    }
    let nets: BTreeSet<_> = pending
        .iter()
        .copied()
        .filter(|&net| spec.net(net).and_then(|n| n.partner).is_some_and(|other| pending.contains(&other)))
        .collect();
    drop(spec);
    if nets.is_empty() {
        return;
    }
    let Some(board) = desk.judge.pour(&lay::lay(mesh, desk.base)) else { return };
    let before = Joins::new(&board);
    let Ok(extras) = couples::couples(&board, request.inputs, &nets, mesh.job) else { return };
    let mut kept = desk.couples.to_vec();
    for extra in &extras {
        let trial = couples::with_couples(&board, &[extra]);
        if couples::tips(&trial, trial.tracks.len() - board.tracks.len()).is_empty() {
            kept.push(extra);
        }
    }
    while kept.len() > desk.couples.len() && !mesh.job.cancelled() {
        let base = couples::with_couples(request.base, &kept);
        let judge = desk.judge.over(&base, couples::owners(&kept));
        let updated = Desk { request, base: &base, couples: &kept, judge };
        let laid = lay::lay(mesh, &base);
        let mut verdict = updated.judge.placed(mesh, &laid);
        if verdict.faults() == 0 {
            let Some(poured) = updated.judge.pour(&laid) else { return };
            verdict = updated.judge.poured(mesh, &laid, &poured);
            match updated.finish(mesh, &laid, &poured, verdict, false) {
                Some(Ok(checked)) => {
                    if before.lost_pad(&Joins::new(&poured)).is_none() {
                        updated.offer(checked, checkpoints);
                    }
                    return;
                }
                Some(Err(rejected)) => verdict = rejected,
                None => return,
            }
        }
        let size = kept.len();
        kept = kept
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < desk.couples.len() || !verdict.couples.contains(i))
            .map(|(_, c)| *c)
            .collect();
        if kept.len() == size {
            return;
        }
    }
}
