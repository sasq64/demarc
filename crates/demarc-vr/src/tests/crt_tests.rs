use super::*;

#[test]
fn a_stretched_picture_is_cropped_or_gets_borders() {
    let win = (3072.0, 2304.0);
    let fits = (0.0, 0.0, 3072.0, 2304.0);
    assert_eq!(stretched(win, fits, 272.0, (1.0, 1.0)), fits);
    let (rect, crop) = clip_rect(win, stretched(win, fits, 272.0, (1.2, 1.36)), 0.0);
    assert_eq!(rect, fits);
    assert!((crop[2] - 1.0 / 1.2).abs() < 1e-3 && (crop[3] - 200.0 / 272.0).abs() < 1e-3);
    assert!((crop[1] - 36.0 / 272.0).abs() < 1e-3);
    let (rect, crop) = clip_rect(win, stretched(win, fits, 272.0, (0.5, 0.8)), 0.0);
    assert_eq!((rect.0, rect.2), (768.0, 1536.0));
    assert!((rect.3 / win.1 - 0.8).abs() < 1e-3);
    assert!(crop.iter().zip([0.0, 0.0, 1.0, 1.0]).all(|(a, b)| (a - b).abs() < 1e-3));
}
