/// A quoted identifier; dots separate qualifiers, so `user.users` becomes `"user"."users"`.
pub fn identifier(name: &str) -> String {
    name.split('.')
        .map(|part| format!("\"{}\"", part.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(".")
}
