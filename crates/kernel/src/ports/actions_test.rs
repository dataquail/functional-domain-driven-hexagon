use pretty_assertions::assert_eq;

use crate::ports::Action;

#[test]
fn each_action_displays_as_its_ts_literal() {
    let shown: Vec<String> = Action::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(shown, ["create", "read", "update", "delete"]);
}
