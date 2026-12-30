// Port of KiCad 10.0.8 common/tool/common_tools.cpp (COMMON_TOOLS::GridPreset, ZoomPreset, doZoomToPreset, CenterContents, doCenter).

use super::{State, View};

pub fn grid_slot(view: View) -> usize {
    view.canvas()
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bookmark {
    destination: ([f64; 2], f64),
    angle: f64,
    flipped: bool,
    fitted: bool,
}

impl State {
    pub(super) fn bookmark(&self, index: usize) -> Bookmark {
        let canvas = &self.canvases[index];
        Bookmark {
            destination: canvas.destination(),
            angle: canvas.rotation_deg,
            flipped: index == super::BOARD && self.appearance.flipped,
            fitted: canvas.fitted,
        }
    }

    pub(super) fn restore_bookmark(&mut self, index: usize, at: Bookmark) {
        if index == super::BOARD && self.appearance.flipped != at.flipped {
            self.flip_board();
        }
        let canvas = &mut self.canvases[index];
        canvas.rotation_deg = at.angle;
        canvas.jump_to(at.destination);
        canvas.fitted = at.fitted;
    }

    pub(super) fn bookmarks(&self) -> Vec<Bookmark> {
        (0..self.canvases.len()).map(|index| self.bookmark(index)).collect()
    }

    pub(super) fn restore_bookmarks(&mut self, saved: Vec<Bookmark>) {
        for (index, at) in saved.into_iter().take(self.canvases.len()).enumerate() {
            if self.bookmark(index) != at {
                self.restore_bookmark(index, at);
            }
        }
    }

    pub fn grid_preset(&mut self, index: i64) {
        let slot = grid_slot(self.ui.view);
        let count = self.ui.grids[slot].len();
        if count == 0 {
            return;
        }
        self.ui.grid[slot] = index.clamp(0, count as i64 - 1) as usize;
    }

    pub fn zoom_to_preset(&mut self, index: usize) {
        if index == 0 {
            self.fit(self.ui.view, true);
            return;
        }
        self.zoom_preset(index - 1);
    }

    pub fn center_contents(&mut self) {
        let Some((lo, hi)) = self.view_extent(self.ui.view) else { return };
        let canvas = &mut self.canvases[self.ui.view.canvas()];
        canvas.jump_to(([(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0], canvas.points_per_nm));
    }
}
