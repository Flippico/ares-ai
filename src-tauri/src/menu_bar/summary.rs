use ares_license::Decision;

use crate::account::Offers;
use crate::apps::{AppId, Standing};

const NOTHING_CHECKED: &str = "Nothing is checked. Your AI tools keep working.";

/// The order is the one in which they are looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// The user wants protection, but nothing is checked.
    NotProtected,
    /// The user wants no protection.
    Off,
    NeedsYou,
    On,
}

/// What the user can do in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Review,
    Repair,
    Choose,
    Connect,
    Retry,
    LoadLicense,
    Renew,
    Support,
    Plans,
}

/// What the menu bar depends on, from the same sources as the window.
#[derive(Default)]
pub struct Facts {
    pub license: License,
    pub can_read_settings: bool,
    /// The name of each tool on this Mac, and what it means for protection.
    pub tools: Vec<(&'static str, Standing)>,
    pub alerts: usize,
    pub skills: usize,
}

pub struct License {
    pub decision: Decision,
    /// The day until which Ares AI has to connect, in its last week.
    pub connect_by: Option<String>,
    pub starts_on: Option<String>,
    pub offers: Offers,
}

/// What the icon and the menu say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub icon: Icon,
    pub state: String,
    pub hints: Vec<String>,
    pub actions: Vec<Action>,
    /// Whether at least one tool is checked.
    pub is_protecting: bool,
}

impl Default for License {
    fn default() -> Self {
        Self {
            decision: Decision::NotChecked,
            connect_by: None,
            starts_on: None,
            offers: Offers::default(),
        }
    }
}

impl Action {
    const ALL: [Self; 9] = [
        Self::Review,
        Self::Repair,
        Self::Choose,
        Self::Connect,
        Self::Retry,
        Self::LoadLicense,
        Self::Renew,
        Self::Support,
        Self::Plans,
    ];

    /// Also the ID of the menu item.
    pub fn label(self) -> &'static str {
        match self {
            Self::Review => "Review",
            Self::Repair => "Repair",
            Self::Choose => "Choose what to protect",
            Self::Connect => "Connect now",
            Self::Retry => "Try again",
            Self::LoadLicense => "Load license again",
            Self::Renew => "Renew license",
            Self::Support => "Contact support",
            Self::Plans => "See plans",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.label() == label)
    }
}

impl Summary {
    pub fn new(facts: &Facts) -> Self {
        // Without a valid license nothing else counts.
        if !facts.license.decision.is_allowed() {
            return stopped(&facts.license);
        }
        let named = |standing| -> Vec<&str> {
            let tools = facts.tools.iter().filter(|(_, own)| *own == standing);
            tools.map(|(name, _)| *name).collect()
        };
        let working = named(Standing::Working).len();
        let off = named(Standing::Off);
        let not_allowed = named(Standing::NotAllowed);
        let to_repair = named(Standing::Repair);
        let found = facts.tools.len();
        let wanted = found - off.len() - not_allowed.len();
        let is_only_repair = wanted > 0 && to_repair.len() == wanted;

        let connect_by = facts.license.connect_by.as_ref();
        let connect_by = connect_by.filter(|_| working > 0);
        // The window does not list the tools either when repair is all that helps.
        let troubled = if is_only_repair { 0 } else { wanted - working };
        let connect = usize::from(connect_by.is_some());
        let needs = connect + troubled + facts.alerts + facts.skills;

        let mut hints = Vec::new();
        let mut actions = Vec::new();
        let state = if !facts.can_read_settings {
            "Your settings are damaged".to_owned()
        } else if found == 0 {
            "No AI tools found".to_owned()
        } else if not_allowed.len() == found {
            hints.push("Your AI tools work without checks.".to_owned());
            let tools = in_words(&not_allowed);
            format!("Your company doesn’t allow checks in {tools}")
        } else if wanted == 0 {
            hints.push("Your AI tools work without checks.".to_owned());
            hints.push("Your rules and history are kept.".to_owned());
            actions.push(Action::Choose);
            "Protection is off".to_owned()
        } else if is_only_repair {
            let tools = in_words(&to_repair);
            hints.push(format!("Some or all checks aren’t running in {tools}."));
            actions.push(Action::Repair);
            "Protection needs repair".to_owned()
        } else if working == 0 {
            let tools = facts.tools.iter();
            let mut problems = tools.filter_map(|(name, own)| problem(name, *own));
            problems.next().unwrap_or_default()
        } else if let Some(day) = connect_by {
            hints.push(format!(
                "Ares AI needs to connect by {day}, or protection stops."
            ));
            actions.push(Action::Connect);
            format!("Protection is on until {day}")
        } else if working == found {
            "Protection is on".to_owned()
        } else {
            format!("Protection is on for {working} of {found} tools")
        };
        if working > 0 && !off.is_empty() {
            hints.push(format!("Off for {}", in_words(&off)));
        }
        if !not_allowed.is_empty() && not_allowed.len() < found {
            let tools = in_words(&not_allowed);
            hints.push(format!("Not allowed by your company: {tools}"));
        }
        if needs > 0 {
            hints.push(match needs {
                1 => "1 thing needs you".to_owned(),
                _ => format!("{needs} things need you"),
            });
            actions.insert(0, Action::Review);
        } else if hints.is_empty() && working > 0 && facts.can_read_settings {
            hints.push("Nothing needs you".to_owned());
        }
        Self {
            icon: match wanted {
                0 => Icon::Off,
                _ if working == 0 => Icon::NotProtected,
                _ if needs > 0 || !facts.can_read_settings => Icon::NeedsYou,
                _ => Icon::On,
            },
            state,
            hints,
            actions,
            is_protecting: working > 0,
        }
    }
}

fn stopped(license: &License) -> Summary {
    let offers = &license.offers;
    let offer = |is_offered: bool, action| if is_offered { vec![action] } else { Vec::new() };
    let renew = offer(offers.can_renew, Action::Renew);
    let (hint, actions) = match license.decision {
        Decision::Ended => (NOTHING_CHECKED.to_owned(), renew),
        Decision::Suspended => {
            let support = offer(offers.can_get_support, Action::Support);
            (NOTHING_CHECKED.to_owned(), support)
        }
        Decision::NotStarted => {
            let hint = "Nothing is checked until your license starts";
            let hint = match &license.starts_on {
                Some(day) => format!("{hint} on {day}."),
                None => format!("{hint}."),
            };
            (hint, Vec::new())
        }
        Decision::TooLongOffline => {
            let hint = "Connect to the internet so Ares AI can check your license.";
            (hint.to_owned(), vec![Action::Retry])
        }
        Decision::NoLicense if offers.is_signed_in => {
            let plans = offer(offers.can_renew, Action::Plans);
            ("This account has no license.".to_owned(), plans)
        }
        Decision::NoLicense if offers.can_sign_in => {
            ("Sign in to turn on protection.".to_owned(), Vec::new())
        }
        Decision::NoLicense => {
            let hint = "Sign-in isn’t available in this version yet. Nothing is checked.";
            (hint.to_owned(), Vec::new())
        }
        Decision::Damaged | Decision::Allowed | Decision::NotChecked => {
            let hint = "Connect to the internet to load it again.";
            (hint.to_owned(), vec![Action::LoadLicense])
        }
    };
    Summary {
        icon: Icon::NotProtected,
        state: off_title(license),
        hints: vec![hint],
        actions,
        is_protecting: false,
    }
}

/// The first line of the menu, and the title of the notification.
pub fn off_title(license: &License) -> String {
    let reason = match license.decision {
        Decision::Ended => "license ended",
        Decision::Suspended => "license suspended",
        Decision::NotStarted => "license not started",
        Decision::TooLongOffline => "offline too long",
        Decision::NoLicense if !license.offers.is_signed_in => "not signed in",
        Decision::NoLicense => "no license",
        Decision::Damaged => "license damaged",
        Decision::Allowed | Decision::NotChecked => return "Protection is off".to_owned(),
    };
    format!("Protection is off: {reason}")
}

/// The text of the notification.
pub fn off_text(decision: Decision) -> &'static str {
    match decision {
        Decision::Ended => "Nothing is checked until you renew. Your AI tools keep working.",
        Decision::TooLongOffline => {
            "Nothing is checked until Ares AI connects. Your AI tools keep working."
        }
        Decision::Damaged => {
            "Nothing is checked until Ares AI loads it again. Your AI tools keep working."
        }
        Decision::Suspended | Decision::NotStarted | Decision::NoLicense => NOTHING_CHECKED,
        Decision::Allowed | Decision::NotChecked => {
            "Your AI tools work without checks. Open Ares AI to see why."
        }
    }
}

/// What is wrong with a tool, in the words of the window.
fn problem(name: &str, standing: Standing) -> Option<String> {
    Some(match standing {
        Standing::Off | Standing::NotAllowed | Standing::Working => return None,
        Standing::NeedsApproval => format!("{name} needs your approval"),
        Standing::HooksOff if name == AppId::Opencode.name() => {
            format!("The Ares AI plugin is switched off in {name}")
        }
        Standing::HooksOff => format!("Hooks are switched off in {name}"),
        Standing::Repair => format!("{name} needs repair"),
        Standing::TooOld => format!("{name} is too old"),
        Standing::Damaged => format!("The settings file of {name} is damaged"),
        Standing::Unreadable => format!("Can’t read the settings of {name}"),
    })
}

fn in_words(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [name] => (*name).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 3] = ["Claude Code", "Codex", "opencode"];

    fn facts(standings: &[Standing]) -> Facts {
        let tools = NAMES.into_iter().zip(standings.iter().copied());
        Facts {
            can_read_settings: true,
            tools: tools.collect(),
            ..Facts::default()
        }
    }

    fn check(facts: &Facts, icon: Icon, lines: &[&str], actions: &[Action]) {
        let summary = Summary::new(facts);
        let state = [summary.state.clone()].into_iter();
        let shown: Vec<String> = state.chain(summary.hints.clone()).collect();
        assert_eq!(shown, lines);
        assert_eq!(summary.icon, icon, "{lines:?}");
        assert_eq!(summary.actions, actions, "{lines:?}");
    }

    #[test]
    fn says_what_works() {
        use Standing::{Off, Working};
        let on = facts(&[Working, Working]);
        let lines = ["Protection is on", "Nothing needs you"];
        check(&on, Icon::On, &lines, &[]);
        let some = facts(&[Working, Off, Off]);
        let lines = [
            "Protection is on for 1 of 3 tools",
            "Off for Codex and opencode",
        ];
        check(&some, Icon::On, &lines, &[]);
        let lines = [
            "Protection is off",
            "Your AI tools work without checks.",
            "Your rules and history are kept.",
        ];
        check(&facts(&[Off, Off]), Icon::Off, &lines, &[Action::Choose]);
        check(&facts(&[]), Icon::Off, &["No AI tools found"], &[]);
    }

    #[test]
    fn a_company_that_allows_no_checks_is_no_warning() {
        use Standing::{NotAllowed, Off, TooOld, Working};
        let with = |tools: &[(&'static str, Standing)]| Facts {
            tools: tools.to_vec(),
            ..facts(&[])
        };
        let copilot = ("GitHub Copilot", NotAllowed);
        let lines = [
            "Protection is on for 1 of 2 tools",
            "Not allowed by your company: GitHub Copilot",
        ];
        let one = with(&[("Codex", Working), copilot]);
        check(&one, Icon::On, &lines, &[]);
        let lines = [
            "Your company doesn’t allow checks in GitHub Copilot",
            "Your AI tools work without checks.",
        ];
        check(&with(&[copilot]), Icon::Off, &lines, &[]);
        let lines = [
            "Protection is off",
            "Your AI tools work without checks.",
            "Your rules and history are kept.",
            "Not allowed by your company: GitHub Copilot",
        ];
        let off = with(&[("Codex", Off), copilot]);
        check(&off, Icon::Off, &lines, &[Action::Choose]);
        let lines = [
            "Codex is too old",
            "Not allowed by your company: GitHub Copilot",
            "1 thing needs you",
        ];
        let old = with(&[copilot, ("Codex", TooOld)]);
        check(&old, Icon::NotProtected, &lines, &[Action::Review]);
    }

    #[test]
    fn says_what_does_not_work() {
        use Standing::{NeedsApproval, Off, Repair, Working};
        let review = [Action::Review];
        let lines = ["Protection is on for 1 of 2 tools", "1 thing needs you"];
        let one = facts(&[Working, NeedsApproval]);
        check(&one, Icon::NeedsYou, &lines, &review);
        let lines = [
            "Protection needs repair",
            "Some or all checks aren’t running in Claude Code and Codex.",
        ];
        let repair = facts(&[Repair, Repair, Off]);
        check(&repair, Icon::NotProtected, &lines, &[Action::Repair]);
    }

    #[test]
    fn names_the_problem_when_no_tool_works() {
        for (standing, problem) in [
            (Standing::NeedsApproval, "Codex needs your approval"),
            (Standing::HooksOff, "Hooks are switched off in Codex"),
            (Standing::TooOld, "Codex is too old"),
            (Standing::Damaged, "The settings file of Codex is damaged"),
            (Standing::Unreadable, "Can’t read the settings of Codex"),
        ] {
            let facts = facts(&[Standing::Off, standing]);
            let lines = [problem, "1 thing needs you"];
            check(&facts, Icon::NotProtected, &lines, &[Action::Review]);
        }
        let mixed = facts(&[Standing::Repair, Standing::TooOld]);
        let lines = ["Claude Code needs repair", "2 things need you"];
        check(&mixed, Icon::NotProtected, &lines, &[Action::Review]);
        let mut plugin = facts(&[]);
        plugin.tools = vec![("opencode", Standing::HooksOff)];
        let state = Summary::new(&plugin).state;
        assert_eq!(state, "The Ares AI plugin is switched off in opencode");
    }

    #[test]
    fn counts_everything_that_needs_the_user() {
        let mut facts = facts(&[Standing::Working, Standing::TooOld]);
        facts.alerts = 2;
        facts.skills = 3;
        facts.license.connect_by = Some("Dec 23, 2026".to_owned());
        let lines = [
            "Protection is on until Dec 23, 2026",
            "Ares AI needs to connect by Dec 23, 2026, or protection stops.",
            "7 things need you",
        ];
        let actions = [Action::Review, Action::Connect];
        check(&facts, Icon::NeedsYou, &lines, &actions);

        facts.tools = vec![("Codex", Standing::Off)];
        let summary = Summary::new(&facts);
        assert_eq!(summary.icon, Icon::Off);
        assert_eq!(summary.state, "Protection is off");
        assert_eq!(summary.hints.last().unwrap(), "5 things need you");
    }

    #[test]
    fn a_stopped_license_always_wins() {
        let mut facts = facts(&[Standing::Working]);
        facts.alerts = 2;
        facts.can_read_settings = false;
        facts.license.connect_by = Some("Dec 23, 2026".to_owned());
        facts.license.starts_on = Some("Jan 2, 2027".to_owned());
        facts.license.offers = Offers {
            can_renew: true,
            can_get_support: true,
            can_sign_in: true,
            is_signed_in: true,
        };
        let connect = "Connect to the internet so Ares AI can check your license.";
        let starts = "Nothing is checked until your license starts on Jan 2, 2027.";
        let load = "Connect to the internet to load it again.";
        let none = "This account has no license.";
        for (decision, reason, hint, actions) in [
            (
                Decision::Ended,
                "license ended",
                NOTHING_CHECKED,
                vec![Action::Renew],
            ),
            (
                Decision::Suspended,
                "license suspended",
                NOTHING_CHECKED,
                vec![Action::Support],
            ),
            (Decision::NotStarted, "license not started", starts, vec![]),
            (
                Decision::TooLongOffline,
                "offline too long",
                connect,
                vec![Action::Retry],
            ),
            (Decision::NoLicense, "no license", none, vec![Action::Plans]),
            (
                Decision::Damaged,
                "license damaged",
                load,
                vec![Action::LoadLicense],
            ),
        ] {
            facts.license.decision = decision;
            let state = format!("Protection is off: {reason}");
            check(&facts, Icon::NotProtected, &[&state, hint], &actions);
            assert!(!Summary::new(&facts).is_protecting);
        }
    }

    #[test]
    fn offers_only_pages_that_exist() {
        let mut facts = facts(&[Standing::Working]);
        for decision in [Decision::Ended, Decision::Suspended] {
            facts.license.decision = decision;
            let summary = Summary::new(&facts);
            assert!(summary.actions.is_empty());
            assert_eq!(summary.hints, [NOTHING_CHECKED]);
        }
    }

    #[test]
    fn asks_to_sign_in_only_where_that_is_possible() {
        let mut facts = facts(&[Standing::Working]);
        facts.license.decision = Decision::NoLicense;
        let state = "Protection is off: not signed in";
        let hint = "Sign-in isn’t available in this version yet. Nothing is checked.";
        check(&facts, Icon::NotProtected, &[state, hint], &[]);
        facts.license.offers.can_sign_in = true;
        let hint = "Sign in to turn on protection.";
        check(&facts, Icon::NotProtected, &[state, hint], &[]);
        assert_eq!(off_title(&facts.license), state);
    }

    #[test]
    fn says_when_the_settings_are_damaged() {
        let mut facts = facts(&[Standing::Working]);
        facts.can_read_settings = false;
        check(&facts, Icon::NeedsYou, &["Your settings are damaged"], &[]);
    }

    #[test]
    fn every_action_has_its_own_label() {
        for action in Action::ALL {
            assert_eq!(Action::from_label(action.label()), Some(action));
        }
        assert_eq!(Action::from_label("quit"), None);
    }
}
