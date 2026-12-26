use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Talk {
    New,
    #[default]
    Some,
    Expert,
}

const NEW: &str = "The person is new to electronics. Settle technical details yourself and say in one plain sentence what you settled. Ask only when the answer changes what they get: how they use it, its size, cost or safety. Ask about the thing they are building. When a number matters, say what it does for them, then give the number. Explain a term where you first use it.";
const SOME: &str = "The person has built a few boards. Use common terms and explain a rarer one in half a sentence. Settle routine details yourself. Ask when a choice changes what the board does, costs or needs from them.";
const EXPERT: &str = "The person designs electronics. Raise architecture, interfaces, margins and trade-offs before you settle them, with numbers, conditions and sources. Skip the basics.";
const ALL: &str = "Ask one question at a time. Say why it matters, give each choice its effect and mark the one you advise. If their words show they know more or less than this, follow their words. This changes how you talk and what you ask, never how carefully you design and check.";

impl Talk {
    pub fn prompt(self) -> String {
        let level = match self {
            Talk::New => NEW,
            Talk::Some => SOME,
            Talk::Expert => EXPERT,
        };
        format!("{level} {ALL}")
    }
}
