use crate::model::{Book, Drawing, Layer, INKS, MAX_LAYERS, WEIGHTS};
use violet::faceplate::{self as fp, studio as st, Typography};
use violet::{Canvas, Color, Rect};
use std::f32::consts::PI;

pub const SIDE: usize = 640;
const GREY: Color = 0xFF646468;
const SOFT: Color = 0xFFDDDDDF;
pub const DIALS: [i32; 3] = [128, 360, 592];
const KEY_X: [i32; 3] = [16, 248, 480];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Dial(usize), Shape, Ink, Weight, Undo, Library, Save, Add, Export,
    Back, New, Select(usize), Remove,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page {
    #[default]
    Editor,
    Library,
    Remove,
}

fn slot(i: usize) -> Rect {
    let x = 16 + (i as i32 % 2) * 348;
    let y = 212 + (i as i32 / 2) * 352;
    Rect::new(x, y, x + 340, y + 340)
}

pub fn hit(page: Page, x: i32, y: i32, b: &Book) -> Option<Action> {
    use Action::*;
    if (44..164).contains(&y) {
        if x < 164 {
            if page != Page::Editor { return Some(Back); }
            return b.can_undo().then_some(Undo);
        }
        if page == Page::Editor && (498..620).contains(&x) { return Some(Library); }
        if page != Page::Editor && x >= 548 && !b.saved.is_empty() { return Some(Remove); }
    }
    if page != Page::Editor {
        if (1300..1426).contains(&y) && page == Page::Library { return Some(New); }
        return (0..b.saved.len()).find(|&i| slot(i).contains(x, y)).map(Select);
    }
    for (i, left) in KEY_X.iter().copied().enumerate() {
        if !(left..left + 224).contains(&x) { continue; }
        return match y {
            858..=1113 => Some(Dial(i)),
            1116..=1235 => Some([Shape, Weight, Ink][i]),
            1252..=1377 => Some([Save, Add, Export][i]),
            _ => None,
        };
    }
    None
}

fn stroke(c: &mut Canvas, layer: Layer, cx: f32, cy: f32, side: f32) {
    let width = (WEIGHTS[layer.weight].1 * side / SIDE as f32).max(1.0);
    let color = INKS[layer.ink].1;
    let points = layer.curve.points(cx, cy, side * 0.478);
    for segment in points.windows(2) {
        let [(x0, y0), (x1, y1)] = [segment[0], segment[1]];
        c.line(x0, y0, x1, y1, width, color);
    }
}

pub fn artwork(layers: &[Layer]) -> Canvas {
    let mut art = Canvas::new(SIDE, SIDE);
    art.fill(Rect::new(0, 0, SIDE as i32, SIDE as i32), st::GROUND);
    for &layer in layers { stroke(&mut art, layer, 320., 320., SIDE as f32); }
    art
}

/// Older layers stay fixed while the active gear moves.
#[derive(Default)]
pub struct Backing {
    layers: Drawing,
    image: Option<Canvas>,
    current: Option<Canvas>,
}

impl Backing {
    fn paint(&mut self, cv: &mut Canvas, book: &Book) {
        let fixed = &book.drawing[..book.drawing.len() - 1];
        if fixed != self.layers {
            self.image = (!fixed.is_empty()).then(|| artwork(fixed));
            self.layers = fixed.to_vec();
        }
        let current = self.current.get_or_insert_with(|| Canvas::new(SIDE, SIDE));
        if let Some(bg) = &self.image {
            current.px.copy_from_slice(&bg.px);
        } else {
            current.px.fill(st::GROUND);
        }
        stroke(current, book.active(), 320., 320., SIDE as f32);
        let width = cv.w.min(SIDE);
        let start = (SIDE - width) / 2;
        let rows = current.px.chunks_exact(SIDE).take(cv.h.saturating_sub(154));
        for (row, pixels) in rows.enumerate() {
            let at = (154 + row) * cv.w + (cv.w - width) / 2;
            cv.px[at..at + width].copy_from_slice(&pixels[start..start + width]);
        }
    }
}

fn label(cv: &mut Canvas, f: &Typography, s: &str, x: f32, y: f32, color: Color) {
    f.label_mid(cv, fp::t().caption, s, x - 80., x + 80., y, color);
}

fn dial(cv: &mut Canvas, f: &Typography, layer: Layer, i: usize, held: bool) {
    let (value, lo, hi) = layer.dial(i);
    let share = (value - lo) as f32 / (hi - lo) as f32;
    let x = DIALS[i] as f32;
    let y = 956.;
    let angle = |t: f32| PI * (0.75 + 1.5 * t);
    let ink = INKS[layer.ink].1;
    cv.circle(x, y, 69., if held { st::CHOSEN } else { st::TILE });
    for n in 0..=30 {
        let t = n as f32 / 30.;
        let (s, c) = angle(t).sin_cos();
        let l = if n % 5 == 0 { 13. } else { 7. };
        cv.line(x + 76. * c, y + 76. * s, x + (76. + l) * c, y + (76. + l) * s,
                2.6, if t <= share { ink } else { SOFT });
    }
    let (s, c) = angle(share).sin_cos();
    cv.circle(x + 76. * c, y + 76. * s, 6., ink);
    let text = if i == 2 { format!("{value}%") } else { value.to_string() };
    let style = fp::Style { size: 20., line: 24., weight: 500, ..fp::t().heading };
    f.label_mid(cv, style, &text, x / 2. - 48., x / 2. + 48., y / 2. - 12., st::INK);
    label(cv, f, ["Ring", "Wheel", "Pen"][i], x / 2., 526., GREY);
}

fn editor(c: &mut Canvas, f: &Typography, book: &Book, held: Option<Action>, bg: &mut Backing) {
    use Action::*;
    crate::help::header_ink(c, f, "Spirograph", crate::SUBTITLE, st::INK, GREY);
    let tone = |act| if held == Some(act) { 1.0_f32 } else { 0.0 };
    st::words_centred(c, f, "Undo", 36., 35., if !book.can_undo() { 0xFFBDBDC1 } else if held == Some(Undo) { GREY } else { st::INK });
    st::words_centred(c, f, "Library", 279., 35., if held == Some(Library) { GREY } else { st::INK });

    bg.paint(c, book);
    let layer = book.active();
    let n = layer.curve.turns();
    f.label(c, fp::t().caption, &format!("Layer {} / {MAX_LAYERS}", book.drawing.len()), 18., 399., GREY);
    f.label_end(c, fp::t().caption, &format!("{n} turn{}", if n == 1 { "" } else { "s" }), 342., 399., GREY);
    for i in 0..3 { dial(c, f, layer, i, held == Some(Dial(i))); }
    let kind = if layer.curve.outside { "Outside" } else { "Inside" };
    let (ink, color) = INKS[layer.ink];
    for (i, (action, text)) in [(Shape, kind), (Weight, WEIGHTS[layer.weight].0), (Ink, ink)].into_iter().enumerate() {
        st::key(c, f, KEY_X[i] as f32 / 2., 558., 112., 60., text, false, tone(action),
                if i == 2 { 12. } else { 0. }, |cv, x, y, d, _| {
                    cv.circle(2. * x + d, 2. * y + d, d, color);
                });
    }
    for (i, (action, text)) in [(Save, "Save"), (Add, "Add layer"), (Export, "Export")].into_iter().enumerate() {
        st::key(c, f, KEY_X[i] as f32 / 2., 626., 112., 63., text, i == 1, tone(action), 0., |_,_,_,_,_| {});
    }
}

fn library(c: &mut Canvas, f: &Typography, book: &Book, held: Option<Action>, remove: bool) {
    use Action::*;
    st::name(c, f, "Library", st::NAME_TOP);
    c.round_rect(st::rect(12., 38., 44., 44.), 38., if held == Some(Back) { st::PRESSED } else { st::TILE });
    c.line(74., 104., 58., 120., 4., st::INK);
    c.line(58., 120., 74., 136., 4., st::INK);
    if !book.saved.is_empty() {
        st::words_centred(c, f, if remove { "Done" } else { "Remove" }, 316., 49., st::INK);
    } else {
        st::words_centred(c, f, "No saved patterns yet", 180., 339., st::INK);
        label(c, f, "Use Save to keep all your layers.", 180., 369., GREY);
    }
    for (i, layers) in book.saved.iter().enumerate() {
        let rect = slot(i);
        let bg = if held == Some(Select(i)) { st::PRESSED } else { 0xFFF6F6F7 };
        c.round_rect(rect, 44., bg);
        for &layer in layers {
            stroke(c, layer, rect.x0 as f32 + 170., rect.y0 as f32 + 170., 290.);
        }
        if remove {
            c.circle(rect.x1 as f32 - 36., rect.y0 as f32 + 36., 24., st::PROBLEM);
            c.line(rect.x1 as f32 - 46., rect.y0 as f32 + 36., rect.x1 as f32 - 26., rect.y0 as f32 + 36., 4., st::GROUND);
        }
    }
    if !remove {
        st::key(c, f, 8., 650., 344., 63., "New pattern", true, if held == Some(New) { 1.0_f32 } else { 0.0 }, 0., |_,_,_,_,_| {});
    }
}

pub fn draw(c: &mut Canvas, f: &Typography, b: &Book, page: Page, held: Option<Action>, bg: &mut Backing, notice: &str) {
    st::page(c);
    match page {
        Page::Editor => editor(c, f, b, held, bg),
        Page::Library | Page::Remove => library(c, f, b, held, page == Page::Remove),
    }
    let hint = match page {
        Page::Editor if b.drawing == [Layer::default()] && b.saved.is_empty() =>
            "Drag Wheel up to change the pattern.",
        Page::Editor if b.drawing.len() == 1 => "Tap Add layer to draw over this curve.",
        Page::Editor => "Drag a dial to change only the top layer.",
        Page::Library => "Open a saved pattern or start fresh",
        Page::Remove => "Tap a design twice to remove it",
    };
    let text = f.fit(fp::t().caption, if notice.is_empty() { hint } else { notice }, 334.);
    label(c, f, &text, 180., 720., GREY);
    fp::home_indicator(c);
}
