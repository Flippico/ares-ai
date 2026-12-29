//! Asks macOS about programs that run.

use std::process::Command;

/// What `ps` says about these programs, or nothing when it can't be asked.
pub fn about(options: &[&str], ids: &[u32]) -> String {
    if ids.is_empty() {
        return String::new();
    }
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    let mut command = Command::new("/bin/ps");
    command.args(options).args(["-p", &ids.join(",")]);
    let output = command.output().map(|output| output.stdout);
    String::from_utf8_lossy(&output.unwrap_or_default()).into_owned()
}
