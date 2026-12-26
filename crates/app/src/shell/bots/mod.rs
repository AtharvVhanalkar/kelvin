mod act;
mod composer;
mod crew_map;
mod cursors;
mod design;
mod faces;
mod list;
mod page;
mod picker;
mod places;
pub(super) mod scenes;
mod thread;

use std::collections::BTreeMap;
use std::path::PathBuf;

use kelvin_ax::bots::{Bot, Model};
use kelvin_ax::crew::{Crew, Member, Phase};
use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, col, el, row};

use super::State;
use super::frame::{BAR_H, Frame};
use super::{confirm, stage, titlebar, toasts};
use crate::theme::{space, step};

pub(super) use design::design_left;

const COLUMN: f32 = 760.0;
const LIST_MIN: f32 = 272.0;
const LIST_MAX: f32 = 320.0;
const LIST_SMALL: f32 = 72.0;
const PHONE: f32 = 700.0;
const TIGHT: f32 = 1240.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Here {
    New { bot: String, project: Option<PathBuf> },
    Chat { chat: String, member: String },
    Page(String),
    Accounts,
    History,
}

impl Default for Here {
    fn default() -> Self {
        Here::New { bot: "projects".into(), project: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Crew,
    Design,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Ready,
    SignedOut,
    Limit,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub key: String,
    pub name: String,
    pub like: Option<kelvin_ax::programs::agents::Like>,
    pub models: Vec<Offered>,
    pub standing: Standing,
}

pub struct Chat {
    pub id: String,
    pub bot: String,
    pub project: Option<PathBuf>,
    pub title: String,
    pub crew: Crew,
    pub draft: String,
    pub unread: bool,
    pub held: bool,
}

#[derive(Default)]
pub struct Desk {
    pub shown: bool,
    pub here: Here,
    pub side: Option<Side>,
    pub chats: Vec<Chat>,
    pub bots: BTreeMap<String, Bot>,
    pub order: Vec<String>,
    pub edit: TextEdit,
    pub small: bool,
    pub drawer: bool,
    pub picking: Option<picker::Picking>,
    pub accounts: Vec<Account>,
    pub model: Model,
    pub helpers: Vec<Model>,
    pub list: list::Own,
    pub thread: thread::Own,
    pub map: crew_map::Own,
    pub page: page::Own,
    pub picker: picker::Own,
    pub places: places::Own,
    pub problem: Option<String>,
}

impl Desk {
    pub fn chat(&self) -> Option<&Chat> {
        let Here::Chat { chat, .. } = &self.here else { return None };
        self.chats.iter().find(|known| known.id == *chat)
    }

    pub fn member(&self) -> Option<&Member> {
        let Here::Chat { member, .. } = &self.here else { return None };
        self.chat()?.crew.member(member)
    }

    pub fn bot(&self, id: &str) -> Option<&Bot> {
        self.bots.get(id)
    }

    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.bots.get(id).map_or(id, |bot| bot.name.as_str())
    }

    pub fn latest(&self, bot: &str) -> Option<&Chat> {
        self.chats.iter().rev().find(|chat| chat.bot == bot)
    }

    pub fn account(&self, key: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.key == key)
    }
}

fn busy(phase: &Phase) -> bool {
    matches!(phase, Phase::Ready | Phase::Working | Phase::Waiting | Phase::Parked)
}

fn list_width(s: &State, width: f32) -> f32 {
    if width < PHONE {
        0.0
    } else if s.bots.small || s.bots.side.is_some() && width < TIGHT {
        LIST_SMALL
    } else {
        (width * 0.21).clamp(LIST_MIN, LIST_MAX)
    }
}

fn side_left(s: &State, width: f32) -> Option<f32> {
    s.bots.side?;
    let list = list_width(s, width);
    Some(if width < PHONE { 0.0 } else { list + ((width - list) * 0.46).clamp(360.0, 640.0) })
}

pub(in crate::shell) fn root(s: &State, cx: &Cx<State>, frame: &Frame) -> El {
    let c = &s.theme.c;
    let [width, height] = frame.window;
    let leading = titlebar::leading(cx) + step::S3;
    let list = list_width(s, width);
    let side = side_left(s, width);
    let room = (side.unwrap_or(width) - list).max(0.0);
    let page = room.min(COLUMN + 2.0 * step::S6);
    let main = match &s.bots.here {
        Here::New { .. } | Here::Chat { .. } => thread::view(s, page, height),
        Here::Page(_) => page::view(s, page),
        Here::Accounts => places::accounts(s, page),
        Here::History => places::history(s, page),
    };
    let chat = col().key("bots-main").pin(Some(list), Some(0.0), side.map(|x| width - x).or(Some(0.0)), Some(0.0))
        .fill(c.raised).clip_rounded(0.0)
        .child(places::head(s, room, if list == 0.0 { leading } else { step::S4 }))
        .child(row().min_h(0.0).grow(1.0).justify_center().child(col().w(page).min_w(0.0).min_h(0.0).child(main)));
    el().key("shell").w_full().h_full().fill(c.raised).on_window_focus(stage::window_focus)
        .children((list > 0.0 && side != Some(0.0)).then(|| list::view(s, list, leading)))
        .children((room > 0.0).then_some(chat))
        .children(side.and_then(|x| match s.bots.side? {
            Side::Crew => Some(el().key("bots-side").pin(Some(x), Some(BAR_H), Some(0.0), Some(0.0)).fill(c.ground).border_sides([0.0, 0.0, 0.0, 0.5], c.rule).child(crew_map::view(s, width - x, height - BAR_H))),
            Side::Design => Some(design::view(s, frame, x, cx.env().scale)),
        }))
        .children(side.map(|x| design::bar(s, x, width - x)))
        .children((s.bots.drawer && list == 0.0).then(|| list::view(s, width.min(LIST_MAX), leading)))
        .child(col().pin(None, None, Some(space::EDGE), Some(90.0)).child(toasts::view(s)))
        .children(confirm::view(s, [width, height]))
}

pub(in crate::shell) fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match &ev.key {
        Key::Escape => act::back(s, tx),
        Key::Text(typed) if !ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd && matches!(s.bots.here, Here::New { .. } | Here::Chat { .. }) => {
            s.bots.edit.paste(typed);
            tx.focus(composer::INPUT, false);
            true
        }
        _ => false,
    }
}
