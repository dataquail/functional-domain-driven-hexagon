use std::collections::BTreeMap;

use regex::Regex;

pub type Captures = BTreeMap<String, String>;

/// A glob over separator-delimited paths: `*` is part of one segment, `**` any number of
/// segments (`a/**` matches `a` itself), `{name}` captures one segment (or part of one), and
/// `\*` is a literal `*` segment, which is how a glob import (`use x::*`) is named.
#[derive(Debug, Clone)]
pub struct Pattern {
    regex: Regex,
    literal_segments: usize,
}

impl Pattern {
    pub fn path(raw: &str) -> Result<Self, String> {
        Self::compile(raw, "/")
    }

    pub fn rust_path(raw: &str) -> Result<Self, String> {
        Self::compile(raw, "::")
    }

    fn compile(raw: &str, separator: &str) -> Result<Self, String> {
        let segments: Vec<&str> = raw.split(separator).collect();
        let escaped_separator = regex::escape(separator);
        let mut source = String::from("^");
        let mut names: Vec<String> = Vec::new();
        let mut literal_segments = 0;
        let mut suppress_separator = false;
        let last = segments.len().saturating_sub(1);
        for (index, segment) in segments.iter().enumerate() {
            if *segment == "**" {
                match (index == 0, index == last) {
                    (true, true) => source.push_str(".*"),
                    (false, true) => source.push_str(&format!("(?:{escaped_separator}.*)?")),
                    (true, false) => source.push_str(&format!("(?:.+?{escaped_separator})?")),
                    (false, false) => {
                        source.push_str(&format!("{escaped_separator}(?:.+?{escaped_separator})?"))
                    }
                }
                suppress_separator = index != last;
                continue;
            }
            if index > 0 && !suppress_separator {
                source.push_str(&escaped_separator);
            }
            suppress_separator = false;
            if segment.is_empty() {
                return Err(format!("pattern `{raw}` has an empty segment"));
            }
            let literal = !segment.contains(['*', '{', '?']);
            if literal {
                literal_segments += 1;
            }
            source.push_str(&segment_regex(segment, separator, &mut names, raw)?);
        }
        source.push('$');
        let regex = Regex::new(&source).map_err(|error| format!("pattern `{raw}`: {error}"))?;
        Ok(Self {
            regex,
            literal_segments,
        })
    }

    /// How specific the pattern is: a folder pattern with more literal segments beats a capture.
    pub fn specificity(&self) -> usize {
        self.literal_segments
    }

    pub fn captures(&self, subject: &str) -> Option<Captures> {
        let found = self.regex.captures(subject)?;
        let mut captures = Captures::new();
        for name in self.regex.capture_names().flatten() {
            if let Some(value) = found.name(name) {
                captures.insert(name.to_owned(), value.as_str().to_owned());
            }
        }
        Some(captures)
    }

    pub fn is_match(&self, subject: &str) -> bool {
        self.regex.is_match(subject)
    }
}

fn segment_regex(
    segment: &str,
    separator: &str,
    names: &mut Vec<String>,
    raw: &str,
) -> Result<String, String> {
    let not_separator = if separator == "/" { "[^/]" } else { "[^:]" };
    if segment == "\\*" {
        return Ok(regex::escape("*"));
    }
    let mut out = String::new();
    let mut chars = segment.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '*' => out.push_str(&format!("{not_separator}*")),
            '?' => out.push_str(not_separator),
            '{' => {
                let mut name = String::new();
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                    name.push(next);
                }
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(format!(
                        "pattern `{raw}` has a malformed capture `{{{name}}}`"
                    ));
                }
                if names.contains(&name) {
                    return Err(format!("pattern `{raw}` captures `{{{name}}}` twice"));
                }
                names.push(name.clone());
                out.push_str(&format!("(?P<{name}>{not_separator}+)"));
            }
            other => out.push_str(&regex::escape(&other.to_string())),
        }
    }
    Ok(out)
}

/// Substitutes `{name}` (and `{name|pascal}`) from captures into a template.
pub fn render(template: &str, captures: &Captures) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = template.chars();
    while let Some(character) = chars.next() {
        if character != '{' {
            out.push(character);
            continue;
        }
        let mut inner = String::new();
        for next in chars.by_ref() {
            if next == '}' {
                break;
            }
            inner.push(next);
        }
        let (name, filter) = match inner.split_once('|') {
            Some((name, filter)) => (name, Some(filter)),
            None => (inner.as_str(), None),
        };
        let Some(value) = captures.get(name) else {
            return Err(format!(
                "template `{template}` names `{{{name}}}`, which its selector does not capture"
            ));
        };
        match filter {
            None => out.push_str(value),
            Some("pascal") => out.push_str(&pascal_case(value)),
            Some(other) => {
                return Err(format!(
                    "template `{template}` has unknown filter `{other}`"
                ));
            }
        }
    }
    Ok(out)
}

pub fn pascal_case(snake: &str) -> String {
    snake
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

pub fn is_snake_case(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.contains("__")
        && !name.ends_with('_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn a_capture_binds_one_segment() {
        let pattern = Pattern::path("crates/modules/{module}/domain").unwrap();
        let captures = pattern.captures("crates/modules/todos/domain").unwrap();
        assert_eq!(captures.get("module").map(String::as_str), Some("todos"));
        assert!(pattern.captures("crates/modules/a/b/domain").is_none());
    }

    #[test]
    fn a_capture_may_be_part_of_a_segment() {
        let pattern = Pattern::path("x/{base}_repository.rs").unwrap();
        let captures = pattern.captures("x/todo_repository.rs").unwrap();
        assert_eq!(captures.get("base").map(String::as_str), Some("todo"));
    }

    #[test]
    fn double_star_matches_zero_or_more_segments() {
        let pattern = Pattern::path("a/**/z.rs").unwrap();
        assert!(pattern.is_match("a/z.rs"));
        assert!(pattern.is_match("a/b/c/z.rs"));
        assert!(!pattern.is_match("b/z.rs"));
        let trailing = Pattern::path("a/**").unwrap();
        assert!(trailing.is_match("a"));
        assert!(trailing.is_match("a/b/c"));
        assert!(!trailing.is_match("ab"));
        let leading = Pattern::path("**/z_test.rs").unwrap();
        assert!(leading.is_match("z_test.rs"));
        assert!(leading.is_match("a/b/z_test.rs"));
    }

    #[test]
    fn single_star_stays_inside_a_segment() {
        let pattern = Pattern::path("a/*_util.rs").unwrap();
        assert!(pattern.is_match("a/cookie_util.rs"));
        assert!(!pattern.is_match("a/b/cookie_util.rs"));
    }

    #[test]
    fn rust_paths_use_double_colons() {
        let pattern = Pattern::rust_path("todos_domain::*::id::**").unwrap();
        assert!(pattern.is_match("todos_domain::todo::id::TodoId"));
        assert!(pattern.is_match("todos_domain::todo::id"));
        assert!(!pattern.is_match("todos_domain::todo::root_ops"));
        let any = Pattern::rust_path("todos_domain::**").unwrap();
        assert!(any.is_match("todos_domain"));
        assert!(any.is_match("todos_domain::todo::root_ops::create"));
        assert!(!any.is_match("todos_domain_extra::x"));
    }

    #[test]
    fn an_escaped_star_names_a_glob_import() {
        let pattern = Pattern::rust_path("cqrs::**::\\*").unwrap();
        assert!(pattern.is_match("cqrs::*"));
        assert!(pattern.is_match("cqrs::testing::*"));
        assert!(!pattern.is_match("cqrs::Command"));
    }

    #[test]
    fn literal_segments_rank_patterns() {
        let literal = Pattern::path("a/b/ports").unwrap();
        let capture = Pattern::path("a/b/{subdomain}").unwrap();
        assert!(literal.specificity() > capture.specificity());
    }

    #[test]
    fn duplicate_captures_are_refused() {
        assert!(Pattern::path("{a}/{a}").is_err());
    }

    #[test]
    fn render_substitutes_and_pascal_cases() {
        let mut captures = Captures::new();
        captures.insert("subdomain".into(), "api_token".into());
        assert_eq!(
            render("{subdomain|pascal}Root", &captures).unwrap(),
            "ApiTokenRoot"
        );
        assert!(render("{missing}", &captures).is_err());
    }

    #[test]
    fn snake_case_is_lower_with_single_underscores() {
        assert!(is_snake_case("create_todo"));
        assert!(is_snake_case("v2"));
        assert!(!is_snake_case("createTodo"));
        assert!(!is_snake_case("create-todo"));
        assert!(!is_snake_case("_x"));
        assert!(!is_snake_case("a__b"));
    }
}
