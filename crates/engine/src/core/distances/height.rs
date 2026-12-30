use super::{ArgDef, ArgKind, CommandDef, CommandError, Design, Distance};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightLimit {
    pub name: String,
    pub bottom: bool,
    pub min_nm: [i32; 2],
    pub max_nm: [i32; 2],
    pub height_nm: i32,
}

impl Design {
    pub fn height_limits(&self) -> impl Iterator<Item = &HeightLimit> {
        self.distances.iter().filter_map(|entry| match entry {
            Distance::Height(limit) => Some(limit),
            Distance::Lock(_) => None,
        })
    }
}

pub(in crate::core) const SET_HEIGHT: CommandDef = CommandDef {
    name: "board.set_height_limit",
    title: "Set a component height limit",
    description: "Name a rectangle on the board. Reuse its name to change the limit. Run design checks to find parts that rise above it.",
    effects: &[],
    kicad_actions: &[],
    args: &[
        ArgDef::new("name", ArgKind::Text, "Area name, such as Under the lid.").required(),
        ArgDef::new("side", ArgKind::Text, "Board face.")
            .values(&["top", "bottom"])
            .default("\"top\""),
        ArgDef::new(
            "first",
            ArgKind::Point,
            "First corner in board coordinates.",
        )
        .required(),
        ArgDef::new(
            "second",
            ArgKind::Point,
            "Opposite corner in board coordinates.",
        )
        .required(),
        ArgDef::new(
            "height",
            ArgKind::Length,
            "Maximum height above the board face.",
        )
        .required(),
    ],
    run: |commit, args| {
        let name = args.text("name").trim();
        let height_nm = args.length("height");
        if commit.design().board.is_none() {
            return Err(CommandError::Refused("Open a board first.".into()));
        }
        if name.is_empty() || height_nm < 0 {
            return Err(CommandError::Refused(
                "Name the area and enter a height of zero or more.".into(),
            ));
        }
        let point = |key: &str| {
            let [x, y] = args.point(key);
            let convert = |v| {
                i32::try_from(v).map_err(|_| {
                    CommandError::Refused(
                        "Choose a corner within the board coordinate range.".into(),
                    )
                })
            };
            Ok::<_, CommandError>([convert(x)?, convert(y)?])
        };
        let a = point("first")?;
        let b = point("second")?;
        if a[0] == b[0] || a[1] == b[1] {
            return Err(CommandError::Refused(
                "Choose opposite corners of a rectangle with width and height.".into(),
            ));
        }
        let mut entries = commit.design().distances.clone();
        entries.retain(|entry| !matches!(entry,Distance::Height(h) if h.name==name));
        entries.push(Distance::Height(HeightLimit {
            name: name.to_owned(),
            bottom: args.text("side") == "bottom",
            height_nm,
            min_nm: std::array::from_fn(|i| a[i].min(b[i])),
            max_nm: std::array::from_fn(|i| a[i].max(b[i])),
        }));
        commit.set_distances(entries);
        Ok(())
    },
};
