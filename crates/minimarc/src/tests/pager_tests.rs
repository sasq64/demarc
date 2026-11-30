use super::*;

const WIDTH: f32 = 1000.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Drag `dx` in ten steps over `time` from `page`, and let go `hold` later.
fn swipe(page: Page, dx: f32, time: Duration, hold: Duration) -> Pager {
    let mut now = Instant::now();
    let mut pager = Pager::new();
    pager.page = page;
    pager.pos = page.pos();
    pager.grab(now);
    for _ in 0..10 {
        now += time / 10;
        pager.drag(dx / 10.0, WIDTH, now);
    }
    pager.release(now + hold);
    pager.tick(now + hold + SNAP_TIME);
    assert_eq!(pager.pos(), pager.page().pos());
    assert!(!pager.moving());
    pager
}

#[test]
fn a_slow_drag_goes_to_the_nearest_page() {
    let page = |from, dx| swipe(from, dx, ms(800), ms(200)).page();
    assert_eq!(page(Page::Picker, -400.0), Page::Picker);
    assert_eq!(page(Page::Picker, -600.0), Page::Emulator);
    assert_eq!(page(Page::Emulator, 400.0), Page::Emulator);
    assert_eq!(page(Page::Emulator, 600.0), Page::Picker);
}

#[test]
fn a_flick_goes_its_own_way_however_short() {
    let page = |from, dx| swipe(from, dx, ms(60), ms(5)).page();
    assert_eq!(page(Page::Picker, -120.0), Page::Emulator);
    assert_eq!(page(Page::Emulator, 120.0), Page::Picker);
}

#[test]
fn a_drag_stops_at_the_edges() {
    let now = Instant::now();
    let mut pager = Pager::new();
    pager.grab(now);
    pager.drag(500.0, WIDTH, now);
    assert_eq!(pager.pos(), 0.0);
    pager.drag(-5000.0, WIDTH, now);
    assert_eq!(pager.pos(), 1.0);
}

#[test]
fn turning_around_and_grabbing_do_not_jump() {
    let now = Instant::now();
    let mut pager = Pager::new();
    pager.go(Page::Emulator, now);
    let pos = pager.tick(now + ms(60));
    assert!(pos > 0.0 && pos < 1.0);
    pager.go(Page::Picker, now + ms(60));
    assert_eq!(pager.tick(now + ms(60)), pos);
    pager.grab(now + ms(60));
    assert_eq!(pager.tick(now + ms(300)), pos);
    pager.release(now + ms(300));
    assert_eq!(pager.tick(now + ms(600)), pager.page().pos());
}

#[test]
fn going_to_the_page_it_is_heading_for_does_not_restart_it() {
    let now = Instant::now();
    let mut pager = Pager::new();
    pager.go(Page::Emulator, now);
    pager.go(Page::Emulator, now + ms(100));
    assert_eq!(pager.tick(now + SNAP_TIME), 1.0);
}
