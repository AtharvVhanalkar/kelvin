use rune::{El, col};

use super::State;

pub(super) const INPUT: &str = "bots-input";

pub(super) fn view(_: &State, width: f32) -> El {
    col().key("bots-composer").w(width)
}
