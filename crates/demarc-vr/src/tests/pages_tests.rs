use std::time::Duration;

use super::*;
use crate::made::Kind;

fn vr_ui() -> Ui {
    let mut ui = Ui::new();
    let mut files = vec![];
    let text = "id:1\ttitle:Demo\tauthor:G\tcategory:Demo\tdownload:http://x/1.zip\n";
    database::files::collect_db_text(text, &Default::default(), &mut files);
    ui.set_db(vec![("CSDb".into(), files.leak())]).unwrap();
    ui.one_page = true;
    ui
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
            brightness_row(ui, &mut value);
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
fn the_settings_open_the_setup_picker() {
    let settings = crate::settings::get();
    opens("Change setup", Setup::Keyboard(settings.keyboard));
    opens("Change monitor", Setup::Monitor(settings.monitor));
}

fn opens(label: &str, setup: Setup) {
    let mut ui = vr_ui();
    ui.open_settings();
    std::thread::sleep(Duration::from_millis(250));
    let mut draw = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 1600.0))),
            events,
            ..Default::default()
        };
        let mut out = ui.ctx.clone().run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx(), &mut VrPages::default());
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
fn the_connect_page_asks_for_a_terminal() {
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: nextest has a process for each test.
    unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.path()) };
    std::fs::create_dir_all(crate::ssh::dir()).unwrap();
    let mut ui = vr_ui();
    let pages = std::cell::RefCell::new(VrPages::default());
    ui.open_settings();
    std::thread::sleep(Duration::from_millis(250));
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(480.0, 1800.0))),
            events,
            ..Default::default()
        };
        let mut out = ui.ctx.clone().run_ui(input, |egui_ui| {
            ui.draw(egui_ui.ctx(), &mut *pages.borrow_mut());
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
    assert!(pages.borrow().has_ssh() && !ui.soft_keyboard);
    click(&mut ui, "In a window");
    assert!(pages.borrow().requests.is_empty());
    click(&mut ui, "user@host");
    assert!(ui.soft_keyboard);
    draw(&mut ui, vec![egui::Event::Text("me@pc".into())]);
    click(&mut ui, "password");
    draw(&mut ui, vec![egui::Event::Text("secret".into())]);
    click(&mut ui, "On the monitor");
    let request = pages.borrow_mut().requests.pop();
    let Some(PageRequest::Ssh(SshRequest::Connect { target, password, floats: false })) = request else {
        panic!("not asked for");
    };
    assert_eq!((target, password.as_str()), ("me@pc".parse().unwrap(), "secret"));
    pages.borrow_mut().ssh_unknown("SHA256:abc".into());
    click(&mut ui, "Trust");
    assert!(matches!(pages.borrow_mut().requests.pop(), Some(PageRequest::Ssh(SshRequest::Trust))));
    assert!(pages.borrow_mut().close_ssh(&mut ui) && !pages.borrow_mut().close_ssh(&mut ui));
    assert!(matches!(pages.borrow_mut().requests.pop(), Some(PageRequest::Ssh(SshRequest::Cancel))));
    // The target is kept, and the password is not.
    pages.borrow_mut().open_ssh();
    let shapes = draw(&mut ui, vec![]);
    let has = |text: &str| shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text));
    assert!(has("me@pc") && has("password"));
}

#[test]
fn the_create_page_makes_and_changes() {
    use crate::documents::library::{Design, LabelType, TextDirection, What};
    let mut ui = vr_ui();
    let pages = std::cell::RefCell::new(VrPages::default());
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(DIALOG_WIDTH, 1100.0))),
            events,
            ..Default::default()
        };
        let ctx = pages.borrow().dialog_ctx().clone();
        let mut out = ctx.run_ui(input, |egui_ui| {
            pages.borrow_mut().draw_in_room(ui, egui_ui.ctx());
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
    pages.borrow_mut().open_create(None, Design::default());
    // All of it is on the page.
    let all = ["What", "Color", "Label Type", "Label Color", "Label Text", "Font", "Create"];
    assert!(all.iter().all(|label| place(&mut ui, label).max.y < 1100.0 && place(&mut ui, label).max.x < DIALOG_WIDTH));
    click(&mut ui, "Magazine Holder");
    assert!(place(&mut ui, "Create").max.y < 1100.0);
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
    // It stays closed until the field is clicked again.
    pages.borrow_mut().stop_typing(&mut ui);
    draw(&mut ui, vec![]);
    assert!(!ui.soft_keyboard);
    click_at(&mut ui, pos);
    assert!(ui.soft_keyboard);
    draw(&mut ui, vec![egui::Event::Text("Zzap 1986".into())]);
    click(&mut ui, "Mononoki");
    assert!(pages.borrow().requests.is_empty());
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
    assert!(matches!(pages.borrow_mut().requests.pop(), Some(PageRequest::Design(None, own)) if own == design));
    assert!(!pages.borrow().has_create() && !ui.soft_keyboard);

    // One that is there keeps what it is, and a colour of its own.
    let dir = std::path::PathBuf::from("Books/Zzap");
    pages.borrow_mut().open_create(Some(dir.clone()), Design { color: [1, 2, 3], ..design.clone() });
    click(&mut ui, "3.5\" Box");
    click(&mut ui, "Blank");
    click(&mut ui, "Change");
    let changed = Design { color: [1, 2, 3], label_type: LabelType::Blank, ..design };
    assert!(matches!(pages.borrow_mut().requests.pop(), Some(PageRequest::Design(Some(own), own_design)) if (&own, &own_design) == (&dir, &changed)));

    // A floppy has a line for each of its label, and a 5.25" one no colour.
    let image = std::path::PathBuf::from("Desk/game.adf");
    let has = |ui: &mut Ui, label: &str| {
        draw(ui, vec![]);
        draw(ui, vec![]).iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label))
    };
    for (kind, has_color) in [(Kind::Floppy525, false), (Kind::Floppy35, true)] {
        let floppy = Design { what: What::Medium(kind), text: "Game\nGroup\n#1".into(), ..Design::default() };
        pages.borrow_mut().open_create(Some(image.clone()), floppy.clone());
        assert_eq!((has(&mut ui, "Color"), has(&mut ui, "What")), (has_color, false));
        assert!(has(&mut ui, &floppy.text) && place(&mut ui, "Change").max.y < 1100.0);
        click(&mut ui, "Vertical");
        let title = place(&mut ui, "Label Text").left_bottom() + egui::vec2(300.0, 25.0);
        click_at(&mut ui, title);
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        draw(&mut ui, vec![enter, egui::Event::Text("II".into())]);
        click(&mut ui, "Change");
        let changed = Design { label_type: LabelType::Vertical, text: "Game\nII\nGroup\n#1".into(), ..floppy };
        let Some(PageRequest::Design(own, design)) = pages.borrow_mut().requests.pop() else { panic!("no request") };
        assert_eq!((own.as_ref(), design), (Some(&image), changed));
    }
    pages.borrow_mut().open_create(None, Design::default());
    click(&mut ui, "Cancel");
    assert!(!pages.borrow().has_create() && pages.borrow().requests.is_empty());
    pages.borrow_mut().open_create(None, Design::default());
    assert!(pages.borrow_mut().close_create(&mut ui) && !pages.borrow_mut().close_create(&mut ui) && pages.borrow().requests.is_empty());
}

#[test]
fn a_dialog_asks_only_for_what_yes_stands_for() {
    let mut ui = vr_ui();
    let pages = std::cell::RefCell::new(VrPages::default());
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(DIALOG_WIDTH, 1100.0))),
            events,
            ..Default::default()
        };
        let ctx = pages.borrow().dialog_ctx().clone();
        let mut out = ctx.run_ui(input, |egui_ui| {
            pages.borrow_mut().draw_in_room(ui, egui_ui.ctx());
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
    let open = || pages.borrow_mut().open_dialog(Dialog::confirm("Empty Trash?", PageRequest::EmptyTrash));
    open();
    click(&mut ui, "No");
    assert!(!pages.borrow().is_open() && pages.borrow().requests.is_empty());
    open();
    assert!(pages.borrow_mut().close(&mut ui) && pages.borrow().requests.is_empty());
    // The one that is opened takes the other's place.
    pages.borrow_mut().open_create(None, Default::default());
    assert!(pages.borrow().has_create() && !pages.borrow().has_dialog());
    open();
    assert!(!pages.borrow().has_create() && pages.borrow().has_dialog());
    click(&mut ui, "Yes");
    assert!(!pages.borrow().is_open());
    assert!(matches!(pages.borrow_mut().requests.pop(), Some(PageRequest::EmptyTrash)));
}

#[test]
fn the_settings_dialog_changes_them_without_the_setup_and_connect() {
    let mut ui = vr_ui();
    let pages = std::cell::RefCell::new(VrPages::default());
    let draw = |ui: &mut Ui, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(DIALOG_WIDTH, 1100.0))),
            events,
            ..Default::default()
        };
        let ctx = pages.borrow().dialog_ctx().clone();
        let mut size = egui::Vec2::ZERO;
        let mut out = ctx.run_ui(input, |egui_ui| size = pages.borrow_mut().draw_in_room(ui, egui_ui.ctx()));
        out.textures_delta.clear();
        (out.shapes, size)
    };
    let find = |ui: &mut Ui, label: &str| {
        draw(ui, vec![]);
        draw(ui, vec![]).0.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
            _ => None,
        })
    };
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let click = |ui: &mut Ui, label: &str| {
        let pos = find(ui, label).unwrap_or_else(|| panic!("no {label}"));
        draw(ui, vec![egui::Event::PointerMoved(pos), press(pos, true)]);
        draw(ui, vec![press(pos, false)]);
    };
    pages.borrow_mut().open_create(None, Default::default());
    pages.borrow_mut().open_settings();
    assert!(!pages.borrow().has_create() && pages.borrow().is_open());
    let old = crate::settings::get();
    click(&mut ui, "Disk Sound");
    click(&mut ui, "3D Audio");
    let changed = Settings { disk_sound: !old.disk_sound, spatial_audio: !old.spatial_audio, ..old };
    assert!(crate::settings::get() == changed);
    let size = draw(&mut ui, vec![]).1;
    assert!(size.x <= DIALOG_WIDTH && size.y < 1100.0, "{size}");

    // A finger drags the list to its end.
    let touch = |phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase,
        pos,
        force: None,
    };
    let gone = ["Hide AI", "Autoplay", "Brighter Picture", "Change monitor", "Change setup", "Connect", old.location.name()];
    assert!(gone.iter().all(|label| find(&mut ui, label).is_none()));
    let (from, to) = (egui::pos2(300.0, 800.0), egui::pos2(300.0, 100.0));
    draw(&mut ui, vec![touch(egui::TouchPhase::Start, from), egui::Event::PointerMoved(from), press(from, true)]);
    for part in [0.5, 1.0] {
        let at = from.lerp(to, part);
        draw(&mut ui, vec![touch(egui::TouchPhase::Move, at), egui::Event::PointerMoved(at)]);
    }
    draw(&mut ui, vec![touch(egui::TouchPhase::End, to), press(to, false), egui::Event::PointerGone]);
    assert!(crate::settings::get() == changed);
    assert!(find(&mut ui, "Refresh Rate Auto").is_some_and(|at| at.y < size.y - 80.0));
    assert!(gone.iter().all(|label| find(&mut ui, label).is_none()));
    click(&mut ui, "Close");
    assert!(!pages.borrow().is_open());
    pages.borrow_mut().open_settings();
    assert!(pages.borrow_mut().close(&mut ui) && !pages.borrow().is_open());
}
