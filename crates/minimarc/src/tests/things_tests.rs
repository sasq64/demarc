use super::*;

#[test]
fn an_id_stays_with_its_thing() {
    let mut things: Things<_> = ["a", "b", "c"].into_iter().collect();
    let [a, b, c] = things.ids().collect::<Vec<_>>()[..] else { panic!() };
    assert_eq!(things.remove(b), "b");
    assert_eq!((things[a], things[c], things.get(b)), ("a", "c", None));
    assert_eq!((things.position(c), things.len()), (1, 2));

    // Nor does a new one get that of one that is gone.
    things.remove(c);
    let d = things.new_id();
    things.insert(d, "d");
    assert!(d != b && d != c);
    assert_eq!(things.get(c), None);
    assert_eq!(things.find(|own| *own == "d"), Some(d));
}
