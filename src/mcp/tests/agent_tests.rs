use super::*;

#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);

impl Write for Out {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Rig {
    agent: Agent,
    /// Dropping this is the bridge going away.
    sender: Option<Sender<Request>>,
    out: Out,
}

impl Rig {
    fn new(ops: impl IntoIterator<Item = Op>) -> Self {
        let (sender, requests) = channel();
        for (id, op) in (1..).zip(ops) {
            sender.send(Request { id, op }).unwrap();
        }
        let out = Out::default();
        Self {
            agent: Agent::new(requests, Replies::new(out.clone())),
            sender: Some(sender),
            out,
        }
    }

    /// One frame: the actions it applied, and the responses it sent.
    fn frame(&mut self) -> (Vec<String>, Vec<Response>) {
        let mut actions = vec![];
        self.agent.update(|id, action| {
            actions.push(match action {
                Action::KeyDown(k) => format!("down {k:?}"),
                Action::KeyUp(k) => format!("up {k:?}"),
                Action::Cmd(c) => format!("cmd {c:?}"),
                Action::Screenshot(p) => format!("shot {id} {}", p.display()),
                Action::LoadDemo(demo) => return Err(format!("no demo with id {demo}")),
                Action::Quit => "quit".into(),
                _ => unreachable!("the agent only sends the actions above"),
            });
            Ok(())
        });
        let data = std::mem::take(&mut *self.out.0.lock().unwrap());
        let replies = String::from_utf8(data)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        (actions, replies)
    }
}

fn ok(id: u64) -> Vec<Response> {
    vec![Response { id, result: Ok(()) }]
}

#[test]
fn wait_frames_answers_after_n_frames_and_holds_back_the_next_request() {
    let cmd = Op::SendCmd {
        cmd: "Reset".into(),
    };
    let mut rig = Rig::new([Op::WaitFrames { n: 3 }, cmd]);
    for _ in 0..3 {
        assert_eq!(rig.frame(), (vec![], vec![]));
    }
    assert_eq!(rig.frame(), (vec![], ok(1)));
    assert_eq!(rig.frame(), (vec!["cmd Reset".into()], ok(2)));
}

#[test]
fn press_key_answers_once_the_key_is_released() {
    let mut rig = Rig::new([Op::PressKey {
        key: "Enter".into(),
        frames: 2,
    }]);
    assert_eq!(rig.frame(), (vec!["down Enter".into()], vec![]));
    assert_eq!(rig.frame(), (vec![], vec![]));
    assert_eq!(rig.frame(), (vec!["up Enter".into()], ok(1)));
}

#[test]
fn a_screenshot_is_left_for_its_observer_to_answer() {
    let mut rig = Rig::new([Op::Screenshot {
        path: "out.png".into(),
    }]);
    assert_eq!(rig.frame(), (vec!["shot 1 out.png".into()], vec![]));
}

#[test]
fn failures_are_answered_with_their_reason() {
    let mut rig = Rig::new([
        Op::KeyDown {
            key: "Nonsense".into(),
        },
        Op::SendCmd {
            cmd: "Nonsense".into(),
        },
        Op::LoadDemo { id: "12".into() },
    ]);
    for expected in ["KeyA", "NextFile", "no demo with id 12"] {
        let (actions, replies) = rig.frame();
        assert!(actions.is_empty());
        let error = replies[0].result.clone().unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn losing_the_bridge_quits_even_in_the_middle_of_a_wait() {
    let mut rig = Rig::new([Op::WaitFrames { n: 100 }]);
    rig.frame();
    rig.sender = None;
    assert_eq!(rig.frame().0, ["quit"]);
}
