use super::*;

#[test]
fn bitmap_colors_order_padding_and_size() {
    let mut out = vec![];
    bitmap::write_bmp(&mut out, 1, 2, &[0xff112233, 0xffabcdef]).unwrap();
    assert_eq!(&out[..2], b"BM");
    assert_eq!(&out[2..6], &62u32.to_le_bytes());
    assert_eq!(&out[54..], &[0xef, 0xcd, 0xab, 0, 0x33, 0x22, 0x11, 0]);
    assert!(bitmap::write_bmp(&mut out, 0, 1, &[]).is_err());
    assert!(bitmap::write_bmp(&mut out, 2, 2, &[0]).is_err());
}

#[test]
fn dial_detents_layer_undo_and_recall() {
    let mut s = Studio::new(Book::load(""));
    let first = s.book.active();
    s.down(360, 950);
    for y in [945, 920, 910] { s.drag(360, y); }
    s.up(360, 910);
    assert_eq!(s.book.active().curve.wheel, first.curve.wheel + 5);
    s.activate(Action::Undo);
    assert_eq!(s.book.active(), first);
    s.down(360, 1300);
    s.up(360, 1300);
    s.down(146, 942);
    s.up(146, 942);
    assert_eq!(s.book.drawing[0], first);
    assert_eq!(s.book.active().curve.ring, first.curve.ring + 1);
    s.activate(Action::Save);
    let saved = s.book.drawing.clone();
    s.activate(Action::Library);
    s.activate(Action::New);
    assert_eq!(s.book.drawing, [first]);
    s.activate(Action::Library);
    s.down(154, 300);
    s.up(154, 300);
    assert_eq!(s.book.drawing, saved);
    s.activate(Action::Library);
    s.activate(Action::Remove);
    s.activate(Action::Select(0));
    assert_eq!(s.book.saved.len(), 1);
    s.activate(Action::Select(0));
    assert!(s.book.saved.is_empty());
    assert_eq!(s.book.drawing, saved);
}

#[test]
fn autosave_and_export_do_not_replace_earlier_files() {
    let dir = std::env::temp_dir().join(format!("spiro-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut b = Book::load("");
    persist(&dir, &b).unwrap();
    let one = export(&dir, &b).unwrap();
    let bytes = fs::read(&one).unwrap();
    assert_eq!(bytes.len(), 54 + 640 * 640 * 3);
    b.add_layer();
    b.save_favorite();
    persist(&dir, &b).unwrap();
    let two = export(&dir, &b).unwrap();
    assert_ne!(one, two);
    assert_eq!(fs::read(&one).unwrap(), bytes);
    assert_ne!(fs::read(&two).unwrap(), bytes);
    let restored = Book::load(&fs::read_to_string(dir.join("book")).unwrap());
    assert_eq!(restored.serialize(), b.serialize());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rendered_layers_match_the_bitmap_canvas() {
    let mut b = Book::load("");
    let fonts = Typography::load();
    let mut bg = Backing::default();
    let mut frame = violet::Canvas::new(720, 1600);
    for (tag, page) in [("single", Page::Editor), ("layered", Page::Editor), ("shelf", Page::Library)] {
        if tag == "layered" {
            b.add_layer();
            b.replace(b.active().adjusted(1, -3));
        }
        b.save_favorite();
        view::draw(&mut frame, &fonts, &b, page, None, &mut bg, "");
        if page == Page::Editor {
            let export = view::artwork(&b.drawing);
            for y in 0..640 {
                let i = (154 + y) * 720 + 40;
                assert_eq!(&frame.px[i..i + 640], &export.px[y * 640..(y + 1) * 640]);
            }
        }
        if let Some(dir) = std::env::var_os("SPIRO_PREVIEWS") {
            let path = Path::new(&dir).join(format!("{tag}.bmp"));
            bitmap::write_bmp(fs::File::create(path).unwrap(), 720, 1600, &frame.px).unwrap();
        }
    }
}

#[test]
fn drag_keeps_its_direction_and_includes_the_release_point() {
    let mut s = Studio::new(Book::load(""));
    s.down(360, 950);
    s.drag(360, 934);
    s.drag(311, 926);
    assert_eq!(s.book.active().curve.wheel, 36);
    s.up(313, 918);
    assert_eq!(s.book.active().curve.wheel, 37);
    s.activate(Action::Undo);
    s.down(360, 950);
    s.up(400, 950);
    assert_eq!(s.book.active().curve.wheel, 38);
}

#[test]
fn info_target_and_first_dial_tip_stay_clear_of_artwork() {
    let mut b = Book::load("");
    assert_eq!(view::hit(Page::Editor, 668, 100, &b), None);
    assert_eq!(view::hit(Page::Editor, 558, 100, &b), Some(Action::Library));
    let mut c = violet::Canvas::new(720, 1600);
    let mut bg = Backing::default();
    let fonts = Typography::load();
    view::draw(&mut c, &fonts, &b, Page::Editor, None, &mut bg, "");
    let hint = c.px[1420*720..1490*720].to_vec();
    b.replace(b.active().adjusted(1, 1));
    view::draw(&mut c, &fonts, &b, Page::Editor, None, &mut bg, "");
    assert!(hint != c.px[1420*720..1490*720]);
}
