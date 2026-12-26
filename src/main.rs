//! Spirograph for VioletOS. A drawing is a stack of completed curves and one live layer.
mod bitmap;
mod curve;
mod model;
mod view;
mod help;

pub const SUBTITLE: &str = "Draw patterns with gears";
pub const GUIDE: &[(&str, &str)] = &[
    ("Turn a wheel",
     "A pen on a rolling wheel draws the pattern. Drag Wheel up or down to see how the loops change. Tap either side of a dial for a single step."),
    ("Try a flower",
     "Set Ring to 72 and Wheel to 24. Raise Pen toward 100% to sharpen the three tips. Turn Wheel one step and watch new loops appear."),
    ("Move the pen",
     "Pen sets the distance from the wheel center. At zero the pen draws a circle. Tap Inside to roll outside the ring."),
    ("Layer colors",
     "Tap Add layer to keep the first curve underneath. Tap the color or line weight to change the top curve. Undo reverses one edit."),
    ("Keep a pattern",
     "Save stores all layers in Library for editing. Export writes a bitmap image of the whole drawing."),
];

use std::{fs, io, path::Path, time::{Duration, Instant}};
use std::sync::mpsc::RecvTimeoutError;
use violet::device::{TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};
use violet::faceplate::Typography;
use violet::Screen;
use model::{Book, Layer, INKS, WEIGHTS};
use view::{Action, Backing, Page};

const FOLDER: &str = "/data/spiro";

fn persist(folder: &Path, book: &Book) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let staging = folder.join("book.tmp");
    fs::write(&staging, book.serialize())?;
    fs::rename(staging, folder.join("book"))
}

fn export(folder: &Path, book: &Book) -> io::Result<String> {
    fs::create_dir_all(folder)?;
    let art = view::artwork(&book.drawing);
    for n in 1..=9999 {
        let path = folder.join(format!("art{n:04}.bmp"));
        let file = match fs::File::create_new(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let mut out = io::BufWriter::new(file);
        use io::Write;
        let result = bitmap::write_bmp(&mut out, art.w, art.h, &art.px).and_then(|_| out.flush());
        drop(out);
        if let Err(e) = result {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path.display().to_string());
    }
    Err(io::Error::other("no free export name"))
}

struct Touch {
    key: Action,
    x: i32,
    y: i32,
    original: Layer,
    vertical: Option<bool>,
}

struct Studio {
    book: Book,
    page: Page,
    touch: Option<Touch>,
    confirm: Option<usize>,
    notice: String,
}

impl Studio {
    fn new(book: Book) -> Self {
        Self { book, page: Page::Editor, touch: None, confirm: None, notice: String::new() }
    }

    fn down(&mut self, x: i32, y: i32) {
        self.touch = view::hit(self.page, x, y, &self.book).map(|key| Touch {
            key, x, y, original: self.book.active(), vertical: None,
        });
    }

    fn drag(&mut self, x: i32, y: i32) -> bool {
        let Some(t) = &mut self.touch else { return false };
        let Action::Dial(i) = t.key else { return false };
        let (dx, dy) = (x - t.x, t.y - y);
        if t.vertical.is_none() && dx.abs().max(dy.abs()) < 8 { return false; }
        let vertical = *t.vertical.get_or_insert(dy.abs() >= dx.abs());
        let travel = if vertical { dy } else { dx };
        let layer = t.original.adjusted(i, travel / 8);
        if layer == self.book.active() { return false; }
        self.book.replace(layer);
        true
    }

    // One gesture creates one undo entry, even if it changes many teeth.
    fn up(&mut self, x: i32, y: i32) -> bool {
        self.drag(x, y);
        let Some(t) = self.touch.take() else { return false };
        if let Action::Dial(i) = t.key {
            if t.vertical.is_none() && view::hit(self.page, x, y, &self.book) == Some(t.key) {
                let step = if x < view::DIALS[i] { -1 } else { 1 };
                self.book.replace(t.original.adjusted(i, step));
            }
            let mut before = self.book.drawing.clone();
            *before.last_mut().unwrap() = t.original;
            self.book.remember(before);
            return t.original != self.book.active();
        }
        if view::hit(self.page, x, y, &self.book) != Some(t.key) { return false; }
        self.activate(t.key)
    }

    fn activate(&mut self, key: Action) -> bool {
        use Action::*;
        self.notice.clear();
        let previous = self.confirm.take();
        match key {
            Shape | Weight | Ink => {
                let before = self.book.drawing.clone();
                let mut layer = self.book.active();
                match key {
                    Shape => layer.curve.outside = !layer.curve.outside,
                    Weight => layer.weight = (layer.weight + 1) % WEIGHTS.len(),
                    _ => layer.ink = (layer.ink + 1) % INKS.len(),
                }
                self.book.replace(layer);
                self.book.remember(before);
            }
            Add => {
                if !self.book.add_layer() {
                    self.notice = "Eight layers full. Undo to go back.".into();
                    return false;
                }
            }
            Undo => self.book.undo(),
            Save => self.notice = self.book.save_favorite().into(),
            Library => { self.page = Page::Library; return false; }
            Back => { self.page = Page::Editor; return false; }
            New => {
                let before = std::mem::replace(&mut self.book.drawing, vec![Layer::default()]);
                self.book.remember(before);
                self.page = Page::Editor;
            }
            Remove => {
                self.page = if self.page == Page::Remove { Page::Library } else { Page::Remove };
                return false;
            }
            Select(i) if self.page == Page::Remove => {
                if previous != Some(i) {
                    self.confirm = Some(i);
                    self.notice = format!("Tap pattern {} again to remove it", i + 1);
                    return false;
                }
                self.book.saved.remove(i);
                self.page = Page::Library;
                self.notice = "Pattern removed".into();
            }
            Select(i) => {
                let before = std::mem::replace(&mut self.book.drawing, self.book.saved[i].clone());
                self.book.remember(before);
                self.page = Page::Editor;
            }
            Export => {
                self.notice = export(Path::new(FOLDER), &self.book)
                    .unwrap_or_else(|_| "Export failed. Check free space.".to_string());
                return false;
            }
            Dial(_) => return false,
        }
        true
    }
}

fn main() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let events = violet::events()?;
    let fonts = Typography::load();
    let mut c = screen.canvas();
    let mut bg = Backing::default();
    let dir = Path::new(FOLDER);
    let mut ui = Studio::new(Book::load(&fs::read_to_string(dir.join("book")).unwrap_or_default()));
    let mut deadline = None;
    let mut guide = help::Guide::default();
    let mut dirty = true;
    loop {
        dirty |= guide.tick();
        if dirty {
            if !guide.open() {
                view::draw(&mut c, &fonts, &ui.book, ui.page, ui.touch.as_ref().map(|t| t.key), &mut bg, &ui.notice);
            }
            guide.draw(&mut c, &fonts);
            screen.show_all(&c);
            dirty = false;
        }
        let wait = deadline.map_or(Duration::from_secs(3600), |t: Instant| t.saturating_duration_since(Instant::now()));
        match events.recv_timeout(guide.wait(wait)) {
            Ok(e) if e.kind == violet::device::LIFECYCLE && e.value == violet::device::QUIT => return Ok(()),
            Ok(e) if e.kind == violet::device::LIFECYCLE && e.value == violet::device::FOCUS_LOST => {
                guide.cancel_touch();
                if let Some(t) = ui.touch.take() { ui.book.replace(t.original); }
            }
            Ok(e) if e.focus_gained() => {
                if let Some(t) = ui.touch.take() { ui.book.replace(t.original); }
                ui.confirm = None;
                ui.notice.clear();
                dirty = true;
            }
            Ok(e) if e.low_memory() => bg = Backing::default(),
            Ok(e) if guide.handle(&e, ui.page == Page::Editor && ui.touch.is_none()) => dirty = true,
            Ok(e) if e.kind == TOUCH_DOWN => {
                ui.down(e.x, e.y);
                dirty = true;
            }
            Ok(e) if e.kind == TOUCH_MOVE => {
                if ui.drag(e.x, e.y) {
                    violet::haptic("tick");
                    dirty = true;
                }
            }
            Ok(e) if e.kind == TOUCH_UP => {
                let key = ui.touch.as_ref().map(|t| t.key);
                let changed = ui.up(e.x, e.y);
                if changed && persist(dir, &ui.book).is_err() {
                    ui.notice = "Couldn’t save. Check free space.".into();
                }
                if changed || key == Some(Action::Export) {
                    violet::haptic(if matches!(key, Some(Action::Dial(_))) { "tick" } else { "press" });
                }
                deadline = (!ui.notice.is_empty()).then(|| Instant::now() + Duration::from_secs(3));
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) if deadline.is_some_and(|t| t <= Instant::now()) => {
                ui.notice.clear();
                ui.confirm = None;
                deadline = None;
                dirty = true;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
