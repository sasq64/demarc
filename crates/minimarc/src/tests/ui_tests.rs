use super::*;

#[test]
fn the_heart_shows_left_of_the_info_text() {
    let mut ui = Ui::new();
    let mut files = vec![];
    database::files::collect_db_text(
        "id:1\ttitle:A\tauthor:G\tcategory:Demo\tdownload:http://x/a.zip\n",
        &Default::default(),
        &mut files,
    );
    ui.playing = files.pop();
    ui.info("\"A\"\nG (2025)\nC64 Demo");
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
    assert!(rect.max.x < 538.0 && rect.min.y >= 0.0);
}

#[test]
fn the_heart_is_not_part_of_the_key_bar() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    let ctx = ui.ctx.clone();
    let mut draw = |ui: &mut Ui| {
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
        let mut picked = None;
        let mut out = ctx.run_ui(input, |egui_ui| picked = ui.draw(egui_ui.ctx()));
        out.textures_delta.clear();
        picked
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
    ui.pan_start();
    ui.pan(-100.0, size.x as f64);
    draw(&mut ui, vec![egui::Event::PointerMoved(to)]);
    let moved = ctx.layer_transform_to_global(retro_ui::picker::layer_id());
    let x = moved.expect("the picker did not move").translation.x;
    assert!((x + 100.0).abs() < 1.0, "{x}");
    assert!(draw(&mut ui, vec![button(to, false)]).is_none());
    assert_eq!(depth(&ui), before);
    ui.pan_end();

    ui.close();
    std::thread::sleep(Duration::from_millis(250));
    draw(&mut ui, vec![]);
    assert_eq!(ui.scroll_pos(), 1.0);
    assert!(!ui.is_open() && ui.has_list());
}
