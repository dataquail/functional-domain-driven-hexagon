use super::root_ops::create;
use super::id::TodoId;

#[test]
fn an_empty_title_is_refused() {
    assert!(create(TodoId(1), String::new()).is_err());
}
