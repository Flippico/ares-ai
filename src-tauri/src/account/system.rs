use std::process::Command;

use ares_account::MacInfo;

/// What the service gets to know about this Mac.
pub fn mac() -> MacInfo {
    let name = ask("/usr/sbin/scutil", &["--get", "ComputerName"]);
    let version = ask("/usr/bin/sw_vers", &["-productVersion"]);
    MacInfo {
        name: plain(&name.unwrap_or_else(|| "Mac".to_owned()), 80),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        os_version: plain(&version.unwrap_or_else(|| "unknown".to_owned()), 40),
    }
}

fn ask(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}

/// The service refuses brackets, control characters and long texts.
fn plain(text: &str, longest: usize) -> String {
    let is_plain = |c: &char| !c.is_control() && !matches!(c, '<' | '>');
    text.chars().filter(is_plain).take(longest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_this_mac() {
        let mac = mac();
        assert!(!mac.name.is_empty() && mac.name.chars().count() <= 80);
        assert!(mac.os_version.starts_with(|c: char| c.is_ascii_digit()));
        assert_eq!(plain("<b>A\u{7}nn's Mac</b>", 8), "bAnn's M");
    }
}
