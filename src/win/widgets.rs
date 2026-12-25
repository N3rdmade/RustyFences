use super::*;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc::*,
};
pub fn powershell(script: &str) -> Command {
    let system =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    let mut process = Command::new(system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    process.creation_flags(0x08000000).args([
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script,
    ]);
    process
}
struct Worker {
    send: Sender<Value>,
    get: Receiver<Value>,
}
fn start(kind: u8) -> Worker {
    let (send, rx) = channel::<Value>();
    let (output, get) = channel();
    std::thread::spawn(move || {
        if kind == 1 {
            let Ok(mut child) = powershell(include_str!("monitor.ps1"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else {
                return;
            };
            let mut input = child.stdin.take().unwrap();
            let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
            while rx.recv().is_ok() {
                if input.write_all(b"sample\n").is_err() {
                    break;
                }
                let Some(Ok(line)) = lines.next() else { break };
                if output
                    .send(
                        serde_json::from_str(line.trim_start_matches('\u{feff}'))
                            .unwrap_or_default(),
                    )
                    .is_err()
                {
                    break;
                }
            }
            drop(input);
            let _ = child.kill();
            let _ = child.wait();
        }
    });
    Worker { send, get }
}
#[derive(Default)]
pub struct Widget {
    pub loot: loot_widget::Loot,
    worker: Option<Worker>,
    pub next: u64,
    pending: bool,
    pub data: Value,
    graphs: HashMap<String, Vec<f64>>,
    status: String,
    pub offset: usize,
    pub drag: Option<(usize, i32, i32)>,
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
impl Widget {
    pub(super) fn from_panel(p: &Panel) -> Self {
        let v = &p.extra.view;
        Self {
            offset: v.monitor.min(65535),
            loot: loot_widget::Loot::restore_view(v),
            ..Self::default()
        }
    }
    pub(super) fn view(&self, scroll: i32) -> features::View {
        let mut v = features::View { scroll, monitor: self.offset, ..Default::default() };
        self.loot.capture_view(&mut v);
        v
    }

    pub fn pause(&mut self) {
        self.loot.pause();
        self.worker = None;
        self.pending = false;
        self.next = 0;
    }

    pub fn rows(&self) -> &[Value] {
        self.data["rows"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub fn tick(&mut self, p: &Panel) -> bool {
        let kind = p.extra.kind;
        if kind == crate::loot::KIND { return self.loot.tick(p); }
        if kind != 1 {
            return false;
        }
        let now = unsafe { GetTickCount64() };
        if self.pending {
            match self.worker.as_ref().unwrap().get.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(_) => {
                    self.worker = None;
                    self.status = "Data source unavailable".into();
                    self.next = now + 15000;
                }
                Ok(v) => {
                    self.status = if v["rows"].as_array().is_some_and(|r| !r.is_empty()) {
                        String::new()
                    } else {
                        "Counters unavailable".into()
                    };
                    if kind == 1 {
                        if let Some(rows) = v["rows"].as_array() {
                            for r in rows {
                                if let Some(value) = r["value"].as_f64() {
                                    let g =
                                        self.graphs.entry(text(&r["key"]).to_owned()).or_default();
                                    if g.len() >= 60 {
                                        g.remove(0);
                                    }
                                    g.push(value.clamp(0., 100.));
                                }
                            }
                        }
                    }
                    self.data = v;
                    self.offset = self.offset.min(self.rows().len().saturating_sub(1));
                    if p.extra.graph == 8 {
                        self.offset = self.offset.min(self.rows().len().saturating_sub(4));
                    }
                    self.next = now + 1700;
                }
            }
            self.pending = false;
            return true;
        }
        if now >= self.next {
            let w = self.worker.get_or_insert_with(|| start(1));
            self.pending = w.send.send(Value::Null).is_ok();
            if !self.pending {
                self.pause();
                self.next = now + 15000;
            }
        }
        false
    }
    pub fn scroll(&mut self, delta: i32) {
        self.offset = (self.offset as i32 - delta)
            .clamp(0, self.rows().len().saturating_sub(1) as i32) as usize;
    }
}
pub unsafe fn draw(dc: HDC, s: &State, b: i32, fg: u32, accent: u32) {
    let a = &s.widget;
    let w = s.p.w;
    let style = s.p.extra.graph;
    if a.rows().is_empty() {
        label(
            dc,
            if a.status.is_empty() {
                "Reading system counters…"
            } else {
                &a.status
            },
            rect(8, HEADER, w - 8, b),
            accent,
            false,
            true,
        );
        return;
    }
    if style >= 5 {
        let fg = if style == 8 && !s.p.extra.clear_body {
            0xeef5fa
        } else {
            fg
        };
        for (i, r, x, y, radius) in rings(s) {
            let accent = if style >= 6 {
                tile_color(i, fg)
            } else {
                accent
            };
            if y - radius >= b {
                break;
            }
            let value = r["value"]
                .as_f64()
                .map_or("N/A".into(), |v| format!("{:.0}%", v.clamp(0., 100.)));
            let speed = text(&r["speed"]);
            let model = text(&r["model"]);
            if !speed.is_empty() && radius >= 34 {
                let span = radius - 9;
                let line = |s: &str, dy, width, size, color, bold| {
                    loot_widget::text_px(dc, s, rect(x-width, y+dy-9, x+width, y+dy+9),
                        color, size, bold, true, false);
                };
                if radius >= 60 {
                    line(text(&r["key"]), -32, span-12, 15, accent, true);
                    line(&value, -15, span, 17, fg, true);
                    line(speed, 2, span, 14, accent, false);
                    line(text(&r["name"]), 19, span-2, 12, fg, false);
                    if !model.is_empty(){line(model, 35, span-12, 12, fg, false);}
                } else {
                    line(text(&r["key"]), -14, span-4, 12, accent, true);
                    line(&value, 0, span, 14, fg, true);
                    line(speed, 14, span-3, if radius<40 {9} else {11}, accent, false);
                }
                continue;
            }
            if style >= 7 || radius < 53 {
                let span = (radius - 8).max(14);
                let big = radius >= 39;
                label(
                    dc,
                    text(&r["key"]),
                    rect(x - span, y - 19, x + span, y),
                    accent,
                    false,
                    true,
                );
                label(
                    dc,
                    &value,
                    rect(x - span, y - 1, x + span, y + 20),
                    fg,
                    big,
                    true,
                );
                continue;
            }
            let span = radius - 14;
            label(
                dc,
                text(&r["key"]),
                rect(x - span + 9, y - 39, x + span - 9, y - 17),
                accent,
                true,
                true,
            );
            label(
                dc,
                &value,
                rect(x - span, y - 18, x + span, y + 4),
                fg,
                true,
                true,
            );
            label(
                dc,
                text(&r["name"]),
                rect(x - span, y + 4, x + span, y + 23),
                fg,
                false,
                true,
            );
            if radius >= 64 {
                label(
                    dc,
                    text(&r["detail"]),
                    rect(x - span + 9, y + 23, x + span - 9, y + 42),
                    accent,
                    false,
                    true,
                )
            }
        }
        return;
    }
    let cols = if style == 3 && w >= 370 { 2 } else { 1 };
    let step = [97, 64, 92, 123, 97][style.min(4) as usize] + (dashboard::size(&s.p) - 100) / 2;
    for (i, r) in a.rows().iter().enumerate().skip(a.offset) {
        let j = (i - a.offset) as i32;
        let x = j % cols * w / cols + 14;
        let u = (j % cols + 1) * w / cols - 14;
        let y = HEADER + 6 + j / cols * step;
        if y >= b {
            break;
        }
        let key = text(&r["key"]);
        let value = r["value"].as_f64().map(|v| v.clamp(0., 100.));
        let color = if style == 4 {
            accent
        } else {
            tile_color(i, fg)
        };
        let muted = ((s.p.colors(sync::current()).bg & 0xfefefe) >> 1) + ((color & 0xfcfcfc) >> 2);
        label(dc, key, rect(x, y, x + 56, y + 24), color, true, false);
        label(
            dc,
            &value.map_or("N/A".into(), |v| format!("{v:.0}%")),
            rect(u - 55, y, u + 4, y + 24),
            color,
            true,
            true,
        );
        let detail = text(&r["detail"]);
        let name = text(&r["name"]);
        if style == 3 {
            label(dc, detail, rect(x, y + 43, u, y + 64), fg, false, false)
        } else {
            label(
                dc,
                detail,
                rect(x + 57, y, u - 55, y + 24),
                fg,
                false,
                false,
            )
        }
        let model = text(&r["model"]);
        if model.is_empty() {
            label(dc, name, rect(x, y + 22, u, y + 43), fg, false, false);
        } else {
            let caption = format!("{name}  ·  {model}");
            loot_widget::text_px(dc, &caption, rect(x, y+22, u, y+43), fg, 13, false, false, false);
        }
        let base = y + step - 10;
        if style == 1 {
            fill(
                dc,
                rect(x, base - (step - 50).clamp(4, 32) / 2, u, base),
                muted,
            );
            if let Some(v) = value {
                fill(
                    dc,
                    rect(
                        x,
                        base - (step - 50).clamp(4, 32) / 2,
                        x + ((u - x) as f64 * v / 100.) as i32,
                        base,
                    ),
                    color,
                )
            }
            continue;
        }
        let ht = if style == 3 { step - 79 } else { step - 57 };
        for t in [0, ht / 2, ht] {
            for px in (x..u).step_by(8) {
                fill(dc, rect(px, base - t, px + 2, base - t + 1), muted)
            }
        }
        if let Some(samples) = a.graphs.get(key) {
            let pen = CreatePen(PS_SOLID, 2, rgb(color));
            let prev = SelectObject(dc, pen);
            for (k, v) in samples.iter().enumerate() {
                let px = u - ((samples.len() - 1 - k) as i32 * (u - x) / 59);
                let py = base - (*v * ht as f64 / 100.).round() as i32;
                if style == 2 {
                    fill(
                        dc,
                        rect(px - ((u - x) / 60 - 2).max(1), py.min(base - 1), px, base),
                        color,
                    )
                } else {
                    if k == 0 {
                        MoveToEx(dc, px, py, nil());
                    } else {
                        LineTo(dc, px, py);
                    }
                    if k + 1 == samples.len() {
                        fill(dc, rect(px - 2, py - 2, px + 3, py + 3), color)
                    }
                }
            }
            SelectObject(dc, prev);
            DeleteObject(pen);
        }
    }
}

fn indices(s: &State) -> Vec<usize> {
    let keys: Vec<_> = s
        .widget
        .rows()
        .iter()
        .map(|r| text(&r["key"]).to_owned())
        .collect();
    dashboard::order(&keys, &s.p.extra.graph_order)
}
fn slots(s: &State) -> Vec<(i32, i32, i32)> {
    dashboard::slots(&s.p, s.widget.rows().len())
}
pub fn hit(s: &State, x: i32, y: i32) -> Option<usize> {
    if s.p.extra.kind != 1 || s.p.extra.graph < 5 || s.p.extra.locked {
        return None;
    }
    slots(s)
        .iter()
        .take(s.widget.rows().len().saturating_sub(s.widget.offset))
        .position(|&(cx, cy, r)| (cx - x).pow(2) + (cy - y).pow(2) <= (r + 3).pow(2))
}
pub fn rings(s: &State) -> Vec<(usize, &Value, i32, i32, i32)> {
    let mut order = indices(s);
    let off = s.widget.offset;
    let mut held = None;
    if let Some((from, x, y)) = s.widget.drag {
        if from + off < order.len() {
            let to = hit(s, x, y).unwrap_or(from);
            order.swap(from + off, to + off);
            held = Some((to, x, y));
        }
    }
    let mut out = Vec::new();
    let mut last = None;
    for (j, ((x, y, r), i)) in slots(s)
        .into_iter()
        .zip(order.into_iter().skip(off))
        .enumerate()
    {
        if let Some((k, u, v)) = held {
            if k == j {
                last = Some((i, &s.widget.rows()[i], u, v.max(HEADER + r), r));
                continue;
            }
        }
        if y - r < s.p.h {
            out.push((i, &s.widget.rows()[i], x, y, r));
        }
    }
    out.extend(last);
    out
}
pub fn finish(s: &mut State, point: Option<(i32, i32)>) -> bool {
    let Some((from, _, _)) = s.widget.drag.take() else {
        return false;
    };
    s.busy = false;
    let Some(to) = point.and_then(|(x, y)| hit(s, x, y)) else {
        return false;
    };
    let mut order = indices(s);
    let off = s.widget.offset;
    if from == to || from + off >= order.len() {
        return false;
    }
    order.swap(from + off, to + off);
    let mut keys: Vec<_> = order
        .into_iter()
        .map(|i| text(&s.widget.rows()[i]["key"]).to_owned())
        .collect();
    for k in &s.p.extra.graph_order {
        if !keys.contains(k) {
            keys.push(k.clone())
        }
    }
    s.p.extra.graph_order = keys;
    true
}
pub fn tile_color(i: usize, fg: u32) -> u32 {
    if fg < 0x808080 {
        [0x005da5, 0x6131ab, 0x016355, 0x974900, 0x932451][i % 5]
    } else {
        [0x6bd3ff, 0xb9a2ff, 0x5de0b8, 0xffb863, 0xfe8ba5][i % 5]
    }
}


#[test]
fn monitor_reads_configured_memory_speed_and_deduplicates_modules() {
    let fixture = include_str!("../../tests/metrics.ps1");
    let script = format!("{}\n{}", fixture.split(". \"$PSScriptRoot").next().unwrap(), include_str!("monitor.ps1"));
    let mut sample = powershell(&script)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    sample.stdin.take().unwrap().write_all(b"sample\n").unwrap();
    let output = sample.wait_with_output().unwrap();
    let data: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rows = &data["rows"];
    assert!(text(&rows[0]["speed"]).ends_with(" GHz"));
    assert_eq!(rows[2]["speed"], "3200 MT/s");
    assert_eq!(rows[2]["model"], "Example DIMM-16");
    assert_eq!(rows[2]["value"].as_f64(), Some(75.0));
}
