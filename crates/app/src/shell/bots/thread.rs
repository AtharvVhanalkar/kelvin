use rune::{El, col, el};

use super::{State, composer};

#[derive(Default)]
pub struct Own;

pub(super) fn view(s: &State, width: f32, _height: f32) -> El {
    col().key("bots-thread").grow(1.0).min_h(0.0)
        .child(el().grow(1.0))
        .child(composer::view(s, width))
}
