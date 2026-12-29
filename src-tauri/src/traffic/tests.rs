use super::*;

const OUTPUT: &str = "\
,bytes_in,bytes_out,
claude.10,900,5000,
tcp4 127.0.0.1:50603<->*:*,,,
tcp4 127.0.0.1:50603<->127.0.0.1:99,70,70,
tcp4 192.168.1.2:54762<->160.79.104.10:443,300,1000,
tcp6 2a01::5.54763<->2607:6bc0::10.443,200,3000,
tcp4 192.168.1.2:54764<->34.149.66.165:443,400,1000,
Code Helper (Pl.20,30,40,
tcp4 192.168.1.2:1<->140.82.113.22:443,10,20,
tcp4 192.168.1.2:2<->1.1.1.1:443,20,20,
my.app.30,5,5,
tcp4 192.168.1.2:3<->160.79.104.10:443,5,5,
tcp6 fe80::1%en0.1<->fe80::2%en0.55011,5,5,
";

fn provider(address: &IpAddr) -> Option<&'static str> {
    match address.to_string().as_str() {
        "160.79.104.10" | "2607:6bc0::10" => Some("Anthropic"),
        "140.82.113.22" => Some("GitHub"),
        _ => None,
    }
}

fn look(last: &mut Last, output: &str, at: Instant) -> (Option<u64>, Vec<Line>) {
    let connections = connections::parse(output);
    last.programs.learn(&connections);
    let session = |id: u32| Some(format!("s-{id}"));
    last.compare(connections, at, &provider, &session)
}

fn line(app: AppId, provider: Option<&'static str>, connections: usize, bytes: (u64, u64)) -> Line {
    Line {
        app,
        provider,
        session: (app == AppId::Claude).then(|| "s-10".to_owned()),
        connections,
        sent: bytes.0,
        received: bytes.1,
    }
}

#[test]
fn reads_the_connections_that_leave_this_mac() {
    let found = connections::parse(OUTPUT);
    let short: Vec<_> = found
        .iter()
        .map(|c| (c.program, c.address.to_string(), c.sent, c.received))
        .collect();
    let expected = [
        (10, "160.79.104.10", 1000, 300),
        (10, "2607:6bc0::10", 3000, 200),
        (10, "34.149.66.165", 1000, 400),
        (20, "140.82.113.22", 20, 10),
        (20, "1.1.1.1", 20, 20),
        (30, "160.79.104.10", 5, 5),
    ];
    let expected = expected.map(|(id, ip, sent, received)| (id, ip.to_owned(), sent, received));
    assert_eq!(short, expected);
}

#[test]
fn counts_only_what_is_new() {
    let mut last = Last::default();
    let start = Instant::now();
    let (millis, lines) = look(&mut last, OUTPUT, start);
    assert_eq!(millis, None);
    let quiet = [
        line(AppId::Claude, None, 1, (0, 0)),
        line(AppId::Claude, Some("Anthropic"), 2, (0, 0)),
        line(AppId::Copilot, Some("GitHub"), 1, (0, 0)),
    ];
    assert_eq!(lines, quiet);

    // One connection goes on, one has ended, and one is new.
    let next = "\
claude.10,0,0,
tcp4 192.168.1.2:54762<->160.79.104.10:443,350,1700,
tcp4 192.168.1.2:54999<->160.79.104.10:443,5,60,
";
    let (millis, lines) = look(&mut last, next, start + Duration::from_secs(1));
    assert_eq!(millis, Some(1_000));
    let expected = [line(AppId::Claude, Some("Anthropic"), 2, (760, 55))];
    assert_eq!(lines, expected);

    // Nobody looked for a while.
    let (millis, lines) = look(&mut last, OUTPUT, start + Duration::from_secs(60));
    assert_eq!(millis, None);
    assert_eq!(lines, quiet);
}

#[test]
fn knows_the_tools_by_name_or_command() {
    let tool = |app| Some(Program::Tool(app));
    assert_eq!(programs::by_name("claude"), tool(AppId::Claude));
    // The desktop app is not Claude Code.
    assert_eq!(programs::by_name("Claude Helper"), Some(Program::Other));
    assert_eq!(programs::by_name("node"), None);
    assert_eq!(programs::by_name("2.1.352"), None);
    let gemini = "node /x/node_modules/@google/gemini-cli/bundle/gemini.js";
    assert_eq!(programs::by_command(gemini), Program::Tool(AppId::Gemini));
    assert_eq!(programs::by_command("node server.js"), Program::Other);
}

#[test]
fn knows_the_range_of_anthropic() {
    let known = addresses::Known::default();
    let provider = |ip: &str| known.provider(&ip.parse().unwrap());
    assert_eq!(provider("160.79.105.7"), Some("Anthropic"));
    assert_eq!(provider("160.79.106.7"), None);
}

#[test]
fn adds_up_the_speed_for_each_provider() {
    let claude = |provider, bytes| line(AppId::Claude, provider, 1, bytes);
    let mut now = Now {
        millis: Some(500),
        lines: vec![
            claude(Some("Anthropic"), (100, 10)),
            claude(Some("Anthropic"), (50, 5)),
            claude(None, (900, 900)),
        ],
        is_starting: false,
    };
    let rate = Rate {
        sent: 300,
        received: 30,
    };
    assert_eq!(now.rates(), Some(BTreeMap::from([("Anthropic", rate)])));
    now.millis = None;
    assert_eq!(now.rates(), None);
}
