use crate::hidden::is_invisible;

const MAX_NAME_LEN: usize = 100;
const SHELL_TOOLS: [&str; 2] = ["Bash", "PowerShell"];
const EVERYTHING: [&str; 5] = ["", "*", "**", ":*", "*:*"];

/// A field of the settings at the top of a skill, with its place in the file.
pub(crate) struct Field<'t> {
    pub(crate) at: usize,
    pub(crate) key: &'t str,
    pub(crate) value: String,
}

/// The name that the instructions set for the skill, if Claude Code accepts it.
pub fn skill_name(text: &str) -> Option<String> {
    let name = fields(text).into_iter().find(|field| field.key == "name")?;
    let name = unquoted(&name.value);
    let is_bad = |c: char| c.is_control() || is_invisible(c) || matches!(c, '<' | '>');
    let is_valid = !name.is_empty()
        && name.chars().count() <= MAX_NAME_LEN
        && !name.contains(is_bad)
        && !name.contains("  ");
    is_valid.then(|| name.to_owned())
}

/// Reads the top level only. This is not a full YAML parser, but it reads the usual forms.
pub(crate) fn fields(text: &str) -> Vec<Field<'_>> {
    let mut fields: Vec<Field<'_>> = Vec::new();
    let start = text.len() - text.trim_start_matches('\u{FEFF}').len();
    let mut lines = text[start..].split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == "---") else {
        return fields;
    };
    let mut at = start + first.len();
    let mut top_indent = None;
    let mut is_closed = false;
    for line in lines {
        if line.trim_end() == "---" {
            is_closed = true;
            break;
        }
        let content = line.trim_start_matches([' ', '\t']);
        let indent = line.len() - content.len();
        let is_blank = content.trim_end().is_empty() || content.starts_with('#');
        if !is_blank {
            let is_top = indent == *top_indent.get_or_insert(indent);
            match content.split_once(':').filter(|_| is_top) {
                Some((key, value)) if !content.starts_with("- ") => fields.push(Field {
                    at: at + indent,
                    key: unquoted(key),
                    value: value.trim().to_owned(),
                }),
                _ => {
                    if let Some(field) = fields.last_mut() {
                        field.value.push('\n');
                        field.value.push_str(content.trim_end());
                    }
                }
            }
        }
        at += line.len();
    }
    if !is_closed {
        fields.clear();
    }
    fields
}

/// True for tools that let a skill run anything without a question.
pub(crate) fn allows_everything(tools: &str) -> bool {
    let mut depth = 0usize;
    let mut names = tools.split(|c: char| {
        depth += usize::from(c == '(');
        depth = depth.saturating_sub(usize::from(c == ')'));
        depth == 0 && (c.is_whitespace() || matches!(c, ',' | '[' | ']'))
    });
    names.any(|name| {
        let name = unquoted(name.trim_start_matches("- "));
        let (tool, limit) = name.split_once('(').unwrap_or((name, ""));
        let limit = limit.trim_end_matches(')').trim();
        name == "*" || (SHELL_TOOLS.contains(&tool) && EVERYTHING.contains(&limit))
    })
}

fn unquoted(text: &str) -> &str {
    let text = text.trim();
    let text = match text.split_once(" #") {
        Some((value, _)) if !text.starts_with(['"', '\'']) => value.trim_end(),
        _ => text,
    };
    text.trim_matches(['"', '\''])
}
