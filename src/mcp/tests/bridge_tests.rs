use super::*;

#[test]
fn every_lua_command_has_a_tool() {
    let mut names: Vec<String> = Bridge::tool_router()
        .list_all()
        .into_iter()
        .map(|t| t.name.to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "key_down",
            "key_up",
            "launch",
            "load_demo",
            "press_key",
            "screenshot",
            "send_cmd",
            "stop",
            "wait_frames"
        ]
    );
}

#[test]
fn send_cmd_lists_every_command() {
    let schema = serde_json::to_value(schemars::schema_for!(CmdParams)).unwrap();
    let names = schema["properties"]["cmd"]["enum"].as_array().unwrap();
    assert_eq!(names.len(), Cmd::ALL.len());
    for name in names {
        assert!(Cmd::from_name(name.as_str().unwrap()).is_some());
    }
}

#[test]
fn a_call_without_demarc_is_an_error() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let bridge = Bridge::new("demarc".into()).unwrap();
    let result = runtime.block_on(bridge.request(Op::WaitFrames { n: 1 }, 1));
    assert_eq!(result, Err(NOT_RUNNING.to_string()));
}
