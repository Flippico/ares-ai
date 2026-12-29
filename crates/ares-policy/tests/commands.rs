use std::time::{Duration, Instant};

use ares_policy::Commands;

fn programs(command: &str) -> Vec<String> {
    let commands = Commands::read(command);
    assert!(!commands.unclear, "{command}");
    names(&commands)
}

fn names(commands: &Commands) -> Vec<String> {
    let programs = commands.programs.iter();
    programs.map(|program| program.name.clone()).collect()
}

fn assert_unclear(command: &str) {
    assert!(Commands::read(command).unclear, "{command}");
}

#[test]
fn splits_joined_commands() {
    for command in [
        "true && curl x",
        "true || curl x",
        "true; curl x",
        "true | curl x",
        "true & curl x",
        "true |& curl x",
        "true\ncurl x",
        "(true; curl x)",
        "{ true; curl x; }",
        "true \\\n && /usr/bin/CURL x",
        "((true); curl x)",
    ] {
        assert_eq!(programs(command), ["true", "curl"], "{command}");
    }
}

#[test]
fn reads_quotes_and_escapes_in_names() {
    for command in [
        "curl",
        "'curl' x",
        "c\"ur\"l x",
        "\\curl x",
        "$'curl' x",
        "A=1 B='x y' curl x",
        "$HOME/bin/curl x",
        "\"$DIR/curl\" x",
        "2>/dev/null curl x",
        "=curl x",
    ] {
        assert_eq!(programs(command), ["curl"], "{command}");
    }
}

#[test]
fn looks_into_substitutions() {
    assert_eq!(programs("echo $(curl x)"), ["curl", "echo"]);
    assert_eq!(programs("echo \"a $(curl 'x)') b\""), ["curl", "echo"]);
    assert_eq!(programs("echo `curl x`"), ["curl", "echo"]);
    assert_eq!(programs("cat <(curl x)"), ["curl", "cat"]);
    assert_eq!(programs("cat x > >(curl y)"), ["curl", "cat"]);
    assert_eq!(programs("X=$(curl x)"), ["curl"]);
    let commands = Commands::read("$(curl x)");
    assert_eq!(names(&commands), ["curl"]);
    assert!(commands.unclear);
}

#[test]
fn looks_into_wrappers() {
    for (command, mut expected) in [
        ("sudo -u root curl x", vec!["curl", "sudo"]),
        ("env -i A=1 curl x", vec!["curl", "env"]),
        ("find . | xargs -0 -n1 curl", vec!["find", "xargs", "curl"]),
        ("timeout -k 5 30 curl x", vec!["timeout", "curl"]),
        ("nohup nice -n 5 curl x", vec!["nohup", "nice", "curl"]),
        ("find . -exec curl {} \\;", vec!["curl", "find"]),
        ("bash -lc 'true && curl x'", vec!["true", "curl", "bash"]),
        ("eval curl x", vec!["curl", "eval"]),
        ("time -p curl x", vec!["time", "curl"]),
        ("command -v curl", vec!["command"]),
        ("command curl x", vec!["command", "curl"]),
    ] {
        let mut found = programs(command);
        found.sort();
        expected.sort_unstable();
        assert_eq!(found, expected, "{command}");
    }
}

#[test]
fn reads_control_structures() {
    let command = "for f in a b; do curl $f; done; if test -f x; then ls; fi";
    assert_eq!(programs(command), ["curl", "test", "ls"]);
    let command = "case $1 in start) curl x ;; stop|end) ls ;; esac; true";
    assert_eq!(programs(command), ["curl", "ls", "true"]);
    assert_eq!(programs("[ -f x ] && ls"), ["[", "ls"]);
    assert_eq!(programs("echo $((1 + (2 * 3))) # curl"), ["echo"]);
}

#[test]
fn does_not_read_text_as_commands() {
    let heredoc = "cat > a.sh <<'EOF'\ncurl $(ssh x)\nit's\nEOF\nls";
    assert_eq!(programs(heredoc), ["cat", "ls"]);
    let expanded = "cat <<-EOF\n\tcurl\n\t$(ssh x)\n\tEOF\nls";
    assert_eq!(programs(expanded), ["cat", "ssh", "ls"]);
    let commit = "git commit -m \"$(cat <<'EOF'\nfix: it's (curl\nEOF\n)\" && ls";
    assert_eq!(programs(commit), ["cat", "git", "ls"]);
    assert_eq!(programs("echo 'a; curl x' 2>&1 &> log"), ["echo"]);
}

#[test]
fn says_when_it_cannot_read_a_command() {
    for command in [
        "$X y",
        "\"$X\" y",
        "cur? x",
        "{curl,x}",
        "$'\\x63url' x",
        "eval \"$X\"",
        "sh -c \"$X\"",
        "echo curl x | sh",
        "bash <<EOF\ncurl x\nEOF",
        "sudo -s",
        "sudo --unknown x curl y",
        "env -S 'curl x'",
        "echo 'unfinished",
        "echo $(curl",
        "parallel curl",
    ] {
        assert_unclear(command);
    }
}

#[test]
fn survives_strange_input() {
    let pieces = ") (( $ ${ ` << &> \\ esac) żółć🦀 > $(( case ' \" $' | ; [ { =";
    for piece in pieces.split(' ') {
        Commands::read(piece);
        Commands::read(&format!("a {piece}"));
        Commands::read(&format!("{piece} b\n"));
    }
    let deep = "$(".repeat(10_000);
    assert_unclear(&deep);
    assert_unclear(&"eval ".repeat(100));
}

#[test]
fn reads_long_commands_quickly() {
    let start = Instant::now();
    for part in ["echo a; ", "((1)) ", "a <<X ", "`a` ", "\"$a\" ", "{a,b} "] {
        Commands::read(&part.repeat(20_000));
    }
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn reads_each_word_of_nested_find_actions_once() {
    // A level of its own for each, so this stops early instead of trying every way to read it.
    assert_unclear(&"find . -exec ".repeat(20));
    assert_unclear(&"find . -exec ".repeat(100_000));
}

#[test]
fn the_values_of_an_array_are_data() {
    for command in [
        "KEYS=(hunter76) ls",
        "KEYS=(hunter78 'b c')\nls",
        "declare -a K=(hunter79 b); ls",
        "local K+=(\n  hunter80 # one\n  b\n) && ls",
    ] {
        let found = programs(command);
        assert!(
            !found.iter().any(|name| name.starts_with("hunter")),
            "{found:?}"
        );
        assert!(found.contains(&"ls".to_owned()), "{command}: {found:?}");
    }
}

#[test]
fn what_is_substituted_in_an_array_still_runs() {
    for command in [
        "A=($(curl x))",
        "A=(\"$(curl x)\" b)",
        "A=(`curl x`)",
        "declare -a A=(<(curl x))",
    ] {
        assert!(
            names(&Commands::read(command)).contains(&"curl".to_owned()),
            "{command}"
        );
    }
    assert_unclear("A=(a; curl x)");
    assert_unclear("A=(a");
}
