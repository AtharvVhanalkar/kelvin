use kelvin_engine::core::Engine;
use kelvin_engine::parts::plan::{Connection, Part, Plan};
use kelvin_engine::xray::{self, Load, PinRef, Setup, Supply};
use kelvin_plugins::{Caller, Level, Mode, Script};
use serde::Serialize;
use serde_json::{Value, json};

use super::Check;

const VOLTS: f64 = 5.0;
const TOLERANCE: f64 = 0.01;

#[derive(Serialize)]
pub(crate) struct LoadBank {
    pub setup: Setup,
    nominal_amps: f64,
    netlist: String,
    hottest_high_c: Option<f64>,
    part_watts: Option<f64>,
    operating_points: Vec<Value>,
}

fn terminals(part: &Part) -> Option<(PinRef, PinRef)> {
    let pin = |net: &str| {
        let pin = part.pins.iter().find(|p| matches!(&p.connection, Connection::Net(name) if name == net))?;
        Some(PinRef::new(&part.reference, &pin.number))
    };
    Some((pin("+5V")?, pin("GND").or_else(|| pin("/GND"))?))
}

impl LoadBank {
    pub fn from_plan(plan: &Plan, power: &str) -> Option<Self> {
        let mut setup = Setup::default();
        let mut nominal_amps = 0.0;
        let mut netlist = format!("Resistive load at nominal voltage\nV1 feed 0 DC {VOLTS}\n");
        for part in &plan.parts {
            let (positive, ground) = terminals(part)?;
            let ohms = match part.mpn.as_str() {
                "KH-2.54PH180-1X2P-L11.5" => {
                    if !setup.supplies.is_empty() || positive.pad != "1" || ground.pad != "2" {
                        return None;
                    }
                    let stated = power.trim();
                    if !matches!(stated, "5 V" | "5V" | "5 V DC" | "5V DC")
                        && stated != format!("5 V DC, {} pin 1 positive, pin 2 ground", part.reference) {
                        return None;
                    }
                    for (pin, volts) in [(positive, VOLTS), (ground, 0.0)] {
                        setup.supplies.push(Supply {
                            pins: vec![pin], volts, return_pins: Vec::new(), sense: None,
                            guessed: None, source: stated.into(),
                        });
                    }
                    continue;
                }
                "0603WAF1001T5E" => 1000.0,
                "0603WAF4701T5E" => 4700.0,
                _ => return None,
            };
            let amps = VOLTS / (ohms * (1.0 - TOLERANCE));
            nominal_amps += VOLTS / ohms;
            netlist.push_str(&format!("R{} feed 0 {ohms}\n", setup.loads.len() / 2 + 1));
            for (pin, amps) in [(positive, amps), (ground, -amps)] {
                setup.loads.push(Load {
                    pin, amps, guessed: None,
                    source: format!("{} at {VOLTS} V, {ohms} Ω minus 1%, 100 mW at 70 °C", part.mpn),
                });
            }
        }
        if setup.supplies.is_empty() || setup.loads.is_empty() {
            return None;
        }
        netlist.push_str(".op\n.end\n");
        Some(Self { setup, nominal_amps, netlist, hottest_high_c: None, part_watts: None, operating_points: Vec::new() })
    }

    pub fn thermal(&mut self, report: &xray::Report) -> Result<(), String> {
        let high = report.hottest_high_c.filter(|v| v.is_finite()).ok_or("Missing peak temperature estimate.")?;
        let watts = report.part_watts;
        if !watts.is_finite() || watts <= 0.0 || !report.heat_left_out.is_empty() {
            return Err("The heat estimate does not cover all the resistors.".into());
        }
        self.hottest_high_c = Some(high);
        self.part_watts = Some(watts);
        if high > 70.0 {
            return Err("Check resistor derating above 70 °C.".into());
        }
        for load in &self.setup.loads {
            if !report.pins.iter().any(|p| p.pin == load.pin && p.amps == load.amps && p.volts.is_some_and(f64::is_finite)) {
                return Err(format!("No solved current at {}.", load.pin));
            }
            if load.amps > 0.0 && !report.paths.iter().any(|p| p.pins.contains(&load.pin)) {
                return Err(format!("No solved path to {}.", load.pin));
            }
        }
        Ok(())
    }

    pub fn simulate(&mut self, engine: &mut Engine) -> Result<Check, String> {
        let mut script = Script::agent("return kelvin.sim.run(params)", Caller::Server(Level::Project));
        script.params = json!({"netlist": self.netlist, "command": ".op", "timeout": 30});
        let reply = kelvin_plugins::run(engine, script, Mode::Preview).result
            .map_err(|e| format!("{}: {}", e.error, e.cause))?.ok_or("No DC simulation result.")?;
        if reply["ok"] != true || reply["type"] != "OP" || reply["command"] != ".op"
            || !reply["problems"].as_array().is_some_and(Vec::is_empty) {
            return Err(format!("No complete DC operating point. {}", reply["problems"]));
        }
        self.operating_points = reply["operating_points"].as_array().ok_or("Missing DC operating point.")?.clone();
        for (name, unit, expected) in [("V(feed)", "V", VOLTS), ("I(v1)", "A", -self.nominal_amps)] {
            let point = self.operating_points.iter().find(|p| p["name"] == name && p["unit"] == unit);
            let value = point.and_then(|p| p["value"].as_f64()).ok_or_else(|| format!("Missing {name}."))?;
            if (value - expected).abs() > 1e-8 {
                return Err(format!("{name} is {value} {unit}, expected {expected} {unit}."));
            }
        }
        Ok(Check::finish(Vec::new(), Vec::new(), Vec::new()))
    }
}
