use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use kelvin_engine::core::DocId;
use kelvin_engine::fab::house::House;
use kelvin_engine::fab::order::{self, Staged};

use super::State;
use super::confirm::{self, Dialog, Icon, Reply};
use crate::project_manager::files;
use crate::shell::feedback::Kind;

#[derive(Default)]
pub struct Order {
    sending: Option<(u64, Receiver<Result<String, String>>)>,
}

impl Order {
    pub fn sending(&self) -> bool {
        self.sending.is_some()
    }
}

fn size_line(bytes: usize) -> String {
    if bytes < 1024 * 1024 { format!("{} kB", bytes.div_ceil(1024)) } else { format!("{} MB", bytes.div_ceil(1024 * 1024)) }
}

fn details(staged: &Staged) -> String {
    let uploads = staged.house == House::Pcbway;
    let mut lines = Vec::new();
    if staged.failed_checks > 0 {
        let checks = if staged.failed_checks == 1 { "check" } else { "checks" };
        lines.push(format!("Fab Bundle: {} {checks} failed. Read the preflight sheet first.", staged.failed_checks));
        lines.push(String::new());
    }
    if uploads {
        lines.push("Sent with the file:".to_owned());
        lines.push(format!("Board size: {} x {} mm", staged.width_mm, staged.height_mm));
        lines.push(format!("Copper layers: {}", staged.copper_layers));
        lines.push(String::new());
        lines.push("Not sent. Choose these on PCBWay:".to_owned());
    } else {
        lines.push("Choose these on JLCPCB:".to_owned());
    }
    let sent = |label: &str| uploads && matches!(label, "Layers" | "Board size");
    lines.extend(staged.sheet.iter().filter(|(label, _)| !sent(label)).map(|(label, value)| format!("{label}: {value}")));
    if staged.sheet.iter().any(|(label, value)| label == "Assembly" && value == "yes") {
        lines.push(format!("For assembly, also upload {} and {} yourself.", staged.bom, staged.placements));
    }
    lines.join("\n")
}

impl State {
    pub(super) fn order_board(&mut self, report: &Path) {
        if self.order.sending() {
            return;
        }
        let Some(engine) = &self.engine else { return };
        if engine.modified().contains(&DocId::Board) {
            self.say(Kind::Refusal { near: None }, "Save the board first", "Then run Fab Bundle again, so the order matches the board.");
            return;
        }
        match order::stage(report, &engine.design().file(DocId::Board)) {
            Ok(staged) => self.ask_to_order(staged),
            Err(error) => self.say(Kind::Refusal { near: None }, "Cannot order this export", error.to_string()),
        }
    }

    fn ask_to_order(&mut self, staged: Staged) {
        let nonce = self.engine_nonce;
        let name = staged.zip_name();
        let extra = details(&staged);
        let dialog = if staged.house == House::Pcbway {
            let message = format!(
                "{name} ({}, {} Gerber and drill files) goes to www.pcbway.com over the upload that PCBWay made for its KiCad plugin. PCBWay does not document it for other programs. Your browser then opens PCBWay, where you check the order and pay. Kelvin never orders or pays.",
                size_line(staged.zip_bytes()),
                staged.files
            );
            Dialog::new("Send Gerbers to PCBWay?", &message, move |s, answer| {
                if answer.reply == Reply::Ok && s.engine_nonce == nonce {
                    s.send_order(staged);
                }
            })
            .buttons(&[(Reply::Ok, "Send to PCBWay"), (Reply::Cancel, "Cancel")], Some(Reply::Cancel))
        } else {
            let message = format!("Kelvin sends nothing to JLCPCB: it has no upload open to Kelvin. Upload {name} on the quote page yourself, check the order and pay there.");
            Dialog::new("Order from JLCPCB", &message, move |s, answer| {
                if answer.reply == Reply::Ok && s.engine_nonce == nonce {
                    if let Some(folder) = staged.zip.parent() {
                        files::launch(folder);
                    }
                    open_page(order::JLCPCB_QUOTE);
                }
            })
            .buttons(&[(Reply::Ok, "Open JLCPCB and folder"), (Reply::Cancel, "Cancel")], Some(Reply::Ok))
        };
        confirm::show(self, dialog.icon(Icon::Question).extra(&extra));
    }

    fn send_order(&mut self, staged: Staged) {
        let (send, receive) = std::sync::mpsc::channel();
        let waker = self.waker.clone();
        let started = std::thread::Builder::new().name("kelvin-order-upload".into()).spawn(move || {
            if send.send(order::send_to_pcbway(&staged).map_err(|error| error.to_string())).is_ok()
                && let Some(waker) = waker
            {
                waker();
            }
        });
        match started {
            Ok(_) => {
                self.order.sending = Some((self.engine_nonce, receive));
                self.say(Kind::Progress, "Sending to PCBWay", "Your browser opens when the upload is done.");
            }
            Err(error) => self.say(Kind::Refusal { near: None }, "The upload did not start", error.to_string()),
        }
    }
}

fn open_page(address: &str) {
    files::launch(&PathBuf::from(address));
}

pub(super) fn poll(s: &mut State) -> bool {
    let Some((nonce, receive)) = &s.order.sending else { return false };
    let result = match receive.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => Err("the upload stopped without an answer".to_owned()),
    };
    let same_project = *nonce == s.engine_nonce;
    s.order.sending = None;
    match result {
        Ok(page) if same_project => {
            open_page(&page);
            s.say(Kind::Info, "Sent to PCBWay", "Check the options and pay in your browser.");
        }
        Ok(_) => s.say(Kind::Info, "Sent to PCBWay", "The project changed, so Kelvin did not open the order page."),
        Err(error) => confirm::display_error_message(s, "Kelvin could not send the files to PCBWay. PCBWay may have received them. Check your PCBWay cart before you send again.", &error),
    }
    true
}

#[cfg(test)]
mod tests {
    use kelvin_engine::fab::bundle::{Options, build};
    use rune::{Key, KeyEvent, Mods, Tx};

    use super::*;

    const BOARD: &str = r#"(kicad_pcb
	(version 20260206)
	(generator "pcbnew")
	(generator_version "10.0")
	(general (thickness 1.6))
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(net 0 "")
	(gr_rect (start 100 100) (end 140 130) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "11111111-1111-1111-1111-111111111111"))
)
"#;

    #[test]
    fn enter_on_the_pcbway_question_sends_nothing() {
        let folder = crate::test_ref::scratch("order-enter");
        let board = folder.join("t.kicad_pcb");
        std::fs::write(&board, BOARD).unwrap();
        let built = build(&Options { house: House::Pcbway, board: board.clone(), out: folder.join("out"), check_zones: false, smd_only: false, drc: false }).unwrap();
        let mut s = crate::shell::test_support::opened(board);
        s.order_board(&built.report);
        assert_eq!(s.confirm.asking(), Some("Send Gerbers to PCBWay?"));
        confirm::on_key(&mut s, &KeyEvent { key: Key::Enter, mods: Mods::default() }, &mut Tx::default());
        assert!(s.confirm.asking().is_none() && !s.order.sending(), "Enter started an upload");
    }
}
