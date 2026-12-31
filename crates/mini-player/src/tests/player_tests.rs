use super::*;
use database::emu_file::EmuFile;

#[test]
fn the_picker_draws_and_enters_a_list() {
    let mut ui = Ui::new();
    let files: &'static [EmuFile] = Box::leak(Box::new([EmuFile::default()]));
    ui.set_db(vec![("CSDb".into(), files)]).unwrap();
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            assert!(ui.draw(egui_ui.ctx(), &mut ()).is_empty());
        });
        output.textures_delta.clear();
    }
    assert!(ui.is_open());
}

#[test]
fn the_key_bar_finds_the_button_under_a_finger() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            ui.draw(egui_ui.ctx(), &mut ());
        });
        output.textures_delta.clear();
    }
    let screen = ctx.content_rect();
    let scale = ctx.pixels_per_point() as f64;
    let at = |x: f32, y: f32| ui.key_at(x as f64 * scale, y as f64 * scale);
    let (w, bottom) = (screen.width() / 8.0, screen.bottom());
    assert_eq!(at(w * 0.5, bottom - 90.0), Some(Button::F1));
    assert_eq!(at(w * 7.5, bottom - 90.0), Some(Button::Csdb));
    assert_eq!(at(w * 0.5, bottom - 30.0), Some(Button::Disk));
    assert_eq!(at(w * 7.5, bottom - 30.0), Some(Button::Back));
    assert_eq!(at(w * 0.5, screen.top() + 10.0), None);
}

#[test]
fn an_amiga_key_bar_has_the_mouse_buttons() {
    let mut ui = Ui::new();
    ui.keys_open = true;
    ui.platform = Platform::Amiga;
    let ctx = ui.ctx.clone();
    for _ in 0..3 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |egui_ui| {
            ui.draw(egui_ui.ctx(), &mut ());
        });
        output.textures_delta.clear();
    }
    let screen = ctx.content_rect();
    let scale = ctx.pixels_per_point() as f64;
    let at = |x: f32, y: f32| ui.key_at(x as f64 * scale, y as f64 * scale);
    let (w, bottom) = (screen.width() / 8.0, screen.bottom());
    assert_eq!(at(w * 0.5, bottom - 90.0), Some(Button::MouseLeft));
    assert_eq!(at(w * 2.5, bottom - 90.0), Some(Button::Tab));
    assert_eq!(at(w * 3.5, bottom - 90.0), Some(Button::Esc));
}

#[test]
fn the_crt_shader_validates() {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(CRT_WGSL).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn a_frame_moved_off_the_left_edge_is_cropped() {
    let (rect, crop) = clip_rect((1000.0, 800.0), (0.0, 0.0, 1000.0, 800.0), -250.0);
    assert_eq!(rect, (0.0, 0.0, 750.0, 800.0));
    assert_eq!(crop, [0.25, 0.0, 0.75, 1.0]);
}

#[test]
fn a_zoomed_frame_stays_on_its_page() {
    let win = (1000.0, 800.0);
    let zoomed = (-500.0, 0.0, 2000.0, 800.0);
    let (rect, crop) = clip_rect(win, zoomed, 600.0);
    assert_eq!(rect, (600.0, 0.0, 400.0, 800.0));
    assert_eq!(crop, [0.25, 0.0, 0.2, 1.0]);
    let (rect, crop) = clip_rect(win, zoomed, -200.0);
    assert_eq!(rect, (0.0, 0.0, 800.0, 800.0));
    assert_eq!(crop, [0.35, 0.0, 0.4, 1.0]);
    // Nothing is left in view once the picker covers the window.
    assert_eq!(clip_rect(win, zoomed, 1000.0).0.0, 1000.0);
}

#[test]
fn letter_keys_and_modifiers_map_to_android_values() {
    assert_eq!(letter_keycode(&Key::Character("a".into())), Some(29));
    assert_eq!(letter_keycode(&Key::Character("w".into())), Some(51));
    assert_eq!(letter_keycode(&Key::Character("1".into())), None);
    assert_eq!(full_meta(meta_bit(KeyCode::AltLeft)), 0x12);
    assert_eq!(full_meta(meta_bit(KeyCode::ShiftRight)), 0x81);
    assert_eq!(full_meta(0), 0);
}

#[test]
fn video_delay_follows_the_output_latency() {
    let delay = |latency| Delays::PHONE.frames(Duration::from_millis(20), latency);
    assert_eq!(delay(Duration::ZERO), 12);
    assert_eq!(delay(Delays::PHONE.latency), 12);
    assert_eq!(delay(Delays::PHONE.latency + Duration::from_millis(200)), 22);
    assert_eq!(delay(Duration::from_secs(9)), 62);
}

#[test]
fn only_a_lasting_change_of_the_queue_settles() {
    let mut avg = 4.0;
    let mut waiting = settle(4, &mut avg, 0);
    assert_eq!(waiting, 4, "one late frame");
    for _ in 0..500 {
        waiting = settle(waiting, &mut avg, 2);
    }
    assert_eq!(waiting, 2);
    for _ in 0..500 {
        waiting = settle(waiting, &mut avg, 4);
    }
    assert_eq!(waiting, 4);
}
