use ares_detect::{Finding, Kind, Severity, scan};

const BODY: &str = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";
const PASSWORD: &str = "k9Zt4q";
const AWS_ID_BODY: &str = "Q3EGR7ZL4MNX8WPT";
const AWS_SECRET: &str = "aB3dE5fG7hJ9kL1mN2pQ4rS6tU8vW0xY/zA+bC5d";

fn only(text: &str) -> Finding {
    let mut found = scan(text);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn assert_token(kind: Kind, prefix: &str, body: &str) {
    let finding = only(&format!("please use {prefix}{body} here"));
    let shown: String = prefix.chars().take(4).collect();
    assert_eq!(finding.kind, kind);
    assert_eq!(finding.preview, format!("{shown}••••"));
}

fn pem(name: &str, body: &str) -> String {
    let title = format!("{name}PRIVATE KEY");
    format!("-----BEGIN {title}-----\n{body}\n-----END {title}-----")
}

#[test]
fn finds_provider_tokens() {
    let long = format!("{BODY}{BODY}");
    assert_token(Kind::GithubToken, "ghp_", BODY);
    assert_token(Kind::GithubToken, "gho_", BODY);
    assert_token(Kind::GithubToken, "ghs_", BODY);
    assert_token(Kind::GithubToken, "github_pat_", &long);
    assert_token(Kind::GitlabToken, "glpat-", &BODY[..20]);
    assert_token(Kind::SlackToken, "xoxb-", &format!("12345678901-{BODY}"));
    assert_token(Kind::SlackToken, "xapp-", &format!("1-{BODY}"));
    assert_token(Kind::OpenaiKey, "sk-proj-", BODY);
    assert_token(Kind::AnthropicKey, "sk-ant-", &format!("api03-{BODY}"));
    assert_token(Kind::GoogleApiKey, "AIza", &BODY[..35]);
    assert_token(Kind::StripeKey, "sk_live_", &BODY[..24]);
    assert_token(Kind::NpmToken, "npm_", BODY);
    assert_token(Kind::OnepasswordToken, "ops_", &format!("eyJ{long}"));
    assert_token(Kind::AwsAccessKey, "AKIA", AWS_ID_BODY);
}

#[test]
fn finds_legacy_openai_key() {
    let finding = only(&format!("sk-{BODY}{BODY}"));
    assert_eq!(finding.kind, Kind::OpenaiKey);
}

#[test]
fn finds_slack_webhook() {
    let host = "https://hooks.slack.com/services";
    let finding = only(&format!("{host}/T0A1B2C3D/B0E4F5G6H/{}", &BODY[..24]));
    assert_eq!(finding.kind, Kind::SlackWebhook);
}

#[test]
fn finds_aws_secret_next_to_its_name() {
    let finding = only(&format!("aws_secret_access_key = {AWS_SECRET}"));
    assert_eq!(finding.kind, Kind::AwsSecretKey);
    assert_eq!(finding.preview, "••••");
    let finding = only(&format!(r#""SecretAccessKey": "{AWS_SECRET}","#));
    assert_eq!(finding.kind, Kind::AwsSecretKey);
}

#[test]
fn finds_aws_secret_next_to_its_id() {
    let found = scan(&format!("AKIA{AWS_ID_BODY},{AWS_SECRET}"));
    let kinds: Vec<Kind> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, [Kind::AwsSecretKey, Kind::AwsAccessKey]);
}

#[test]
fn finds_private_keys() {
    for name in ["", "RSA ", "EC ", "OPENSSH ", "ENCRYPTED "] {
        let finding = only(&pem(name, BODY));
        assert_eq!(finding.kind, Kind::PrivateKey);
        assert_eq!(finding.severity, Severity::Critical);
        assert_eq!(finding.preview, "••••");
    }
}

#[test]
fn finds_escaped_and_truncated_private_keys() {
    let escaped = pem("", BODY).replace('\n', "\\n");
    assert_eq!(only(&escaped).kind, Kind::PrivateKey);
    let block = pem("RSA ", BODY);
    let truncated = block.split("-----END").next().unwrap();
    assert_eq!(only(truncated).kind, Kind::PrivateKey);
}

#[test]
fn separates_consecutive_private_keys() {
    let reversed: String = BODY.chars().rev().collect();
    let text = format!("{}\n{}", pem("", BODY), pem("RSA ", &reversed));
    assert_eq!(scan(&text).len(), 2);
}

#[test]
fn ignores_private_key_without_a_body() {
    assert!(scan(&pem("", "...")).is_empty());
    assert!(scan(&pem("", "your key goes here")).is_empty());
}

#[test]
fn finds_jwt_only_with_an_algorithm() {
    let payload = "eyJzdWIiOiIxMjM0In0";
    let signed = format!("eyJhbGciOiJIUzI1NiJ9.{payload}.{BODY}");
    assert_eq!(only(&format!("Bearer {signed}")).kind, Kind::Jwt);
    let other = format!("eyJmb28iOiJiYXIifQ.{payload}.{BODY}");
    assert!(scan(&other).is_empty());
}

#[test]
fn finds_connection_strings() {
    for scheme in [
        "postgres",
        "postgresql",
        "mysql",
        "mongodb+srv",
        "redis",
        "amqp",
    ] {
        let finding = only(&format!("{scheme}://app:{PASSWORD}@db.internal/x"));
        assert_eq!(finding.kind, Kind::ConnectionString);
        assert_eq!(finding.preview, "••••");
    }
}

#[test]
fn finds_passwords_in_web_urls() {
    let finding = only(&format!("https://bob:{PASSWORD}@host.dev/path"));
    assert_eq!(finding.kind, Kind::UrlCredentials);
}

#[test]
fn finds_generic_assignments() {
    let value = "xK9#mQ2$vL7p";
    for text in [
        format!("DB_PASSWORD={value}"),
        format!("password: {value}"),
        format!(r#"{{"apiKey": "{value}"}}"#),
        format!(r#"{{\"client_secret\": \"{value}\"}}"#),
        format!("SECRET_KEY_BASE = '{value}'"),
        format!("auth_token => \"{value}\""),
    ] {
        let finding = only(&text);
        assert_eq!(finding.kind, Kind::GenericSecret);
        assert_eq!(finding.severity, Severity::Medium);
        assert_eq!(finding.preview, "••••");
    }
}

fn assert_all_generic(texts: &[&str]) {
    for text in texts {
        assert_eq!(only(text).kind, Kind::GenericSecret, "{text}");
    }
}

#[test]
fn finds_secrets_in_english_prose() {
    assert_all_generic(&[
        "the password is Xk29!fQz",
        "The password is: Xk29!fQz.",
        "password to the db is Xk29!fQz, please connect",
        "set the token to a8f3k2m9q1 and retry",
        "our API key is `a8f3k2m9q1`",
        "the password is Summer2026!",
    ]);
}

#[test]
fn finds_secrets_in_polish_prose() {
    assert_all_generic(&[
        "hasło to Xk29!fQz",
        "Hasło do bazy to Xk29!fQz.",
        "haslo jest Xk29!fQz",
        "hasłem jest Xk29!fQz",
        "klucz api to a8f3k2m9q1",
        "hasło: Xk29!fQz",
        "haslo=Xk29!fQz",
    ]);
}
