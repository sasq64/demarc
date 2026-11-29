use super::*;

fn round_trip(op: Op) {
    let request = Request { id: 7, op };
    let line = to_line(&request);
    assert_eq!(line.matches('\n').count(), 1);
    assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), request);
}

#[test]
fn requests_round_trip_on_one_line() {
    round_trip(Op::PressKey {
        key: "KeyA".into(),
        frames: 2,
    });
    round_trip(Op::Screenshot {
        path: "a\nb.png".into(),
    });
    round_trip(Op::Quit);
}

#[test]
fn responses_round_trip() {
    for result in [Ok(()), Err("no such\nkey".to_string())] {
        let response = Response { id: 1, result };
        let line = to_line(&response);
        assert_eq!(serde_json::from_str::<Response>(&line).unwrap(), response);
    }
}
