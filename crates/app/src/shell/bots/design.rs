use rune::{El, el, row};

use super::{Side, State, cursors, side_left};
use crate::shell::{frame::{BAR_H, Frame}, stage};

pub(in crate::shell) fn design_left(s: &State, width: f32) -> Option<f32> {
    (s.bots.shown && s.bots.side == Some(Side::Design)).then(|| side_left(s, width)).flatten()
}

pub(super) fn view(s: &State, frame: &Frame, _left: f32, scale: f32) -> El {
    el().key("bots-design").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(stage::view(s, frame, scale)).children(cursors::view(s, frame))
}

pub(super) fn bar(s: &State, left: f32, _room: f32) -> El {
    row().key("bots-side-bar").pin(Some(left), Some(0.0), Some(0.0), None).h(BAR_H).fill(s.theme.c.panel).window_drag()
}
