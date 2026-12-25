use super::*;

fn lines() -> Vec<String> {
    ["Edge of Disgrace", "Booze Design", "C64  Demo  2008"].map(String::from).to_vec()
}

#[test]
fn a_label_has_its_text_and_all_levels() {
    let made = Made::new(Kind::Floppy525, [0; 3], crate::ui::FONT, &lines()).unwrap();
    let (width, height) = made.label.size;
    assert_eq!((width, height), (512, 192));
    let levels = (0..=height.ilog2()).map(|level| (width >> level) * (height >> level) * 4);
    assert_eq!(made.label.pixels.len() as u32, levels.sum::<u32>());
    let top = &made.label.pixels[..(width * height * 4) as usize];
    let dark = top.chunks_exact(4).filter(|p| p[0] < 100).count();
    // Text, and not all of it.
    assert!(dark > 2000 && dark < (width * height / 3) as usize, "{dark}");
    assert!(top.chunks_exact(4).all(|p| p[3] == 255));
}

#[test]
fn a_long_title_stays_on_its_label() {
    let long = vec!["A title that goes on and on, far past what a label has room for".to_owned()];
    let made = Made::new(Kind::Cartridge, [200, 30, 30], crate::ui::FONT, &long).unwrap();
    let (width, height) = made.label.size;
    let dark = |x: u32, y: u32| made.label.pixels[((y * width + x) * 4) as usize] < 100;
    assert!((0..height).all(|y| !dark(width - 1, y)) && (0..width).any(|x| (0..height).any(|y| dark(x, y))));
    assert!(made.color.x > 0.5 && made.color.y < 0.05);
}

#[test]
fn every_kind_has_a_model_with_a_label() {
    for kind in [Kind::Cassette, Kind::Floppy525, Kind::Floppy35, Kind::Cartridge] {
        let made = Made::new(kind, [0; 3], crate::ui::FONT, &lines()).unwrap();
        let object = made.object(1);
        let mesh = super::super::pack::Mesh::new(object).unwrap();
        let label = mesh.label().unwrap();
        assert!(!label.is_empty() && label.end as usize == mesh.indices.len(), "{kind:?}");
        // It lies on the desk, inside its box.
        let size = kind.size();
        let inside = |p: &Vec3| p.y > -1e-3 && p.y < size.y + 1e-3 && p.x.abs() < size.x / 2.0 + 1e-3;
        assert!(mesh.positions.iter().all(inside), "{kind:?}");
        assert!(object.is_made() && object.start().position.y > super::super::scene::DESK);
    }
}
