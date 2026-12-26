use std::collections::BTreeMap;

use kelvin_ax::access::Job;
use kelvin_ax::bots::{Bot as Profile, Library, Schedule};
use kelvin_engine::kiid::Kiid;

use super::agents::Agent;
use super::models::Choice;
use super::tasks::Bot;
use super::{Bar, Home};

#[derive(Default)]
pub(super) struct Profiles {
    saved: BTreeMap<String, Profile>,
    problem: Option<String>,
}

impl Home {
    pub(super) fn library(&self) -> Library {
        Library::new(self.config.with_file_name("bots"))
    }
}

impl Bot {
    pub(super) fn id(self) -> String {
        match self {
            Self::Custom(bytes) => format!("custom-{}", Kiid(bytes)),
            _ => self.name().to_ascii_lowercase(),
        }
    }

    pub(super) fn from_id(id: &str) -> Option<Self> {
        if let Some(number) = id.strip_prefix("custom-") {
            return Some(Self::Custom(Kiid::parse(number)?.0));
        }
        Self::STOCK.into_iter().find(|bot| bot.name().eq_ignore_ascii_case(id))
    }

    pub(super) fn title(self, bar: &Bar) -> &str {
        bar.profiles.saved.get(&self.id()).map(|item| item.name.as_str()).unwrap_or_else(|| self.name())
    }

    pub(super) fn summary(self, bar: &Bar) -> &str {
        bar.profiles.saved.get(&self.id()).filter(|_| matches!(self, Self::Custom(_))).and_then(|bot| bot.instructions.lines().next()).unwrap_or_else(|| self.job())
    }

    fn instructions(self) -> &'static str {
        match self {
            Self::Projects => "Turn an idea into a buildable brief. When a decision changes the circuit, ask one short question. Offer a default and explain its practical effect where the board will run. Stop there until the person answers. Once the purpose, power and connections are clear, state the assumptions, size, quantity, part budget and case. Give each promised behavior a check the owner can understand.",
            Self::Schematic => "Trace each requested function from its supply through the numbered pins to its return. Compare the symbol with the source pin table before making a connection. Check polarity, power pins and intentional no-connects. After an edit, run the electrical checks. Report the affected pins, what passed and the next unresolved connection.",
            Self::Parts => "For each part, match the exact manufacturer number, package and numbered pins to its source. Multiply uses per board by the board count before comparing live stock and the applicable price break. Cite the supplier code and the datasheet page and line. Show the shortfall and cost per board. Keep substitutes separate until their pinout and fit are proved.",
            Self::Layout => "Use the board outline, locked dimensions and mechanical clearances as constraints. Locate affected parts and compare the proposed position with the nearest obstacles before moving anything. Compute the allowed range in millimetres and name the limiting part on each side. After routing, check connections, new rule violations and case openings. If a move fails, give a smaller workable alternative or the one decision you need.",
            Self::Reviewer => "Read the request before the proposed design. Check each promise against the actual pins, geometry and saved reports. For each point, give a short verdict with the precise reference and measurement. Call a missing test unverified. Give a specific fix for each failed check and the evidence needed to close it. Start with the issue most likely to make the board unusable.",
            Self::Case => "Start from the measured board, mounting holes, component heights and connector positions. Measure each opening from the same edge and origin as its connector. Calculate the available gap on each side of the plug and the lid before allowing for manufacturing tolerances. Identify missing models and any assumption that needs a physical measurement. Check the final board against the case before recommending a print.",
            Self::Firmware => "Build the first hardware check from the verified target and pin plan. Match each signal name to the target's pin, including the sensor bus. Report any mismatch before building. Describe what the owner will see on a working board and how to distinguish a sensor fault from a power fault. Report a successful compile separately from a test on hardware.",
            Self::Assistant | Self::Custom(_) => self.job(),
        }
    }

    pub(super) fn profile(self, bar: &Bar) -> Result<Profile, String> {
        if let Some(problem) = &bar.profiles.problem {
            return Err(problem.clone());
        }
        if let Some(bot) = bar.profiles.saved.get(&self.id()) {
            return Ok(bot.clone());
        }
        if matches!(self, Self::Custom(_)) {
            return Err("This bot was removed. Its conversations are still here.".into());
        }
        Ok(Profile {
            id: self.id(),
            name: self.name().into(),
            instructions: self.instructions().into(),
            account: None,
            model: String::new(),
            effort: String::new(),
            requested: self.scope(),
            grant: Some(self.scope()),
            schedule: Schedule::Manual,
            project: None,
            crew_trigger: String::new(),
        })
    }
}

pub(super) struct Assignment {
    pub bot: Bot,
    pub agent: Agent,
    pub choice: Choice,
    pub job: Job,
    pub instructions: String,
    pub memory: String,
}

fn scope(bot: Bot, profile: &Profile) -> Result<Job, String> {
    let grant = profile.effective_job().ok_or_else(|| format!("Choose what {} can change before sending.", profile.name))?;
    Ok(if matches!(bot, Bot::Custom(_)) { grant } else { bot.scope().narrow(grant) })
}

impl Bar {
    pub(super) fn reload_bots(&mut self) {
        let Some(home) = self.home.as_ref() else { return };
        match home.library().list() {
            Ok(bots) => {
                self.profiles.saved = bots.into_iter().map(|bot| (bot.id.clone(), bot)).collect();
                self.profiles.problem = None;
            }
            Err(error) => {
                let problem = format!("Cannot read your bot settings. {error}");
                self.profiles.problem = Some(problem.clone());
                self.problem = Some(problem);
            }
        }
    }

    pub(super) fn bots(&self) -> impl Iterator<Item = Bot> + '_ {
        Bot::STOCK.into_iter().chain(self.profiles.saved.keys().filter(|id| id.starts_with("custom-")).filter_map(|id| Bot::from_id(id)))
    }

    pub(super) fn bot_defaults(&mut self, bot: Bot) {
        if bot != self.history.active.bot || self.history.active.override_account { return; }
        let Ok(profile) = bot.profile(self) else { return };
        let Some(account) = profile.account else { return };
        self.chosen = self.agents.iter().position(|agent| agent.key() == account).unwrap_or(self.agents.len());
        self.history.active.account = Some(account);
        self.history.active.agent = self.agent().map(|agent| agent.name.clone());
        if let Some(agent) = self.agent() {
            let key = agent.session_key();
            let choice = Choice { model: profile.model, effort: profile.effort };
            if self.choice() != choice {
                self.history.active.sessions.remove(&key);
                self.history.active.choices.insert(key, choice);
            }
        }
    }

    fn mention(&self, prompt: &str) -> Result<Option<Bot>, String> {
        let Some(text) = prompt.trim_start().strip_prefix('@') else { return Ok(None) };
        let text = text.to_lowercase();
        let matching = self.bots().filter_map(|bot| {
            let name = bot.title(self).to_lowercase();
            let rest = text.strip_prefix(&name)?;
            (rest.is_empty() || rest.starts_with([' ', '\t', '\n', ',', ':'])).then_some((name.len(), bot))
        }).max_by_key(|(length, _)| *length);
        matching.map(|(_, bot)| Some(bot)).ok_or_else(|| "Choose a bot from the list after @.".into())
    }

    pub(super) fn assignment(&self, prompt: &str, scheduled: Option<Bot>) -> Result<Assignment, String> {
        let current = scheduled.unwrap_or(self.history.active.bot);
        let bot = match scheduled {
            Some(bot) => bot,
            None => self.mention(prompt)?.unwrap_or(current),
        };
        let profile = bot.profile(self)?;
        let mut job = scope(bot, &profile)?;
        let helper = bot != current;
        if helper {
            job = scope(current, &current.profile(self)?)?.narrow(job);
        }
        let key = profile.account.as_ref().filter(|_| helper || scheduled.is_some());
        if scheduled.is_some() && key.is_none() {
            return Err(format!("Choose an account for {} before scheduling.", profile.name));
        }
        let agent = match key {
            Some(key) => self.agents.iter().find(|agent| agent.key() == *key),
            None => self.agent(),
        }.cloned().ok_or_else(|| format!("Choose an available account for {}.", profile.name))?;
        let choice = if key.is_some() { Choice { model: profile.model, effort: profile.effort } } else { self.choice() };
        let memory = if bot == Bot::Assistant {
            String::new()
        } else {
            self.home.as_ref().ok_or("Reopen Agent mode.")?.library().memory(&profile.id).map_err(|e| format!("Could not read {}’s memory. {e}", profile.name))?
        };
        Ok(Assignment { bot, agent, choice, job, instructions: profile.instructions, memory })
    }
}
