use std::collections::BTreeMap;
use std::path::PathBuf;

use super::state::{MAX_DEPTH, Seat, Teammate};
use crate::access::Job;
use crate::bots::{Bot, Model};

const TOKENS: u64 = 10_000_000;
const SECONDS: u64 = 6 * 3600;

fn team(bot: &Bot, bots: &BTreeMap<String, Bot>, levels: usize) -> Vec<Teammate> {
    if levels == 0 {
        return Vec::new();
    }
    bot.team.iter()
        .filter_map(|mate| bots.get(&mate.bot).map(|known| (mate, known)))
        .map(|(mate, known)| Teammate {
            bot: known.id.clone(),
            access: known.effective_job().unwrap_or(Job::Read),
            model: mate.model.clone().or_else(|| bot.helpers.first().cloned()).or_else(|| own_model(known)),
            most: mate.most,
            project: known.project.clone(),
            helpers: known.helpers.clone(),
            team: team(known, bots, levels - 1),
        })
        .collect()
}

fn own_model(bot: &Bot) -> Option<Model> {
    bot.account.clone().map(|account| Model { account, model: bot.model.clone(), effort: bot.effort.clone() })
}

impl Seat {
    pub fn lead(bot: &Bot, bots: &BTreeMap<String, Bot>, access: Job, model: Model, project: Option<PathBuf>) -> Seat {
        Seat {
            name: "lead".into(), bot: bot.id.clone(), run: String::new(), job: String::new(), done: Vec::new(), checks: Vec::new(),
            access, model, project, tokens: TOKENS, seconds: SECONDS,
            helpers: bot.helpers.clone(), team: team(bot, bots, MAX_DEPTH), give: Vec::new(),
        }
    }
}
