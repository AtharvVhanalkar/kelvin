use rune::{El, col};

use super::State;

#[derive(Default)]
pub struct Own;

pub(super) fn view(s: &State, width: f32, _leading: f32) -> El {
    col().key("bots-list").pin(Some(0.0), Some(0.0), None, Some(0.0)).w(width).fill(s.theme.c.ground)
}
