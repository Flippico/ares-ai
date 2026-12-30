use std::io;
use std::process::Command;

use ares_account::MacInfo;
use serde_json::Value;
use tauri::Url;

/// What the service gets to know about this Mac. The computer's own name stays here, because it
/// often holds the name of a person.
pub fn mac() -> MacInfo {
    let version = ask("/usr/bin/sw_vers", &["-productVersion"]);
    MacInfo {
        name: model().unwrap_or_else(|| "Mac".to_owned()),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        os_version: version.unwrap_or_else(|| "unknown".to_owned()),
    }
}

/// Shows an address in the user's browser or mail app.
pub fn open(address: &Url) -> io::Result<()> {
    let status = Command::new("/usr/bin/open")
        .arg(address.as_str())
        .status()?;
    match status.success() {
        true => Ok(()),
        false => Err(io::Error::other("open failed")),
    }
}

/// For example "MacBook Pro".
fn model() -> Option<String> {
    let args = ["-json", "-detailLevel", "mini", "SPHardwareDataType"];
    let text = ask("/usr/sbin/system_profiler", &args)?;
    let report: Value = serde_json::from_str(&text).ok()?;
    let name = report["SPHardwareDataType"][0]["machine_name"].as_str()?;
    let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
    (!name.is_empty()).then_some(name)
}

fn ask(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_model_and_not_the_name() {
        let mac = mac();
        assert!(mac.os_version.starts_with(|c: char| c.is_ascii_digit()));
        assert!(model().is_some_and(|model| model == mac.name));
        let own = ask("/usr/sbin/scutil", &["--get", "ComputerName"]);
        assert_ne!(own, Some(mac.name));
    }
}
