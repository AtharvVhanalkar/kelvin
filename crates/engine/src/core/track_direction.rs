use serde_json::json;

use crate::pcb::layer_direction::{TrackDirection, TrackDirections};

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;

pub(super) const SET_TRACK_DIRECTION: CommandDef = CommandDef {
    name: "board_layers.set_track_direction",
    effects: &[],
    title: "Set track direction",
    description: "Sets the direction that tracks prefer on one copper layer. The autorouter and the suggested \
                  completion of a track pay more for travel across it. Tracks drawn by hand and differential \
                  pairs ignore it. The project file keeps the choice under kelvin.track_directions.",
    args: &[
        ArgDef::new("layer", ArgKind::Text, "A copper layer such as F.Cu.").required(),
        ArgDef::new("direction", ArgKind::Text, "horizontal, vertical, or none to clear the choice.").values(&["none", "horizontal", "vertical"]).required(),
    ],
    kicad_actions: &[],
    run: set_track_direction,
};

fn set_track_direction(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let layer = super::pcb_route::copper_layer(commit.design().pcb(), args.text("layer"))?;
    let direction = TrackDirection::of_name(args.text("direction"));
    commit.edit_project(|file| {
        let mut directions = TrackDirections::read(Some(file));
        directions.set(layer, direction);
        directions.write(file);
        Ok(())
    })?;
    commit.output(json!({ "layer": layer.name(), "direction": args.text("direction") }));
    Ok(())
}
