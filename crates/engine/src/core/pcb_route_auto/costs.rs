use crate::core::args::Args;
use crate::pcb::layer_direction::TrackDirections;
use crate::project::project_file::ProjectFile;

use super::Plan;

const USUAL_VIA_COST: i64 = 30_000_000;
const DIRECTED_VIA_COST: i64 = 10_000_000;
const MOST_VIA_COST: i64 = 200_000_000;

pub(super) fn via_cost(args: &Args) -> i64 {
    asked_via_cost(args).unwrap_or(USUAL_VIA_COST)
}

fn asked_via_cost(args: &Args) -> Option<i64> {
    args.opt_int("via_cost").map(|nm| nm.clamp(0, MOST_VIA_COST))
}

impl Plan {
    pub(in crate::core) fn follows_directions(&self, paired: bool) -> bool {
        !paired && !self.directions.is_empty()
    }

    pub(in crate::core) fn follow_project(&mut self, args: &Args, project: Option<&ProjectFile>) {
        self.directions = TrackDirections::read(project);
        if !self.directions.is_empty() {
            self.via_cost = asked_via_cost(args).unwrap_or(DIRECTED_VIA_COST);
            self.pair_via_cost = self.via_cost.max(USUAL_VIA_COST);
        }
    }

    pub(in crate::core) fn cap_via_cost(&mut self, most: i64) {
        self.via_cost = self.via_cost.min(most);
        self.pair_via_cost = self.pair_via_cost.min(most);
    }
}
