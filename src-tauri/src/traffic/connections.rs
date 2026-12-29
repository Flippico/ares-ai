use std::io;
use std::net::IpAddr;
use std::process::{Command, Stdio};

/// One connection of a program to another computer.
#[derive(Debug, PartialEq, Eq)]
pub struct Connection {
    pub program: u32,
    pub program_name: String,
    pub address: IpAddr,
    /// Both ends, which no other connection has at the same time.
    pub name: String,
    pub sent: u64,
    pub received: u64,
}

/// `-n` keeps it from asking for the name of every address, which takes seconds.
pub fn list() -> io::Result<Vec<Connection>> {
    let mut command = Command::new("/usr/bin/nettop");
    command.args(["-n", "-x", "-L", "1", "-J", "bytes_in,bytes_out"]);
    let output = command.stdin(Stdio::null()).output()?;
    if !output.status.success() {
        return Err(io::Error::other("nettop failed"));
    }
    Ok(parse(&String::from_utf8_lossy(&output.stdout)))
}

/// A line for each program, and below it one for each of its connections.
pub fn parse(output: &str) -> Vec<Connection> {
    let mut program = None;
    let mut connections = Vec::new();
    for line in output.lines() {
        let mut fields = line.trim_end_matches(',').rsplitn(3, ',');
        let sent = fields.next().and_then(|sent| sent.parse::<u64>().ok());
        let received = fields.next().and_then(|bytes| bytes.parse::<u64>().ok());
        let Some(name) = fields.next() else {
            continue;
        };
        if let Some((_, ends)) = name.split_once(' ').filter(|_| name.contains("<->")) {
            let address = ends.split_once("<->").and_then(|(_, end)| address(end));
            if let (Some((id, own)), Some(address)) = (&program, address)
                && is_outside(&address)
            {
                connections.push(Connection {
                    program: *id,
                    program_name: String::clone(own),
                    address,
                    name: name.to_owned(),
                    sent: sent.unwrap_or_default(),
                    received: received.unwrap_or_default(),
                });
            }
        } else {
            program = name.rsplit_once('.').and_then(|(name, id)| {
                let id = id.parse::<u32>().ok()?;
                Some((id, name.to_owned()))
            });
        }
    }
    connections
}

/// `1.2.3.4:443`, or `2607:6bc0::10.443`, which can also name a network card after a `%`.
fn address(end: &str) -> Option<IpAddr> {
    let v4 = end.rsplit_once(':').and_then(|(ip, _)| ip.parse().ok());
    v4.map(IpAddr::V4).or_else(|| {
        let (ip, _) = end.rsplit_once('.')?;
        let ip = ip.split('%').next()?;
        ip.parse().ok().map(IpAddr::V6)
    })
}

fn is_outside(address: &IpAddr) -> bool {
    let is_link_local = match address {
        IpAddr::V4(address) => address.is_link_local(),
        IpAddr::V6(address) => address.is_unicast_link_local(),
    };
    !address.is_loopback() && !address.is_unspecified() && !address.is_multicast() && !is_link_local
}
