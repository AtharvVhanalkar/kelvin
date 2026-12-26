use rune::{El, col};

use super::State;

#[derive(Default)]
pub struct Own;

pub(super) fn view(_: &State, width: f32, _height: f32) -> El {
    col().key("crew-map").w(width).h_full()
}
