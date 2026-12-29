// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_sexpr footprint model parsing and formatting.

use crate::pcb::lexer::Lexer;
use crate::pcb::text::{Field, FieldId};

use super::{Out, Parser, Result, Tok, format_double2str, quote};

fn i32_matches_str(value: i32, text: &str) -> bool {
    let mut buf = [0u8; 11];
    let mut n = 0;
    let negative = value < 0;
    let mut v = i64::from(value).unsigned_abs();
    if v == 0 {
        buf[0] = b'0';
        n = 1;
    } else {
        while v > 0 {
            buf[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
    }
    let bytes = text.as_bytes();
    if bytes.len() != n + usize::from(negative) {
        return false;
    }
    let mut at = 0;
    if negative {
        if bytes[0] != b'-' {
            return false;
        }
        at = 1;
    }
    while n > 0 {
        n -= 1;
        if bytes[at] != buf[n] {
            return false;
        }
        at += 1;
    }
    true
}

pub(super) fn field_name_matches(field: &Field, name: &str) -> bool {
    match field.id {
        FieldId::Reference => name == "Reference",
        FieldId::Value => name == "Value",
        FieldId::Footprint => name == "Footprint",
        FieldId::Datasheet => name == "Datasheet",
        FieldId::Description => name == "Description",
        FieldId::User if field.name.is_empty() => name.strip_prefix("Field").is_some_and(|rest| i32_matches_str(field.ordinal, rest)),
        FieldId::User => field.name == name,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model3d {
    pub filename: String,
    pub offset: [f64; 3],
    pub scale: [f64; 3],
    pub rotation: [f64; 3],
    pub opacity: f64,
    pub show: bool,
}

impl Parser<'_> {
    pub(super) fn parse_3d_model(&mut self) -> Result<Model3d> {
        if !Lexer::is_symbol(self.lx.cur_tok()) && self.lx.cur_tok() != Tok::Number {
            return Err(self.lx.expecting("a symbol or number"));
        }
        let mut model = Model3d {
            filename: self.text(),
            offset: [0.0; 3],
            scale: [1.0; 3],
            rotation: [0.0; 3],
            opacity: 1.0,
            show: true,
        };
        let xyz = |p: &mut Parser| -> Result<[f64; 3]> {
            p.need_left()?;
            p.next()?;
            if !p.is("xyz") {
                return Err(p.lx.expecting("xyz"));
            }
            let v = [p.parse_double("x value")?, p.parse_double("y value")?, p.parse_double("z value")?];
            p.need_right()?;
            p.need_right()?;
            Ok(v)
        };
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                self.next()?;
            }
            let token = self.keyword();
            match token.as_str() {
                "at" => {
                    let v = xyz(self)?;
                    let inch = f64::from(25.4f32);
                    model.offset = [v[0] * inch, v[1] * inch, v[2] * inch];
                }
                "hide" => model.show = !self.parse_maybe_absent_bool(true)?,
                "opacity" => model.opacity = self.closing(|p| p.parse_double("opacity value"))?,
                "offset" => model.offset = xyz(self)?,
                "scale" => model.scale = xyz(self)?,
                "rotate" => model.rotation = xyz(self)?,
                _ => return Err(self.lx.expecting("at, hide, opacity, offset, scale, or rotate")),
            }
        }
        Ok(model)
    }
}

impl Out<'_> {
    pub(super) fn format_3d_model(&mut self, model: &Model3d) {
        if model.filename.is_empty() {
            return;
        }
        self.print(&format!("(model {}", quote(&model.filename)));
        if !model.show {
            self.format_bool("hide", true);
        }
        if model.opacity != 1.0 {
            self.print(&format!("(opacity {:.4})", model.opacity));
        }
        let triple = |v: &[f64; 3]| format!("{} {} {}", format_double2str(v[0]), format_double2str(v[1]), format_double2str(v[2]));
        self.print(&format!("(offset (xyz {}))", triple(&model.offset)));
        self.print(&format!("(scale (xyz {}))", triple(&model.scale)));
        self.print(&format!("(rotate (xyz {}))", triple(&model.rotation)));
        self.print(")");
    }
}
