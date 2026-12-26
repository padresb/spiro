use crate::curve::Curve;
use std::collections::VecDeque;
use std::fmt::Write;

pub const MAX_LAYERS: usize = 8;
pub const MAX_SAVED: usize = 6;
pub const INKS: [(&str, u32); 6] = [
    ("Ink", 0xFF161619), ("Violet", 0xFF6640DD), ("Coral", 0xFFD53F52),
    ("Teal", 0xFF00837A), ("Ochre", 0xFFC16F05), ("Blue", 0xFF186ADD),
];
pub const WEIGHTS: [(&str, f32); 3] = [("Fine", 1.6), ("Medium", 3.0), ("Bold", 5.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub curve: Curve,
    pub ink: usize,
    pub weight: usize,
}

impl Default for Layer {
    fn default() -> Self {
        Self { curve: Curve { ring: 72, wheel: 33, pen: 83, outside: false }, ink: 1, weight: 0 }
    }
}

impl Layer {
    pub fn dial(self, index: usize) -> (u16, u16, u16) {
        match index {
            0 => (self.curve.ring, 12, 96),
            1 => (self.curve.wheel, 3, self.curve.ring - 1),
            _ => (self.curve.pen, 0, 100),
        }
    }

    // Always derive a drag from the touch-down values. Moving the ring back to
    // its original size also restores a wheel that had to shrink to fit.
    pub fn adjusted(mut self, index: usize, delta: i32) -> Self {
        let (value, min, max) = self.dial(index);
        let new = (i32::from(value) + delta).clamp(i32::from(min), i32::from(max)) as u16;
        match index {
            0 => self.curve.ring = new,
            1 => self.curve.wheel = new,
            _ => self.curve.pen = new,
        }
        self.curve = self.curve.clamped();
        self
    }
}

pub type Drawing = Vec<Layer>;

fn encode(drawing: &[Layer]) -> String {
    let mut line = String::new();
    for layer in drawing {
        let c = layer.curve;
        write!(line, "{} {} {} {} {} {} ", c.ring, c.wheel, c.pen,
               u8::from(c.outside), layer.ink, layer.weight).unwrap();
    }
    line.pop();
    line
}

fn decode(line: &str) -> Option<Drawing> {
    let mut words = line.split_whitespace();
    let mut drawing = Vec::new();
    while let Some(first) = words.next() {
        let curve = Curve {
            ring: first.parse().ok()?,
            wheel: words.next()?.parse().ok()?,
            pen: words.next()?.parse().ok()?,
            outside: match words.next()? { "0" => false, "1" => true, _ => return None },
        };
        let ink = words.next()?.parse().ok()?;
        let weight = words.next()?.parse().ok()?;
        if drawing.len() == MAX_LAYERS || curve != curve.clamped()
            || ink >= INKS.len() || weight >= WEIGHTS.len() {
            return None;
        }
        drawing.push(Layer { curve, ink, weight });
    }
    (!drawing.is_empty()).then_some(drawing)
}

pub struct Book {
    pub drawing: Drawing,
    pub saved: Vec<Drawing>,
    undo: VecDeque<Drawing>,
}

impl Book {
    pub fn load(text: &str) -> Self {
        let mut lines = text.lines();
        Self {
            drawing: lines.next().and_then(decode).unwrap_or_else(|| vec![Layer::default()]),
            saved: lines.filter_map(decode).take(MAX_SAVED).collect(),
            undo: VecDeque::new(),
        }
    }

    pub fn serialize(&self) -> String {
        let mut text = encode(&self.drawing);
        for drawing in &self.saved {
            text.push('\n');
            text.push_str(&encode(drawing));
        }
        text
    }

    pub fn active(&self) -> Layer { *self.drawing.last().unwrap() }
    pub fn replace(&mut self, layer: Layer) { *self.drawing.last_mut().unwrap() = layer; }

    pub fn remember(&mut self, before: Drawing) {
        if before == self.drawing { return; }
        if self.undo.len() == 24 { self.undo.pop_front(); }
        self.undo.push_back(before);
    }

    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }

    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop_back() { self.drawing = previous; }
    }

    pub fn add_layer(&mut self) -> bool {
        if self.drawing.len() >= MAX_LAYERS { return false; }
        let before = self.drawing.clone();
        let mut next = self.active();
        next.ink = (next.ink + 1) % INKS.len();
        // Keep the tooth ratio so the new line echoes the old one.
        next.curve.pen = if next.curve.pen >= 38 { next.curve.pen - 26 } else { next.curve.pen + 38 };
        self.drawing.push(next);
        self.remember(before);
        true
    }

    pub fn save_favorite(&mut self) -> &'static str {
        if self.saved.contains(&self.drawing) { return "Already in your library"; }
        if self.saved.len() == MAX_SAVED { return "Remove a design in Library to make room"; }
        self.saved.insert(0, self.drawing.clone());
        "Saved to Library"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_and_editing_preserve_earlier_layers() {
        let mut b = Book::load("");
        let initial = b.active();
        assert!(b.add_layer());
        b.replace(b.active().adjusted(1, 10));
        assert_eq!(b.drawing[0], initial);
        assert_ne!(b.active(), initial);
        b.undo();
        assert_eq!(b.drawing, [initial]);
    }

    #[test]
    fn drag_keeps_gears_in_range() {
        let l = Layer::default();
        assert_eq!(l.adjusted(0, -200).curve.wheel, 11);
        assert_eq!(l.adjusted(1, 200).curve.wheel, 71);
        assert_eq!(l.adjusted(2, -200).curve.pen, 0);
        assert_eq!(l.adjusted(2, 200).curve.pen, 100);
        assert_eq!(l.adjusted(0, 0), l);
    }

    #[test]
    fn full_preset_library_round_trips_without_overwriting() {
        let mut b = Book::load("");
        for _ in 1..MAX_LAYERS { assert!(b.add_layer()); }
        assert!(!b.add_layer());
        for i in 0..MAX_SAVED {
            b.replace(b.active().adjusted(0, 1));
            b.save_favorite();
            b.save_favorite();
            assert_eq!(b.saved.len(), i + 1);
        }
        let favorites = b.saved.clone();
        b.replace(Layer::default());
        b.save_favorite();
        assert_eq!(b.saved, favorites);
        let copy = Book::load(&b.serialize());
        assert_eq!(copy.drawing, b.drawing);
        assert_eq!(copy.saved, b.saved);
        assert!(b.serialize().len() < 4096);
    }

    #[test]
    fn ignore_bad_records_but_keep_valid_presets() {
        let b = Book::load("bad\n72 33 90 0 9 1\n60 24 83 1 0 2\n10 100");
        assert_eq!(b.active(), Layer::default());
        assert_eq!(b.saved.len(), 1);
        assert!(b.saved[0][0].curve.outside);
    }
}
