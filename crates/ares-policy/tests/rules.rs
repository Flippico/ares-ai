use ares_policy::{
    Active, Choice, Commands, Decision, InvalidName, Rule, Rules, Target, TargetKind, expand,
    is_inside, shorten,
};
use serde_json::json;

fn rule(kind: TargetKind, name: &str, choice: Choice) -> Active {
    let is_path = kind == TargetKind::Path;
    Active {
        rule: Rule {
            target: Target::new(kind, name),
            choice,
            built_in: false,
        },
        folders: is_path.then(|| name.to_owned()).into_iter().collect(),
        writes_only: false,
    }
}

fn command(name: &str, choice: Choice) -> Active {
    rule(TargetKind::Command, name, choice)
}

fn folder(name: &str, choice: Choice) -> Active {
    rule(TargetKind::Path, name, choice)
}

fn tool(name: &str, choice: Choice) -> Active {
    rule(TargetKind::Tool, name, choice)
}

fn choice(decision: Option<Decision>) -> Option<Choice> {
    decision.map(|decision| decision.choice)
}

fn run(rules: &Rules, text: &str) -> Option<Choice> {
    choice(rules.command("Bash", &Commands::read(text)))
}

#[test]
fn says_nothing_without_a_rule() {
    let rules = Rules::default();
    assert_eq!(rules.tool("Read"), None);
    assert_eq!(rules.skill(&["deploy"]), None);
    assert_eq!(rules.service("mcp__a__b", "a", || true), None);
    assert_eq!(rules.files("Read", &["/a".to_owned()], true), None);
    assert_eq!(run(&rules, "$X; curl y"), None);
}

#[test]
fn finds_a_program_in_every_spelling() {
    let rules = Rules::new(vec![command("curl", Choice::Block)]);
    for text in [
        "true && curl x",
        "$(curl x)",
        "/usr/bin/curl x",
        "CURL x",
        "sudo env A=1 curl x",
        "$UNKNOWN x",
    ] {
        assert_eq!(run(&rules, text), Some(Choice::Block), "{text}");
    }
    assert_eq!(run(&rules, "echo curl"), None);
}

#[test]
fn a_program_wins_over_all_commands() {
    let bash = tool("Bash", Choice::Block);
    let curl = command("curl", Choice::Ask);
    let rules = Rules::new(vec![bash, curl]);
    assert_eq!(run(&rules, "curl x"), Some(Choice::Ask));
    assert_eq!(run(&rules, "curl x | ls"), Some(Choice::Block));
    assert_eq!(run(&rules, "A=1"), Some(Choice::Block));
    let commands = Commands::read("ls");
    let decision = rules.command("Monitor", &commands).unwrap();
    assert_eq!(decision.target, Target::new(TargetKind::Tool, "Bash"));
}

#[test]
fn an_unreadable_command_gets_the_strictest_command_rule() {
    let ls = command("ls", Choice::Ask);
    let ssh = command("ssh", Choice::Block);
    let rules = Rules::new(vec![ls, ssh]);
    let commands = Commands::read("ls | sh");
    let decision = rules.command("Bash", &commands).unwrap();
    assert_eq!(decision.choice, Choice::Block);
    assert_eq!(decision.target.name, "ssh");
    assert!(decision.unclear);
    let only_tool = Rules::new(vec![tool("Bash", Choice::Ask)]);
    assert_eq!(run(&only_tool, "$X"), Some(Choice::Ask));
}

#[test]
fn matches_a_subcommand_after_options() {
    let rules = Rules::new(vec![
        command("git", Choice::Ask),
        command("git push", Choice::Block),
    ]);
    for text in [
        "git push",
        "git -C /a push origin",
        "git --no-pager -c a=b push",
        "git $ACTION",
    ] {
        assert_eq!(run(&rules, text), Some(Choice::Block), "{text}");
    }
    for text in ["git status", "git commit -m push", "git -C $DIR status"] {
        assert_eq!(run(&rules, text), Some(Choice::Ask), "{text}");
    }
}

#[test]
fn the_closest_folder_decides_except_for_files_protected_everywhere() {
    let rules = Rules::new(vec![
        folder("/home/.ssh", Choice::Block),
        folder("/home/.ssh/public", Choice::Ask),
        folder("**/public/a", Choice::Block),
    ]);
    let read = |path: &str| choice(rules.files("Read", &[path.to_owned()], false));
    assert_eq!(read("/home/.SSH/id"), Some(Choice::Block));
    assert_eq!(read("/home/.ssh/public/b"), Some(Choice::Ask));
    assert_eq!(read("/home/.ssh/public/a"), Some(Choice::Block));
    assert_eq!(read("/x/public/a"), Some(Choice::Block));
    assert_eq!(read("/home/.sshd"), None);
    let both = ["/tmp/link".to_owned(), "/home/.ssh/id".to_owned()];
    let linked = rules.files("Read", &both, false);
    assert_eq!(choice(linked), Some(Choice::Block));
}

#[test]
fn a_folder_never_loosens_a_blocked_tool() {
    let read = tool("Read", Choice::Block);
    let keys = folder("/keys", Choice::Ask);
    let rules = Rules::new(vec![read, keys]);
    let paths = ["/keys/a".to_owned()];
    let read = rules.files("Read", &paths, false);
    assert_eq!(choice(read), Some(Choice::Block));
    let edit = rules.files("Edit", &paths, true);
    assert_eq!(choice(edit), Some(Choice::Ask));
}

#[test]
fn some_folders_are_only_protected_from_changes() {
    let mut settings = folder("/settings", Choice::Ask);
    settings.writes_only = true;
    let rules = Rules::new(vec![settings]);
    let paths = ["/settings/a".to_owned()];
    assert_eq!(rules.files("Read", &paths, false), None);
    assert!(rules.files("Write", &paths, true).is_some());
}

#[test]
fn one_tool_wins_over_its_service() {
    let rules = Rules::new(vec![
        rule(TargetKind::NewServer, "", Choice::Ask),
        rule(TargetKind::Server, "Slack", Choice::Block),
        tool("mcp__slack__read", Choice::Ask),
    ]);
    let call = |tool: &str, server: &str, is_new: bool| {
        let decision = rules.service(tool, server, || is_new);
        decision.map(|decision| (decision.choice, decision.target.kind))
    };
    let read = call("mcp__slack__read", "slack", false);
    assert_eq!(read, Some((Choice::Ask, TargetKind::Tool)));
    let send = call("mcp__slack__send", "slack", true);
    assert_eq!(send, Some((Choice::Block, TargetKind::Server)));
    let new = call("mcp__db__query", "db", true);
    assert_eq!(new, Some((Choice::Ask, TargetKind::NewServer)));
    assert_eq!(call("mcp__db__query", "db", false), None);
}

#[test]
fn one_skill_wins_over_all_skills() {
    let rules = Rules::new(vec![
        rule(TargetKind::Skill, "tools:lint", Choice::Allow),
        rule(TargetKind::Skill, "tools:deploy", Choice::Ask),
        tool("Skill", Choice::Block),
    ]);
    assert_eq!(rules.skill(&["tools:lint"]), None);
    assert_eq!(choice(rules.skill(&["tools:deploy"])), Some(Choice::Ask));
    assert_eq!(choice(rules.skill(&["tools:other"])), Some(Choice::Block));
    assert_eq!(rules.typed_skill(&["other"]), None);
    let both = rules.skill(&["tools:lint", "tools:deploy"]);
    assert_eq!(choice(both), Some(Choice::Ask));
}

#[test]
fn an_allowed_tool_wins_over_its_blocked_service() {
    let rules = Rules::new(vec![
        rule(TargetKind::NewServer, "", Choice::Block),
        rule(TargetKind::Server, "slack", Choice::Block),
        rule(TargetKind::Server, "db", Choice::Allow),
        tool("mcp__slack__read", Choice::Allow),
        tool("mcp__mail__read", Choice::Allow),
    ]);
    let call = |tool: &str, server: &str| choice(rules.service(tool, server, || true));
    assert_eq!(call("mcp__slack__read", "slack"), None);
    assert_eq!(call("mcp__slack__send", "slack"), Some(Choice::Block));
    assert_eq!(call("mcp__db__query", "db"), None);
    assert_eq!(call("mcp__mail__read", "mail"), None);
    assert_eq!(call("mcp__mail__send", "mail"), Some(Choice::Block));
}

#[test]
fn an_allowed_program_wins_only_for_itself() {
    let rules = Rules::new(vec![
        tool("Bash", Choice::Block),
        command("git", Choice::Allow),
        command("git push", Choice::Ask),
    ]);
    assert_eq!(run(&rules, "git status"), None);
    assert_eq!(run(&rules, "git status && git push"), Some(Choice::Ask));
    assert_eq!(run(&rules, "git status && ls"), Some(Choice::Block));
    assert_eq!(run(&rules, "sudo git status"), Some(Choice::Block));
    assert_eq!(run(&rules, "git $(ls)"), Some(Choice::Block));
    assert_eq!(run(&rules, "git status; $X"), Some(Choice::Block));
}

#[test]
fn every_shell_tool_follows_the_rule_for_commands() {
    let bash = tool("Bash", Choice::Block);
    let monitor = tool("Monitor", Choice::Ask);
    let rules = Rules::new(vec![bash, monitor]);
    let commands = Commands::read("ls");
    let call = |tool: &str| choice(rules.command(tool, &commands));
    assert_eq!(call("Bash"), Some(Choice::Block));
    assert_eq!(call("PowerShell"), Some(Choice::Block));
    assert_eq!(call("Monitor"), Some(Choice::Ask));
}

#[test]
fn an_allowed_folder_wins_over_the_folder_around_it() {
    let rules = Rules::new(vec![
        folder("/keys", Choice::Block),
        folder("/keys/public", Choice::Allow),
        tool("Write", Choice::Ask),
    ]);
    let paths = ["/keys/public/a".to_owned()];
    assert_eq!(rules.files("Read", &paths, false), None);
    let write = rules.files("Write", &paths, true);
    assert_eq!(choice(write), Some(Choice::Ask));
}

#[test]
fn an_allowed_folder_does_not_open_a_file_that_is_protected_everywhere() {
    let rules = Rules::new(vec![
        folder("**/.claude/settings.json", Choice::Ask),
        folder("/work", Choice::Allow),
        folder("/blocked", Choice::Block),
        folder("/home/.claude/settings.json", Choice::Allow),
    ]);
    let write = |folder: &str| {
        let path = format!("{folder}/.claude/settings.json");
        choice(rules.files("Write", &[path], true))
    };
    assert_eq!(write("/work"), Some(Choice::Ask));
    assert_eq!(write("/blocked"), Some(Choice::Block));
    assert_eq!(write("/home"), None);
}

#[test]
fn compares_paths_like_a_mac() {
    assert!(is_inside("/Users/Me/.SSH", "/users/me/.ssh/"));
    let on_data_volume = "/System/Volumes/Data/Users/me/.ssh/id";
    assert!(is_inside(on_data_volume, "/Users/me/.ssh"));
    assert!(is_inside("/a", "/"));
    assert!(!is_inside("/users/me/.sshd", "/users/me/.ssh"));
}

#[test]
fn shows_the_home_folder_as_a_tilde() {
    assert_eq!(shorten("/Users/me//.ssh/", "/Users/me"), "~/.ssh");
    assert_eq!(shorten("/Users/me", "/Users/me"), "~");
    assert_eq!(shorten("/Users/mel", "/Users/me"), "/Users/mel");
    assert_eq!(shorten("~/.ssh/", "/Users/me"), "~/.ssh");
    assert_eq!(expand("~/.ssh", "/Users/me"), "/Users/me/.ssh");
    assert_eq!(expand("~other", "/Users/me"), "~other");
}

#[test]
fn rejects_names_that_cannot_match() {
    for (kind, name, expected) in [
        (TargetKind::Command, "", InvalidName::Empty),
        (TargetKind::Command, "/usr/bin/curl", InvalidName::Command),
        (TargetKind::Command, "git --force", InvalidName::Command),
        (TargetKind::Command, "curl; ls", InvalidName::Command),
        (TargetKind::Path, ".ssh", InvalidName::Path),
        (TargetKind::Path, "~/a/../b", InvalidName::Path),
        (TargetKind::Tool, "a b", InvalidName::Characters),
        (TargetKind::Skill, "tools:*", InvalidName::Characters),
        (TargetKind::Server, "a\nb", InvalidName::Characters),
        (TargetKind::NewServer, "a", InvalidName::NotEmpty),
    ] {
        assert_eq!(Target::new(kind, name).check(), Err(expected), "{name}");
    }
    for (kind, name) in [
        (TargetKind::Command, "git push"),
        (TargetKind::Path, "~/.ssh"),
        (TargetKind::Server, "claude.ai Slack"),
        (TargetKind::Skill, "tools:lint"),
        (TargetKind::NewServer, ""),
    ] {
        assert_eq!(Target::new(kind, name).check(), Ok(()), "{name}");
    }
}

#[test]
fn serialises_for_the_frontend() {
    let rule = rule(TargetKind::NewServer, "", Choice::Ask).rule;
    let target = json!({ "kind": "new-server", "name": "" });
    let expected = json!({ "target": target, "choice": "ask", "builtIn": false });
    assert_eq!(serde_json::to_value(rule).unwrap(), expected);
}

#[test]
fn the_unicode_form_of_a_path_does_not_matter() {
    // "Księgowość ó" with one code point for each letter, and with marks of their own.
    let one = "Ksi\u{119}gowo\u{15b}\u{107} \u{f3}";
    let parts = "Ksie\u{328}gowos\u{301}c\u{301} o\u{301}";
    for (rule, path) in [(one, parts), (parts, one)] {
        let folder = format!("/Users/me/{rule}");
        assert!(is_inside(&format!("/Users/me/{path}/a.txt"), &folder));
        assert!(is_inside(
            &format!("/x/{path}/a.txt"),
            &format!("**/{rule}/a.txt")
        ));
        let home = format!("/Users/{rule}");
        assert_eq!(shorten(&format!("/Users/{path}/a"), &home), "~/a");
        assert_eq!(shorten(&format!("/Users/{path}"), &home), "~");
        assert!(Target::new(TargetKind::Path, rule).is_same(&Target::new(TargetKind::Path, path)));
    }
}
