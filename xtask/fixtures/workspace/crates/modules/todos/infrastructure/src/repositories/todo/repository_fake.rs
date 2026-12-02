use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops;

pub fn seeded() -> bool {
    root_ops::create(TodoId(1), "seed".to_owned()).is_ok()
}
