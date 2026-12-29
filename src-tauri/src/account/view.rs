use std::sync::PoisonError;

use ares_account::{AppSettings, Failure, KeyPrompt, OtherMac, Paywall, Phase};
use ares_license::{Decision, Feature, License, Permit, link_host};
use serde::Serialize;

use super::Service;

/// Everything the interface knows about the account. No token, no id and no full key.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    state: &'static str,
    can_sign_in: bool,
    sign_in_problem: Option<&'static str>,
    can_enter_key: bool,
    may_run: bool,
    decision: Decision,
    connect_before: Option<i64>,
    /// The service leaves it out of the license, so it is known only after a sign-in.
    email: Option<String>,
    device_name: Option<String>,
    license: Option<LicenseView>,
    macs: Vec<MacView>,
    last_refresh: Option<i64>,
    refresh_problem: Option<&'static str>,
    settings: SettingsView,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LicenseView {
    plan: String,
    features: Vec<String>,
    key_hint: Option<String>,
    starts_at: i64,
    ends_at: Option<i64>,
    check_again_before: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MacView {
    number: usize,
    name: String,
    last_contact: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    key_prompt: &'static str,
    paywall: &'static str,
    plans: Vec<PlanView>,
    text: TextView,
    can_renew: bool,
    can_contact_support: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanView {
    name: String,
    price_text: String,
    features: Vec<String>,
    highlighted: bool,
}

#[derive(Debug, Serialize)]
struct TextView {
    title: Option<String>,
    description: Option<String>,
    button: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum KeyResult {
    Accepted { account: Box<AccountView> },
    ReplaceNeeded,
    Refused,
    TooMany,
    SignInNeeded,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SignOutResult {
    SignedOut { account: Box<AccountView> },
    SignedOutHere { account: Box<AccountView> },
    NotReached,
}

/// Why the license could not be read again. `None` for what is no problem of the connection.
pub fn problem(failure: &Failure) -> Option<&'static str> {
    match failure {
        Failure::Offline => Some("offline"),
        Failure::Removed => Some("removed"),
        Failure::License(_) => Some("invalid"),
        Failure::Keychain(_) | Failure::Io(_) => Some("this-mac"),
        Failure::Refused { .. } | Failure::Unreadable | Failure::Suspended => Some("server"),
        Failure::SignedOut | Failure::NoSignIn | Failure::Cancelled | Failure::BadName => None,
    }
}

impl AccountView {
    pub fn may_run(&self) -> bool {
        self.may_run
    }
}

pub fn view(service: Option<&Service>) -> AccountView {
    let Some(service) = service else {
        let permit = Permit::from(Decision::NotChecked);
        return AccountView {
            sign_in_problem: Some("no-service"),
            ..licensed("unavailable", &permit, &AppSettings::default())
        };
    };
    let session = service.account.session();
    let phase = service.account.phase();
    let can_sign_in = service.account.can_sign_in();
    let problem = service.problem.lock();
    AccountView {
        can_sign_in,
        sign_in_problem: (!can_sign_in).then_some("not-in-this-version"),
        can_enter_key: matches!(phase, Phase::KeyNeeded | Phase::SignedIn),
        device_name: Some(service.account.mac_name()),
        macs: macs(&phase),
        refresh_problem: *problem.unwrap_or_else(PoisonError::into_inner),
        ..licensed(state(&phase), &session.permit(), &session.settings())
    }
}

fn licensed(state: &'static str, permit: &Permit, settings: &AppSettings) -> AccountView {
    let license = permit.license.as_ref();
    AccountView {
        state,
        can_sign_in: false,
        sign_in_problem: None,
        can_enter_key: false,
        may_run: permit.decision.is_allowed(),
        decision: permit.decision,
        connect_before: permit.connect_before().map(milliseconds),
        email: None,
        device_name: None,
        license: license.map(|license| license_view(license, permit)),
        macs: Vec::new(),
        last_refresh: license.map(|license| milliseconds(license.issued_at)),
        refresh_problem: None,
        settings: settings_view(settings),
    }
}

fn license_view(license: &License, permit: &Permit) -> LicenseView {
    let works = Feature::ALL.iter().filter(|own| permit.allows(**own));
    LicenseView {
        plan: license.plan.clone(),
        features: works.map(|feature| feature.name().to_owned()).collect(),
        key_hint: license.key.hint().map(str::to_owned),
        starts_at: milliseconds(license.starts_at),
        ends_at: license.ends_at.map(milliseconds),
        check_again_before: milliseconds(license.check_again_before),
    }
}

fn settings_view(settings: &AppSettings) -> SettingsView {
    let language = sys_locale::get_locale().unwrap_or_default();
    let text = settings.text(&language);
    let plans = settings.plans.iter().map(|plan| PlanView {
        name: plan.name.clone(),
        price_text: plan.price_text.clone(),
        features: known(&plan.features),
        highlighted: plan.highlighted,
    });
    SettingsView {
        key_prompt: match settings.key_prompt {
            KeyPrompt::Never => "never",
            KeyPrompt::Optional => "optional",
            KeyPrompt::Required => "required",
        },
        paywall: match settings.paywall {
            Paywall::Off => "off",
            Paywall::OnLockedFeature => "on-locked-feature",
            Paywall::OnStartDismissible => "on-start-dismissible",
            Paywall::OnStartRequired => "on-start-required",
        },
        plans: plans.collect(),
        text: TextView {
            title: text.title,
            description: text.description,
            button: text.button,
        },
        can_renew: link_host().is_some_and(|host| settings.renew_address(host).is_some()),
        can_contact_support: link_host()
            .is_some_and(|host| settings.support_address(host).is_some()),
    }
}

/// A newer service may name features that this version doesn't have.
fn known(names: &[String]) -> Vec<String> {
    let is_known = |name: &&String| Feature::ALL.iter().any(|own| own.name() == name.as_str());
    names.iter().filter(is_known).cloned().collect()
}

fn state(phase: &Phase) -> &'static str {
    match phase {
        Phase::SignedOut => "signed-out",
        Phase::SigningIn => "signing-in",
        Phase::KeyNeeded => "key-needed",
        Phase::TooManyMacs(_) => "too-many-macs",
        Phase::SignedIn => "signed-in",
    }
}

fn macs(phase: &Phase) -> Vec<MacView> {
    let Phase::TooManyMacs(macs) = phase else {
        return Vec::new();
    };
    let view = |(number, mac): (usize, &OtherMac)| MacView {
        number,
        name: mac.name.clone(),
        last_contact: mac.last_contact.map(milliseconds),
    };
    macs.iter().enumerate().map(view).collect()
}

fn milliseconds(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_build_without_a_service_runs_and_says_why_nobody_can_sign_in() {
        let account = serde_json::to_value(view(None)).unwrap();
        assert_eq!(account["state"], "unavailable");
        assert_eq!(account["signInProblem"], "no-service");
        assert_eq!(account["decision"], "not-checked");
        assert_eq!(account["mayRun"], true);
        assert_eq!(account["canSignIn"], false);
        assert_eq!(account["license"], Value::Null);
        assert_eq!(account["settings"]["keyPrompt"], "optional");
        assert_eq!(account["settings"]["paywall"], "off");
    }

    #[test]
    fn results_have_a_kind() {
        let kind = |result: KeyResult| serde_json::to_value(result).unwrap();
        assert_eq!(kind(KeyResult::TooMany), json!({ "kind": "too-many" }));
        let account = Box::new(view(None));
        let accepted = kind(KeyResult::Accepted { account });
        assert_eq!(accepted["kind"], "accepted");
        assert_eq!(accepted["account"]["state"], "unavailable");
        let account = Box::new(view(None));
        let here = serde_json::to_value(SignOutResult::SignedOutHere { account }).unwrap();
        assert_eq!(here["kind"], "signed-out-here");
    }
}
