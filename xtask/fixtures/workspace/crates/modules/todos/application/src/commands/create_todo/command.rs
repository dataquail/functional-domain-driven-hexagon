pub struct CreateTodoCommand {
    pub title: String,
}

impl cqrs::Message for CreateTodoCommand {}
