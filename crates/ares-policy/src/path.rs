const DATA_VOLUME: &str = "/system/volumes/data";
const ANYWHERE: &str = "**/";

/// Compares without letter case. A `folder` such as `**/.claude/settings.json` matches that file
/// in every folder.
pub fn is_inside(path: &str, folder: &str) -> bool {
    let path = comparable(path);
    if let Some(end) = folder.strip_prefix(ANYWHERE) {
        return path.ends_with(&format!("/{}", end.to_lowercase()));
    }
    let folder = comparable(folder);
    let rest = path.strip_prefix(folder.trim_end_matches('/'));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub(crate) fn is_everywhere(folder: &str) -> bool {
    folder.starts_with(ANYWHERE)
}

/// Replaces `~` by the home folder.
pub fn expand(name: &str, home: &str) -> String {
    match name.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => name.to_owned(),
    }
}

/// Replaces the home folder by `~`, and drops slashes that change nothing.
pub fn shorten(path: &str, home: &str) -> String {
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    let joined = parts.join("/");
    let path = match path.starts_with('/') {
        true => format!("/{joined}"),
        false => joined,
    };
    let Some((start, rest)) = path.split_at_checked(home.len()) else {
        return path;
    };
    let is_home = start.to_lowercase() == home.to_lowercase();
    if is_home && (rest.is_empty() || rest.starts_with('/')) {
        return format!("~{rest}");
    }
    path
}

/// The start volume of a Mac is also reachable under a second path.
fn comparable(path: &str) -> String {
    let path = path.to_lowercase();
    match path.strip_prefix(DATA_VOLUME) {
        Some(rest) if rest.starts_with('/') => rest.to_owned(),
        _ => path,
    }
}
