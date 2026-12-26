use rune::{El, row};

use super::State;

#[derive(Default)]
pub struct Own;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picking {
    Chat,
    Helpers,
    Page,
    Mate(String),
}

pub(super) fn button(_: &State, _: Picking) -> El {
    row().key("bots-model")
}

pub(super) fn menu(_: &State, _: f32, _: f32) -> Option<El> {
    None
}
