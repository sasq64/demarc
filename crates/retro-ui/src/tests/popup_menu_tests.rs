use super::*;
use crate::tests::Harness;

fn opened(h: &mut Harness) -> PopupMenu {
    let mut menu = PopupMenu::default();
    menu.open(egui::pos2(100.0, 100.0), vec!["A".into(), "B".into()]);
    h.frame(vec![], |ctx| menu.show(ctx));
    h.frame(vec![], |ctx| menu.show(ctx));
    menu
}

#[test]
fn a_click_reports_its_row_and_closes() {
    let mut h = Harness::new();
    for (i, row) in ["A", "B"].into_iter().enumerate() {
        let mut menu = opened(&mut h);
        let clicks = h.click_text(row, |ctx| menu.show(ctx));
        assert!(clicks.contains(&Some(i)) && !menu.is_open());
    }
}

#[test]
fn a_click_outside_closes() {
    let mut h = Harness::new();
    let mut menu = opened(&mut h);
    let clicks = h.click(egui::pos2(5.0, 5.0), |ctx| menu.show(ctx));
    assert!(clicks.iter().all(Option::is_none) && !menu.is_open());
}
