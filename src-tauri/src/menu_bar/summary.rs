use ares_license::Decision;

use crate::apps::Standing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    On,
    NeedsYou,
    Off,
}

/// What the menu bar depends on, from the same sources as the window.
pub struct Facts {
    pub decision: Decision,
    /// The day until which Ares AI has to connect, in its last week.
    pub connect_by: Option<String>,
    pub can_read_settings: bool,
    /// Of the tools on this Mac.
    pub tools: Vec<Standing>,
    pub alerts: usize,
    pub skills: usize,
}

/// What the icon and the menu say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub icon: Icon,
    pub state: String,
    /// Opens Activity.
    pub needs: Option<String>,
    pub connect: Option<String>,
    /// Whether at least one tool is checked.
    pub is_protecting: bool,
}

impl Summary {
    pub fn new(facts: &Facts) -> Self {
        // Without a valid license nothing else counts.
        if !facts.decision.is_allowed() {
            return Self {
                icon: Icon::Off,
                state: format!("Protection is off: {}", reason(facts.decision)),
                needs: None,
                connect: None,
                is_protecting: false,
            };
        }
        let count = |standing| facts.tools.iter().filter(|own| **own == standing).count();
        let working = count(Standing::Working);
        let wanted = facts.tools.len() - count(Standing::Off);
        let is_only_repair = wanted > 0 && count(Standing::Repair) == wanted;
        let (icon, state) = match facts.can_read_settings {
            true => describe(facts, working, wanted, is_only_repair),
            false => (Icon::NeedsYou, "Can’t read settings".to_owned()),
        };

        let connect_by = facts.connect_by.as_ref().filter(|_| working > 0);
        // The window does not list the tools either when repair is all that helps.
        let troubled = if is_only_repair { 0 } else { wanted - working };
        let connect = usize::from(connect_by.is_some());
        let needs = connect + troubled + facts.alerts + facts.skills;
        Self {
            icon: match icon {
                Icon::On if needs > 0 => Icon::NeedsYou,
                _ => icon,
            },
            state,
            needs: match needs {
                0 => None,
                1 => Some("1 thing needs you".to_owned()),
                _ => Some(format!("{needs} things need you")),
            },
            connect: connect_by.map(|day| format!("Connect by {day}, or protection stops")),
            is_protecting: working > 0,
        }
    }
}

fn describe(facts: &Facts, working: usize, wanted: usize, is_only_repair: bool) -> (Icon, String) {
    let found = facts.tools.len();
    let is_unsure = |standing| matches!(standing, &Standing::Repair | &Standing::Unsure);
    let (icon, text) = match working {
        _ if found == 0 => (Icon::Off, "No AI tools found"),
        _ if wanted == 0 => (Icon::Off, "Protection is off"),
        _ if is_only_repair => (Icon::NeedsYou, "Protection needs repair"),
        0 if facts.tools.iter().any(is_unsure) => (Icon::NeedsYou, "Protection may not work"),
        0 => (Icon::Off, "Nothing is checked"),
        _ if working == found => (Icon::On, "Protection is on"),
        _ => return (Icon::On, format!("On for {working} of {found} tools")),
    };
    (icon, text.to_owned())
}

fn reason(decision: Decision) -> &'static str {
    match decision {
        Decision::Ended => "license ended",
        Decision::Suspended => "license suspended",
        Decision::NotStarted => "license not started",
        Decision::TooLongOffline => "offline too long",
        Decision::NoLicense => "no license",
        Decision::Damaged | Decision::Allowed | Decision::NotChecked => "license damaged",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(tools: &[Standing]) -> Facts {
        Facts {
            decision: Decision::Allowed,
            connect_by: None,
            can_read_settings: true,
            tools: tools.to_vec(),
            alerts: 0,
            skills: 0,
        }
    }

    #[test]
    fn says_what_the_tools_do() {
        use Standing::{NotRunning, Off, Repair, Unsure, Working};
        for (tools, icon, state, needs) in [
            (vec![], Icon::Off, "No AI tools found", 0),
            (vec![Off, Off], Icon::Off, "Protection is off", 0),
            (vec![Working, Working], Icon::On, "Protection is on", 0),
            (vec![Working, Off], Icon::On, "On for 1 of 2 tools", 0),
            (
                vec![Working, NotRunning],
                Icon::NeedsYou,
                "On for 1 of 2 tools",
                1,
            ),
            (
                vec![Working, Repair, Unsure],
                Icon::NeedsYou,
                "On for 1 of 3 tools",
                2,
            ),
            (
                vec![Repair, Repair, Off],
                Icon::NeedsYou,
                "Protection needs repair",
                0,
            ),
            (
                vec![Unsure, Off],
                Icon::NeedsYou,
                "Protection may not work",
                1,
            ),
            (vec![NotRunning, Off], Icon::Off, "Nothing is checked", 1),
        ] {
            let summary = Summary::new(&facts(&tools));
            assert_eq!((summary.icon, summary.state.as_str()), (icon, state));
            let expected = match needs {
                0 => None,
                1 => Some("1 thing needs you"),
                _ => Some("2 things need you"),
            };
            assert_eq!(summary.needs.as_deref(), expected, "{state}");
            assert_eq!(summary.is_protecting, tools.contains(&Working));
        }
    }

    #[test]
    fn counts_everything_that_needs_the_user() {
        let mut facts = facts(&[Standing::Working, Standing::Unsure]);
        facts.alerts = 2;
        facts.skills = 3;
        facts.connect_by = Some("Dec 23, 2026".to_owned());
        let summary = Summary::new(&facts);
        assert_eq!(summary.icon, Icon::NeedsYou);
        assert_eq!(summary.needs.as_deref(), Some("7 things need you"));
        let connect = "Connect by Dec 23, 2026, or protection stops";
        assert_eq!(summary.connect.as_deref(), Some(connect));

        facts.tools = vec![Standing::Off];
        let summary = Summary::new(&facts);
        assert_eq!(summary.icon, Icon::Off);
        assert_eq!(summary.connect, None);
        assert_eq!(summary.needs.as_deref(), Some("5 things need you"));
    }

    #[test]
    fn off_always_wins_without_a_valid_license() {
        for (decision, reason) in [
            (Decision::Ended, "license ended"),
            (Decision::Suspended, "license suspended"),
            (Decision::NotStarted, "license not started"),
            (Decision::TooLongOffline, "offline too long"),
            (Decision::NoLicense, "no license"),
            (Decision::Damaged, "license damaged"),
        ] {
            let mut facts = facts(&[Standing::Working]);
            facts.decision = decision;
            facts.alerts = 2;
            facts.connect_by = Some("Dec 23, 2026".to_owned());
            facts.can_read_settings = false;
            let expected = Summary {
                icon: Icon::Off,
                state: format!("Protection is off: {reason}"),
                needs: None,
                connect: None,
                is_protecting: false,
            };
            assert_eq!(Summary::new(&facts), expected);
        }
    }

    #[test]
    fn a_build_without_the_service_is_on() {
        let mut facts = facts(&[Standing::Working]);
        facts.decision = Decision::NotChecked;
        assert_eq!(Summary::new(&facts).state, "Protection is on");
        facts.can_read_settings = false;
        let summary = Summary::new(&facts);
        assert_eq!(summary.icon, Icon::NeedsYou);
        assert_eq!(summary.state, "Can’t read settings");
    }
}
