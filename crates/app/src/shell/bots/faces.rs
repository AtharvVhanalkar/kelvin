use rune::El;

use super::State;
use crate::shell::agentbar::tasks::Bot as Drawn;

pub(super) fn face(_: &State, bot: &str, size: f32) -> El {
    Drawn::from_id(bot).unwrap_or_default().face(size)
}

pub(super) fn alive(s: &State, bot: &str, size: f32) -> El {
    face(s, bot, size)
}
