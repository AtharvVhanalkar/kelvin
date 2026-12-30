use kelvin_engine::font::{Font, HAlign, Metrics, TextAttributes, VAlign, get_font, strings::escape_html};
use kelvin_engine::geom::{V2, V2D};
use kelvin_engine::pcb::units::{IU_PER_MILS, mm_to_iu};
use kelvin_engine::plot::{
    PageSettings, Plotter,
    pdf::PdfPlotter,
    plotter::{BitmapType, PlotImage},
};
use kelvin_engine::sch::items::base64_encode;
use kelvin_engine::settings::color4d::Color4d;

use super::{Section, Table};

pub(super) fn html(name: &str, sections: &[Section]) -> String {
    let mut out = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{}</title>
<style>
body{{margin:auto;max-width:860px;padding:4vw;color:#19262b;font:17px/1.48 system-ui,sans-serif;overflow-wrap:anywhere}}
section{{padding:28px 0;border-top:1px solid #adc0c5}}small,th{{color:#186057;font-weight:600}}h1,h2{{line-height:1.15;margin:.5em 0}}p{{white-space:pre-line;max-width:70ch}}img{{width:100%;display:block}}table{{border-collapse:collapse;width:100%;font-size:14px;font-variant-numeric:tabular-nums}}td,th{{text-align:left;vertical-align:top;padding:8px 6px;border-bottom:1px solid #dae1e2}}div{{overflow:auto;margin:20px 0}}tr,img{{break-inside:avoid}}@media print{{body{{padding:0;font-size:11pt}}section{{break-before:page;border:0;padding:0}}section:first-of-type{{break-before:auto}}table{{font-size:9pt}}div{{overflow:visible}}}}@page{{margin:15mm}}
</style><body><h1>{}</h1>"#,
        escape_html(name),
        escape_html(name)
    );
    for s in sections {
        out.push_str(&format!("<section><small>{}</small><h2>{}</h2>", escape_html(&s.label), escape_html(&s.title)));
        if let Some(bytes) = &s.image {
            out.push_str(&format!(r#"<img alt="{}" src="data:image/png;base64,{}">"#, escape_html(&s.title), base64_encode(bytes)));
        }
        for line in &s.lines {
            out.push_str(&format!("<p>{}</p>", escape_html(line)));
        }
        for table in &s.tables {
            out.push_str("<div><table><thead><tr>");
            for h in &table.header {
                out.push_str(&format!("<th>{}</th>", escape_html(h)));
            }
            out.push_str("</tr></thead><tbody>");
            for row in &table.rows {
                out.push_str("<tr>");
                for cell in row {
                    out.push_str(&format!("<td>{}</td>", escape_html(cell)));
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table></div>");
        }
        out.push_str("</section>");
    }
    out.push_str("</body></html>");
    out
}

pub(super) fn pixels(png: &[u8]) -> Result<PlotImage, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().map_err(|e| e.to_string())?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("Image too large")?];
    let info = reader.next_frame(&mut rgba).map_err(|e| e.to_string())?;
    match info.color_type {
        png::ColorType::Rgb => rgba = rgba.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Rgba => (),
        _ => return Err("Render an RGB image for the guide.".into()),
    }
    Ok(PlotImage {
        kind: BitmapType::Png,
        width: info.width as i32,
        height: info.height as i32,
        rgba,
        has_alpha: true,
        mask: None,
        palette: false,
        resolution: None,
        opacity: 1.,
    })
}

fn point(x: f64, y: f64) -> V2 {
    V2::new(mm_to_iu(x), mm_to_iu(y))
}

struct Print<'a> {
    plot: PdfPlotter,
    font: Font,
    bold: Font,
    name: &'a str,
    page: usize,
    y: f64,
}

const INK: Color4d = Color4d::new(0.09, 0.15, 0.18, 1.);
const ACCENT: Color4d = Color4d::new(0.06, 0.34, 0.32, 1.);

impl Print<'_> {
    fn text(&mut self, x: f64, y: f64, size: f64, value: &str, bold: bool, color: Color4d) {
        let font = if bold { &self.bold } else { &self.font };
        let attrs = TextAttributes {
            size: point(size, size),
            halign: HAlign::Left,
            valign: VAlign::Center,
            stroke_width: mm_to_iu(size * 0.12),
            ..Default::default()
        };
        self.plot.plot_text(point(x, y), &color, value, &attrs, Some(font.clone()), &Metrics::DEFAULT, None);
    }

    fn wrap(&self, value: &str, width: f64, size: f64, bold: bool) -> Vec<String> {
        let font = if bold { &self.bold } else { &self.font };
        let fits = |s: &str| font.string_boundary_limits(s, point(size, size), 0, false, false, &Metrics::DEFAULT).x <= mm_to_iu(width);
        let mut lines = Vec::new();
        for line in value.lines() {
            let mut current = String::new();
            for word in line.split_whitespace() {
                if !current.is_empty() {
                    if fits(&format!("{current} {word}")) {
                        current.push(' ');
                    } else {
                        lines.push(std::mem::take(&mut current));
                    }
                }
                if word.len() < 100 && fits(word) {
                    current.push_str(word);
                } else {
                    for ch in word.chars() {
                        if !fits(&format!("{current}{ch}")) {
                            lines.push(std::mem::take(&mut current));
                        }
                        current.push(ch);
                    }
                }
            }
            lines.push(current);
        }
        lines
    }

    fn page(&mut self, label: &str) {
        self.page += 1;
        if self.page == 1 {
            self.plot.start_plot_named("1", label);
        } else {
            self.plot.close_page();
            self.plot.start_page(&self.page.to_string(), label, "", "");
        }
        let name = self.wrap(self.name, 142., 2.4, false);
        self.text(16., 266., 2.4, name.first().map_or("", String::as_str), false, INK);
        self.text(181., 266., 2.4, &format!("{:02}", self.page), false, INK);
        self.y = 17.;
        for line in self.wrap(label, 177., 2.65, true) {
            self.text(16., self.y, 2.65, &line, true, ACCENT);
            self.y += 6.;
        }
        self.y += 5.;
    }

    fn paragraph(&mut self, label: &str, text: &str, title: bool) {
        let size = if title { 5.8 } else { 2.95 };
        for line in self.wrap(text, 177., size, title) {
            if self.y > 252. {
                self.page(label);
            }
            self.text(16., self.y, size, &line, title, INK);
            self.y += size * 2.1;
        }
        self.y += 3.;
    }

    fn table(&mut self, label: &str, table: &Table) {
        let widths: &[f64] = match table.header.len() {
            5 => &[42., 57., 49., 15., 15.],
            8 => &[23., 28., 28., 25., 22., 24., 14., 14.],
            _ => unreachable!("parts or wiring"),
        };
        let header = |this: &mut Self| {
            let mut x = 16.;
            for (h, w) in table.header.iter().zip(widths) {
                this.text(x, this.y, 2.25, h, true, ACCENT);
                x += w;
            }
            this.y += 7.;
        };
        if self.y > 238. {
            self.page(label);
        }
        header(self);
        for row in &table.rows {
            let cells: Vec<_> = row.iter().zip(widths).map(|(c, w)| self.wrap(c, w - 3., 2.35, false)).collect();
            let n = cells.iter().map(Vec::len).max().unwrap_or(1);
            if self.y + n as f64 * 4.65 > 254. && self.y > 36. {
                self.page(label);
                header(self);
            }
            for i in 0..n {
                if self.y > 253. {
                    self.page(label);
                    header(self);
                }
                let mut x = 16.;
                for (cell, w) in cells.iter().zip(widths) {
                    if let Some(line) = cell.get(i) {
                        self.text(x, self.y, 2.35, line, false, INK);
                    }
                    x += w;
                }
                self.y += 4.65;
            }
            self.y += 2.;
        }
        self.y += 5.;
    }
}

pub(super) fn pdf(name: &str, sections: &[Section], dir: &std::path::Path, letter: bool) -> Result<Vec<u8>, String> {
    let files = [dir.join("Inter-Regular.ttf"), dir.join("Inter-SemiBold.ttf")];
    std::fs::write(&files[0], include_bytes!("../../../app/assets/fonts/Inter-Regular.ttf")).map_err(|e| e.to_string())?;
    std::fs::write(&files[1], include_bytes!("../../../app/assets/fonts/Inter-SemiBold.ttf")).map_err(|e| e.to_string())?;
    let mut plot = PdfPlotter::new();
    let (w, h) = if letter { (215.9, 279.4) } else { (210., 297.) };
    plot.set_page_settings(PageSettings {
        size_mils: V2D::new(w / 0.0254, h / 0.0254),
        type_name: if letter { "Letter" } else { "A4" }.into(),
        portrait: true,
    });
    plot.set_viewport(V2::ZERO, IU_PER_MILS / 10., 1., false);
    plot.set_creator("Kelvin");
    plot.set_color_mode(true);
    let mut p = Print { plot, name, font: get_font("Inter", false, false, &files), bold: get_font("Inter", true, false, &files), page: 0, y: 0. };
    for s in sections {
        p.page(&s.label);
        p.paragraph(&s.label, &s.title, true);
        if let Some(bytes) = &s.image {
            let image = pixels(bytes)?;
            let height = 178. * f64::from(image.height) / f64::from(image.width);
            if p.y + height > 250. {
                p.page(&s.label);
            }
            p.plot.plot_image(&image, point(105., p.y + height / 2.), 178e6 / f64::from(image.width));
            p.y += height + 9.;
        }
        for line in &s.lines {
            p.paragraph(&s.label, line, false);
        }
        for table in &s.tables {
            p.table(&s.label, table);
        }
    }
    if !p.plot.end_plot() {
        return Err("Could not finish the guide PDF.".into());
    }
    Ok(p.plot.output)
}
