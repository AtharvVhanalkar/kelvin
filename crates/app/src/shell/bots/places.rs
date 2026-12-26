use rune::{El, col, row};

use super::State;
use crate::shell::frame::BAR_H;

#[derive(Default)]
pub struct Own;

pub(super) fn head(s: &State, _room: f32, leading: f32) -> El {
    row().key("bots-head").h(BAR_H).pl(leading).window_drag().border_sides([0.0, 0.0, 0.5, 0.0], s.theme.c.rule)
}

pub(super) fn accounts(_: &State, _width: f32) -> El {
    col().key("bots-accounts").grow(1.0)
}

pub(super) fn history(_: &State, _width: f32) -> El {
    col().key("bots-history").grow(1.0)
}
