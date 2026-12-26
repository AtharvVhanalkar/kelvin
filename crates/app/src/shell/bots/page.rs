use rune::{El, col};

use super::State;

#[derive(Default)]
pub struct Own;

pub(super) fn view(_: &State, _width: f32) -> El {
    col().key("bot-page").grow(1.0)
}
