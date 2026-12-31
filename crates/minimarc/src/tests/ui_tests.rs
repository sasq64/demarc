use super::*;

#[test]
fn the_heart_shows_left_of_the_info_text() {
    heart_left_of("\"A\"\nG (2025)\nC64 Demo");
}

#[test]
fn long_info_wraps_and_keeps_the_heart_on_screen() {
    heart_left_of("\"A Very Long Demo Title That Goes On And On\"\nG (2025)\nC64 Demo");
}

fn heart_left_of(info: &str) {
    let mut ui = Ui::new();
    let mut files = vec![];
    database::files::collect_db_text(
        "id:1\ttitle:A\tauthor:G\tcategory:Demo\tdownload:http://x/a.zip\n",
        &Default::default(),
        &mut files,
    );
    ui.playing = files.pop();
    ui.info(info);
    ui.keys_open = true;
    let ctx = ui.ctx.clone();
    for _ in 0..20 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(538.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        out.textures_delta.clear();
    }
    let heart = ui.key_rects.iter().find(|(b, _)| *b == Button::Favorite);
    let (_, rect) = heart.expect("no heart");
    assert!(rect.min.x >= 0.0 && rect.max.x < 538.0 && rect.min.y >= 0.0);
}

#[test]
fn the_heart_is_not_part_of_the_key_bar() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    let ctx = ui.ctx.clone();
    let draw = |ui: &mut Ui| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(538.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        out.textures_delta.clear();
    };
    for _ in 0..3 {
        draw(&mut ui);
    }
    let bar = ui.key_bar_height();
    let mut files = vec![];
    database::files::collect_db_text(
        "id:1\ttitle:A\tdownload:http://x/a.zip\n",
        &Default::default(),
        &mut files,
    );
    ui.playing = files.pop();
    ui.info("A");
    for _ in 0..20 {
        draw(&mut ui);
    }
    assert!(ui.key_rects.iter().any(|(b, _)| *b == Button::Favorite));
    assert_eq!(ui.key_bar_height(), bar);
}

#[test]
fn scrolling_moves_the_picker_and_a_pan_clicks_nothing() {
    let mut ui = Ui::new();
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    let ctx = ui.ctx.clone();
    let size = egui::vec2(538.0, 600.0);
    let draw = |ui: &mut Ui, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let mut out = ctx.run_ui(input, |egui_ui| requests.extend(ui.draw(egui_ui.ctx())));
        out.textures_delta.clear();
        requests
    };
    for _ in 0..3 {
        draw(&mut ui, vec![]);
    }
    let depth = |ui: &Ui| ui.navigator.current().unwrap().title.len();
    let before = depth(&ui);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    // A row, whichever is under the middle of the list.
    let (from, to) = (egui::pos2(400.0, 300.0), egui::pos2(300.0, 300.0));
    draw(&mut ui, vec![egui::Event::PointerMoved(from)]);
    draw(&mut ui, vec![button(from, true)]);
    assert!(ui.pan_start(-100.0, true));
    ui.pan(-100.0, size.x as f64);
    draw(&mut ui, vec![egui::Event::PointerMoved(to)]);
    let moved = ctx.layer_transform_to_global(ui.picker.layer_id());
    let x = moved.expect("the picker did not move").translation.x;
    assert!((x + 100.0).abs() < 1.0, "{x}");
    assert!(draw(&mut ui, vec![button(to, false)]).is_empty());
    assert_eq!(depth(&ui), before);
    ui.pan_end();

    ui.close();
    std::thread::sleep(Duration::from_millis(250));
    draw(&mut ui, vec![]);
    assert_eq!(ui.scroll_pos(), 1.0);
    assert!(!ui.is_open() && ui.has_list());
}

const SIZE: egui::Vec2 = egui::vec2(538.0, 600.0);

/// Draw a frame, and return its texts and where they start.
fn frame(ui: &mut Ui, events: Vec<egui::Event>) -> Vec<(String, f32)> {
    let ctx = ui.ctx.clone();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |egui_ui| {
        ui.draw(egui_ui.ctx());
    });
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos.x)),
            _ => None,
        })
        .collect()
}

fn settle(ui: &mut Ui) {
    frame(ui, vec![]);
    std::thread::sleep(Duration::from_millis(250));
    frame(ui, vec![]);
    assert!(ui.lists.resting() && !ui.scrolling());
    assert!(!ui.other.is_open());
}

fn browse() -> Ui {
    let mut ui = Ui::new();
    let mut files = vec![];
    for i in 0..60 {
        database::files::collect_db_text(
            format!("id:{i}\ttitle:Demo{i:02}\tauthor:G{i:02}\tcategory:Demo\tdownload:http://x/{i}.zip\n").leak(),
            &Default::default(),
            &mut files,
        );
    }
    ui.set_db(vec![("CSDb".into(), files.leak())]).unwrap();
    settle(&mut ui);
    // Into the db, whatever the root list does.
    ui.goto(vec!["CSDb".into()]);
    settle(&mut ui);
    ui
}

fn enter(ui: &mut Ui, name: &str) {
    ui.navigator.enter(&[name]);
    ui.show_changed();
}

/// Drag `dx` slowly enough not to be a flick, and let go.
fn drag(ui: &mut Ui, dx: f64) -> bool {
    if !ui.pan_start(dx, true) {
        return false;
    }
    ui.pan(dx, SIZE.x as f64);
    frame(ui, vec![]);
    std::thread::sleep(Duration::from_millis(100));
    ui.pan(0.0, SIZE.x as f64);
    std::thread::sleep(Duration::from_millis(100));
    ui.pan_end();
    true
}

fn path(ui: &Ui) -> Vec<String> {
    ui.navigator.stack[ui.navigator.pos as usize].path.clone()
}

#[test]
fn a_tapped_folder_scrolls_in_from_the_first_frame() {
    let mut ui = browse();
    let rows = frame(&mut ui, vec![]);
    let pos = rows.iter().find(|r| r.0 == "All").expect("no All row").1;
    assert!(pos < SIZE.x);
    ui.picker.pick_selected();
    let all = ui.navigator.stack[ui.navigator.pos as usize].path.len();
    frame(&mut ui, vec![]);
    assert_eq!(path(&ui).len(), all + 1);
    let texts = frame(&mut ui, vec![]);
    assert!(ui.scrolling());
    assert!((ui.picker.list_dx - ui.other.list_dx - SIZE.x).abs() < 1.5);
    // The title stays put, drawn once.
    let titles: Vec<_> = texts.iter().filter(|t| t.0 == " CSDb ").collect();
    let before = rows.iter().find(|t| t.0 == " CSDb ").unwrap();
    assert_eq!(titles, [before]);
    assert!(texts.iter().any(|t| t.0.starts_with("Demo") && t.1 > pos));
    assert!(texts.iter().any(|t| t.0 == "All" && t.1 <= pos));
    settle(&mut ui);
    assert_eq!(ui.pager.page(), Page::Picker);
}

#[test]
fn dragging_right_goes_back_and_left_forward() {
    let mut ui = browse();
    enter(&mut ui, "Authors");
    settle(&mut ui);
    frame(&mut ui, vec![egui::Event::Text("g".into())]);
    frame(&mut ui, vec![]);
    ui.picker.set_scroll(300.0);
    frame(&mut ui, vec![]);
    let query = ui.picker.query(0).unwrap().to_owned();
    let scroll = ui.picker.scroll();
    assert_eq!((query.as_str(), scroll), ("g", 300.0));
    enter(&mut ui, "G30");
    settle(&mut ui);
    let leaf = path(&ui);

    assert!(drag(&mut ui, 100.0));
    settle(&mut ui);
    assert_eq!(path(&ui), leaf);

    assert!(drag(&mut ui, 400.0));
    settle(&mut ui);
    assert_eq!(path(&ui), ["CSDb", "Authors"]);
    assert_eq!(ui.picker.query(0), Some("g"));
    assert_eq!(ui.picker.scroll(), scroll);

    assert!(drag(&mut ui, -400.0));
    settle(&mut ui);
    assert_eq!(path(&ui), leaf);
    assert!(ui.is_open());

    // The leaf: on to the emulator, and back.
    assert!(drag(&mut ui, -400.0));
    settle(&mut ui);
    assert!(!ui.is_open());
    assert!(drag(&mut ui, 400.0));
    settle(&mut ui);
    assert!(ui.is_open());
    assert_eq!(path(&ui), leaf);
}

#[test]
fn typing_goes_to_the_folder_swiped_to() {
    let mut ui = browse();
    enter(&mut ui, "Authors");
    settle(&mut ui);
    drag(&mut ui, 400.0);
    frame(&mut ui, vec![]);
    frame(&mut ui, vec![egui::Event::Text("a".into())]);
    settle(&mut ui);
    assert_eq!(path(&ui), ["CSDb"]);
    assert_eq!(ui.picker.query(0), Some("a"));
}

#[test]
fn a_finger_catches_a_scrolling_folder() {
    let mut ui = browse();
    enter(&mut ui, "Authors");
    frame(&mut ui, vec![]);
    let now = Instant::now();
    assert!(ui.pan_start(-10.0, true));
    ui.pan(SIZE.x as f64, SIZE.x as f64);
    assert_eq!(ui.lists.tick(now), 0.0);
    std::thread::sleep(Duration::from_millis(100));
    ui.pan_end();
    settle(&mut ui);
    assert_eq!(path(&ui), ["CSDb"]);
}

#[test]
fn dragging_right_at_the_root_quits() {
    let mut ui = browse();
    ui.navigator.to_depth(0);
    ui.show_changed();
    settle(&mut ui);
    let power = |ui: &mut Ui| frame(ui, vec![]).into_iter().find(|t| t.0 == POWER);
    for running in [false, true] {
        assert!(power(&mut ui).is_none());
        assert!(ui.pan_start(10.0, running));
        ui.pan(40.0, SIZE.x as f64);
        power(&mut ui);
        assert!(power(&mut ui).is_some_and(|t| t.1 < 40.0));
        assert!(!ui.quit_armed());
        ui.pan(400.0, SIZE.x as f64);
        assert!(power(&mut ui).is_some_and(|t| t.1 > 0.0));
        assert!(ui.quit_armed() && !ui.next_armed());
        // Back again, and no further.
        ui.pan(-1000.0, SIZE.x as f64);
        assert!(!ui.quit_armed());
        assert_eq!(ui.pager.pos(), 0.0);
        ui.pan(400.0, SIZE.x as f64);
        ui.pan_end();
        assert!(!ui.quit_armed());
        settle(&mut ui);
        assert!(ui.is_open());
        assert_eq!(ui.pager.pos(), 0.0);
    }
}

#[test]
fn nothing_to_pan_to() {
    let mut ui = browse();
    ui.navigator.to_depth(0);
    ui.show_changed();
    settle(&mut ui);
    // Past the last folder with nothing running.
    enter(&mut ui, FAVORITES);
    settle(&mut ui);
    assert!(!ui.pan_start(-10.0, false));
    assert!(!ui.scrolling());
}

/// Hold a finger at `pos`, then let go.
fn long_press(ui: &mut Ui, pos: egui::Pos2) {
    let touch = |phase| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(1),
        phase,
        pos,
        force: None,
    };
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(ui, vec![egui::Event::PointerMoved(pos)]);
    frame(ui, vec![touch(egui::TouchPhase::Start), button(true)]);
    std::thread::sleep(Duration::from_millis(900));
    for _ in 0..70 {
        frame(ui, vec![]);
    }
    frame(
        ui,
        vec![
            touch(egui::TouchPhase::End),
            button(false),
            egui::Event::PointerGone,
        ],
    );
    frame(ui, vec![]);
}

#[test]
fn a_long_press_offers_to_add_a_favorite_outside_the_deletable_lists() {
    let mut ui = browse();
    let dir = tempfile::tempdir().unwrap();
    ui.favorites = Some(Playlists::load(dir.path()));
    enter(&mut ui, "All");
    settle(&mut ui);
    long_press(&mut ui, egui::pos2(200.0, 250.0));
    assert!(ui.has_menu());
    let texts = frame(&mut ui, vec![]);
    assert!(!texts.iter().any(|t| t.0 == DELETE), "{texts:?}");
    assert_eq!(
        ui.menu_actions,
        [
            MenuAction::Open,
            MenuAction::AddFavorite,
            MenuAction::Cancel
        ]
    );
    let (_, _, file) = ui.menu_target.take().unwrap();
    ui.close_menu();
    ui.add_favorite(&file);
    assert!(Playlists::load(dir.path()).is_favorite(&file));
}

#[test]
fn a_long_press_in_favorites_offers_delete() {
    let mut ui = browse();
    let pos = egui::pos2(200.0, 250.0);
    let (dir, mut files) = (tempfile::tempdir().unwrap(), vec![]);
    database::files::collect_db_text(
        "id:1\ttitle:A\tdownload:http://x/a.zip\nid:2\ttitle:B\tdownload:http://x/b.zip\n",
        &Default::default(),
        &mut files,
    );
    let mut favorites = Playlists::load(dir.path());
    for file in &files {
        favorites.toggle(0, file, "");
    }
    ui.navigator
        .add_playlist(FAVORITES, favorites.lists[0].files);
    ui.favorites = Some(favorites);
    ui.goto(vec![FAVORITES.into()]);
    settle(&mut ui);
    long_press(&mut ui, pos);
    assert!(ui.has_menu());
    let texts = frame(&mut ui, vec![]);
    for row in [OPEN, DELETE, CANCEL] {
        assert!(texts.iter().any(|t| t.0 == row), "{texts:?}");
    }
    let (list, item, file) = ui.menu_target.take().unwrap();
    ui.close_menu();
    ui.open_path(vec![list.clone(), item.to_string()]);
    let url = file.get_meta("download");
    assert!(matches!(ui.requests.pop(), Some(UiRequest::Fetch(asked)) if asked == url));
    ui.fetched(Err(anyhow::anyhow!("gone")));
    assert!(ui.pending_open.is_none());
    ui.delete(&list, &file);
    let left = Playlists::load(dir.path());
    assert_eq!(left.lists[0].files.len(), 1);
    assert!(!left.is_favorite(&file));
}

#[test]
fn deleting_a_local_entry_removes_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.prg");
    std::fs::write(&path, b"").unwrap();
    let mut ui = browse();
    ui.delete(LOCAL, &EmuFile::new("a.prg", path.clone()));
    assert!(!path.exists());
}

#[test]
fn the_settings_scroll_by_a_drag_that_changes_none() {
    let mut ui = Ui::new();
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    ui.db_updated = Some(None);
    ui.settings.go(SETTINGS, Instant::now());
    std::thread::sleep(Duration::from_millis(250));
    let before = crate::settings::get();
    let y_of = |ui: &mut Ui, events| {
        let ctx = ui.ctx.clone();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(538.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        out.textures_delta.clear();
        out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Fast Load" => Some(t.pos.y),
            _ => None,
        })
    };
    let touch = |phase, y| {
        let pos = egui::pos2(200.0, y);
        let mut events = vec![
            egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos,
                force: None,
            },
            egui::Event::PointerMoved(pos),
        ];
        if phase != egui::TouchPhase::Move {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: phase == egui::TouchPhase::Start,
                modifiers: Default::default(),
            });
        }
        events
    };
    // egui scrolls by a drag once it has seen a touch, as the cog's was.
    let cog = |phase| touch(phase, 399.0);
    y_of(&mut ui, cog(egui::TouchPhase::Start));
    y_of(&mut ui, cog(egui::TouchPhase::End));
    y_of(&mut ui, vec![]);
    let from = y_of(&mut ui, vec![]).expect("no settings");
    y_of(&mut ui, touch(egui::TouchPhase::Start, 300.0));
    y_of(&mut ui, touch(egui::TouchPhase::Move, 250.0));
    y_of(&mut ui, touch(egui::TouchPhase::Move, 200.0));
    y_of(&mut ui, touch(egui::TouchPhase::End, 200.0));
    let to = y_of(&mut ui, vec![]).expect("scrolled out of view");
    assert!(to < from - 50.0, "{from} to {to}");
    assert_eq!(crate::settings::get(), before);
}

#[test]
fn the_render_settings_stop_at_the_ends() {
    use crate::settings::{MSAA, REFRESH_RATES, RESOLUTIONS, Settings, step};
    let usual = Settings::default();
    assert_eq!(step(&MSAA, 1, -1), 1);
    assert_eq!(step(&MSAA, 2, 1), 4);
    assert_eq!(step(&RESOLUTIONS, 150, 1), 150);
    assert!(MSAA.contains(&usual.msaa));
    assert!(RESOLUTIONS.contains(&usual.resolution));
    assert!(REFRESH_RATES.contains(&usual.refresh_rate));
}

#[test]
fn the_monitors_and_keyboards_go_around() {
    use crate::settings::{Keyboard, Monitor};
    assert_eq!(Keyboard::C64.step(1), Keyboard::A1200);
    assert_eq!(Keyboard::A1200.step(1), Keyboard::Spectrum);
    assert_eq!(Keyboard::Spectrum.step(1), Keyboard::AtariXl);
    assert_eq!(Keyboard::AtariXl.step(1), Keyboard::AtariSt);
    assert_eq!(Keyboard::AtariSt.step(1), Keyboard::Pc);
    assert_eq!(Keyboard::Pc.step(1), Keyboard::C64);
    assert_eq!(Monitor::Commodore.step(1), Monitor::Cm14);
    assert_eq!(Monitor::Sc1224.step(1), Monitor::Commodore);
    assert_eq!(Monitor::Commodore.step(-1), Monitor::Sc1224);
    assert_eq!(Monitor::Cm14.step(0), Monitor::Cm14);
}

#[test]
fn the_brightness_steps_and_stops_at_its_ends() {
    let ctx = Ui::new().ctx.clone();
    let mut value = 100;
    let mut frame = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(538.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let white = egui::Color32::WHITE;
            brightness_row(ui, &mut value, white, white);
        });
        out.textures_delta.clear();
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
            _ => None,
        });
        (value, texts.collect::<Vec<_>>())
    };
    frame(vec![]);
    let (_, texts) = frame(vec![]);
    let mut click = |sign: &str| {
        let pos = texts.iter().find(|t| t.0 == sign).unwrap().1.center();
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(pos), press(true)]);
        frame(vec![press(false)]).0
    };
    assert_eq!(click("-"), 90);
    assert_eq!(click("+"), 100);
    assert_eq!((0..12).map(|_| click("-")).last(), Some(0));
    assert_eq!((0..20).map(|_| click("+")).last(), Some(MAX_BRIGHTNESS));
}

#[test]
fn in_vr_the_picker_stays() {
    let mut ui = browse();
    ui.one_page = true;
    settle(&mut ui);
    assert!(!ui.pan_start(-10.0, true));
    ui.close();
    settle(&mut ui);
    assert!(ui.is_open());
    assert_eq!(ui.pager.pos(), 0.0);
    ui.emulator_keys = true;
    assert!(!ui.takes_input());
    ui.load_error("no");
    assert!(ui.takes_input() && !ui.load_failed);
}

#[test]
fn in_vr_one_row_of_keys_is_always_there() {
    let mut ui = browse();
    ui.one_page = true;
    frame(&mut ui, vec![]);
    frame(&mut ui, vec![]);
    let row: Vec<_> = ui.key_rects.iter().map(|(b, _)| *b).collect();
    assert_eq!(row, ROWS[1]);
    assert!(ui.key_rects.iter().all(|(_, r)| r.max.y <= SIZE.y));
}

#[test]
fn a_long_press_offers_to_create_in_vr_only() {
    for vr in [false, true] {
        let mut ui = browse();
        ui.one_page = vr;
        enter(&mut ui, "All");
        settle(&mut ui);
        long_press(&mut ui, egui::pos2(200.0, 250.0));
        assert_eq!(ui.menu_actions.contains(&MenuAction::Create), vr);
    }
}

#[test]
fn the_setup_picker_is_all_there_is() {
    let mut ui = browse();
    ui.one_page = true;
    ui.setup = Some(Setup::Keyboard(crate::settings::Keyboard::Spectrum));
    settle(&mut ui);
    let texts: Vec<_> = frame(&mut ui, vec![]).into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts, ["ZX Spectrum", "<", ">", "OK"]);
    assert!(!ui.pan_start(50.0, false) && ui.key_at(269.0, 590.0).is_none());
}

#[test]
#[cfg(feature = "quest")]
fn the_settings_open_the_setup_picker() {
    let settings = crate::settings::get();
    opens("Change setup", Setup::Keyboard(settings.keyboard));
    opens("Change monitor", Setup::Monitor(settings.monitor));
}

#[cfg(feature = "quest")]
fn opens(label: &str, setup: Setup) {
    let mut ui = browse();
    ui.one_page = true;
    ui.settings.go(SETTINGS, Instant::now());
    std::thread::sleep(Duration::from_millis(250));
    let mut draw = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 1600.0))),
            events,
            ..Default::default()
        };
        let mut out = ui.ctx.clone().run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx());
        });
        out.textures_delta.clear();
        let at = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        });
        (at, ui.setup)
    };
    draw(vec![]);
    let pos = draw(vec![]).0.expect("no button");
    let press = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    draw(vec![egui::Event::PointerMoved(pos), press(true)]);
    assert_eq!(draw(vec![press(false)]).1, Some(setup));
}

#[test]
#[cfg(feature = "quest")]
fn the_connect_page_asks_for_a_terminal() {
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: nextest has a process for each test.
    unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.path()) };
    std::fs::create_dir_all(crate::paths::ssh_dir()).unwrap();
    let mut ui = browse();
    ui.one_page = true;
    ui.settings.go(SETTINGS, Instant::now());
    std::thread::sleep(Duration::from_millis(250));
    let asked = std::cell::RefCell::new(Vec::new());
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 1800.0))),
            events,
            ..Default::default()
        };
        let mut out = ui.ctx.clone().run_ui(input, |egui_ui| {
            asked.borrow_mut().extend(ui.draw(egui_ui.ctx()));
        });
        out.textures_delta.clear();
        out.shapes
    };
    let click = |ui: &mut Ui, label: &str| {
        draw(ui, vec![]);
        let pos = draw(ui, vec![]).iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
            _ => None,
        });
        let pos = pos.unwrap_or_else(|| panic!("no {label}"));
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(ui, vec![egui::Event::PointerMoved(pos), press(true)]);
        draw(ui, vec![press(false)]);
        draw(ui, vec![]);
    };
    click(&mut ui, "Connect");
    assert!(ui.has_ssh() && !ui.soft_keyboard);
    click(&mut ui, "In a window");
    assert!(asked.borrow().is_empty());
    click(&mut ui, "user@host");
    assert!(ui.soft_keyboard);
    draw(&mut ui, vec![egui::Event::Text("me@pc".into())]);
    click(&mut ui, "password");
    draw(&mut ui, vec![egui::Event::Text("secret".into())]);
    click(&mut ui, "On the monitor");
    let request = asked.borrow_mut().pop();
    let Some(UiRequest::Ssh(SshRequest::Connect { target, password, floats: false })) = request else {
        panic!("not asked for");
    };
    assert_eq!((target, password.as_str()), ("me@pc".parse().unwrap(), "secret"));
    ui.ssh_unknown("SHA256:abc".into());
    click(&mut ui, "Trust");
    assert!(matches!(asked.borrow_mut().pop(), Some(UiRequest::Ssh(SshRequest::Trust))));
    assert!(ui.close_ssh() && !ui.close_ssh());
    assert!(matches!(ui.requests.pop(), Some(UiRequest::Ssh(SshRequest::Cancel))));
    // The target is kept, and the password is not.
    ui.open_ssh();
    let shapes = draw(&mut ui, vec![]);
    let has = |text: &str| shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text));
    assert!(has("me@pc") && has("password"));
}

#[test]
#[cfg(feature = "quest")]
fn the_create_page_makes_and_changes() {
    use crate::documents::library::{Design, LabelType, TextDirection, What};
    let mut ui = browse();
    ui.one_page = true;
    let asked = std::cell::RefCell::new(Vec::new());
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 1040.0))),
            events,
            ..Default::default()
        };
        let mut out = ui.ctx.clone().run_ui(input, |egui_ui| {
            asked.borrow_mut().extend(ui.draw(egui_ui.ctx()));
        });
        out.textures_delta.clear();
        out.shapes
    };
    let place = |ui: &mut Ui, label: &str| {
        draw(ui, vec![]);
        let pos = draw(ui, vec![]).iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect()),
            _ => None,
        });
        pos.unwrap_or_else(|| panic!("no {label}"))
    };
    let click_at = |ui: &mut Ui, pos: egui::Pos2| {
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(ui, vec![egui::Event::PointerMoved(pos), press(true)]);
        draw(ui, vec![press(false)]);
        draw(ui, vec![]);
    };
    let click = |ui: &mut Ui, label: &str| {
        let pos = place(ui, label).center();
        click_at(ui, pos);
    };
    ui.open_create(None, Design::default());
    // All of it is on the page.
    let all = ["What", "Color", "Label Type", "Label Color", "Label Text", "Font", "Create"];
    assert!(all.iter().all(|label| place(&mut ui, label).max.y < 1040.0 && place(&mut ui, label).max.x < 480.0));
    click(&mut ui, "Magazine Holder");
    assert!(place(&mut ui, "Create").max.y < 1040.0);
    click(&mut ui, "Horizontal");
    click(&mut ui, "Across");
    // The second colour, and the third ink.
    let swatch = |ui: &mut Ui, label: &str, n: f32| place(ui, label).left_bottom() + egui::vec2(22.0 + n * 52.0, 32.0);
    let pos = swatch(&mut ui, "Color", 1.0);
    click_at(&mut ui, pos);
    let pos = swatch(&mut ui, "Label Color", 2.0);
    click_at(&mut ui, pos);
    let pos = place(&mut ui, "Label Text").left_bottom() + egui::vec2(40.0, 30.0);
    click_at(&mut ui, pos);
    assert!(ui.soft_keyboard);
    draw(&mut ui, vec![egui::Event::Text("Zzap 1986".into())]);
    click(&mut ui, "Plain");
    click(&mut ui, "Mononoki");
    assert!(asked.borrow().is_empty());
    click(&mut ui, "Create");
    let design = Design {
        what: What::Holder,
        color: [40, 70, 150],
        label_type: LabelType::Horizontal,
        label_color: [45, 85, 180],
        text_direction: TextDirection::Across,
        text: "Zzap 1986".into(),
        font: 2,
    };
    assert!(matches!(asked.borrow_mut().pop(), Some(UiRequest::Design(None, own)) if own == design));
    assert!(!ui.has_create() && !ui.soft_keyboard);

    // One that is there keeps what it is, and a colour of its own.
    let dir = std::path::PathBuf::from("Books/Zzap");
    ui.open_create(Some(dir.clone()), Design { color: [1, 2, 3], ..design.clone() });
    click(&mut ui, "3.5\" Box");
    click(&mut ui, "Blank");
    click(&mut ui, "Change");
    let changed = Design { color: [1, 2, 3], label_type: LabelType::Blank, ..design };
    assert!(matches!(asked.borrow_mut().pop(), Some(UiRequest::Design(Some(own), own_design)) if (&own, &own_design) == (&dir, &changed)));
    ui.open_create(None, Design::default());
    assert!(ui.close_create() && !ui.close_create() && ui.requests.is_empty());
}
