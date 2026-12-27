use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::project::project_file::ProjectFile;

use super::layer::PcbLayerId;

const KEY: &str = "kelvin.track_directions";
const OFF_AXIS_PERCENT: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrackDirection {
    Horizontal,
    Vertical,
}

impl TrackDirection {
    pub fn of_name(name: &str) -> Option<TrackDirection> {
        match name {
            "horizontal" => Some(TrackDirection::Horizontal),
            "vertical" => Some(TrackDirection::Vertical),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            TrackDirection::Horizontal => "horizontal",
            TrackDirection::Vertical => "vertical",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TrackDirections(BTreeMap<PcbLayerId, TrackDirection>);

pub type Tolls = [u32; 8];

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub across: u32,
    pub along: u32,
    pub slant: u32,
}

impl Pace {
    pub fn new(straight: u32, diagonal: u32, tolls: Tolls) -> Pace {
        Pace { across: straight + tolls[0], along: straight + tolls[2], slant: diagonal + tolls[1] }.squared()
    }

    pub fn least(self, other: Pace) -> Pace {
        Pace { across: self.across.min(other.across), along: self.along.min(other.along), slant: self.slant.min(other.slant) }.squared()
    }

    fn squared(self) -> Pace {
        Pace { slant: self.slant.min(self.across + self.along), ..self }
    }

    pub fn over(self, dx: i32, dy: i32) -> u32 {
        let (dx, dy) = (dx.unsigned_abs(), dy.unsigned_abs());
        let both = dx.min(dy);
        self.across * (dx - both) + self.along * (dy - both) + self.slant * both
    }
}

impl TrackDirections {
    pub fn read(project: Option<&ProjectFile>) -> TrackDirections {
        let rows = project.and_then(|file| file.get(KEY)).and_then(Value::as_object);
        TrackDirections(rows.into_iter().flatten().filter_map(|(layer, name)| Some((PcbLayerId::name_to_layer(layer)?, TrackDirection::of_name(name.as_str()?)?))).collect())
    }

    pub fn write(&self, project: &mut ProjectFile) {
        if self.0.is_empty() {
            project.remove(KEY);
        } else {
            project.set(KEY, Value::Object(self.0.iter().map(|(layer, direction)| (layer.name(), json!(direction.name()))).collect()));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, layer: PcbLayerId) -> Option<TrackDirection> {
        self.0.get(&layer).copied()
    }

    pub fn set(&mut self, layer: PcbLayerId, direction: Option<TrackDirection>) {
        match direction {
            Some(direction) => drop(self.0.insert(layer, direction)),
            None => drop(self.0.remove(&layer)),
        }
    }

    pub fn tolls(&self, layer: PcbLayerId, step: u32) -> Tolls {
        let toll = step * OFF_AXIS_PERCENT / 100;
        let along = match self.get(layer) {
            None => return [0; 8],
            Some(TrackDirection::Horizontal) => 0,
            Some(TrackDirection::Vertical) => 2,
        };
        std::array::from_fn(|way| if way % 4 == along { 0 } else { toll })
    }
}
