use ares_detect::{Finding, Kind, Severity, scan};

const BODY: &str = "v7Kq2Zp9Xw4Lm8Rt3Bn6Yc1Hs5Dj0Gf7Ua2E";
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
fn finds_tokens_of_other_services() {
    let hex = "7f3a9c1e5b8d2046af91c3e7d5b80264";
    for (prefix, body) in [
        ("hf_", BODY[..34].to_owned()),
        ("gsk_", format!("{BODY}{BODY}")),
        ("SG.", format!("{}.{BODY}", &BODY[..22])),
        ("shpat_", hex.to_owned()),
        ("whsec_", BODY.to_owned()),
        ("sk-or-v1-", format!("{hex}{hex}")),
        ("dop_v1_", format!("{hex}{hex}")),
        ("GOCSPX-", BODY[..28].to_owned()),
        ("ya29.", format!("{BODY}{BODY}")),
        ("81723645:AA", BODY[..33].to_owned()),
    ] {
        let finding = only(&format!("please use {prefix}{body} here"));
        assert_eq!(finding.kind, Kind::ServiceToken, "{prefix}");
    }
    assert!(scan("sb_secret_name_of_the_first_project").is_empty());
}

#[test]
fn finds_secrets_by_the_words_before_them() {
    let value = "xK9wmQ2pvL7rT4nB8sYd";
    for text in [
        format!("curl -H 'Authorization: Bearer {value}' https://a.dev"),
        format!("curl -u admin:{value} https://a.dev"),
        format!("deploy --password {value} --host a"),
        format!("sshpass -p '{value}' ssh a@b"),
        format!("machine a.dev login bob password {value}"),
        format!("CREATE USER bob WITH PASSWORD '{value}'"),
        format!("<password>{value}</password>"),
        format!("- name: DB_PASSWORD\n  value: {value}"),
        format!(r#"{{"name":"API_TOKEN","value":"{value}"}}"#),
        format!("const token: string = '{value}'"),
        format!("DB_PASS={value}"),
        format!("ENCRYPTION_KEY: {value}"),
        format!("AccountName=acme;AccountKey={value};"),
        format!("TOKEN: ${{TOKEN:-{value}}}"),
        "the new password Xk29!fQz".to_owned(),
    ] {
        assert_eq!(only(&text).kind, Kind::GenericSecret, "{text}");
        let found = &ares_detect::locate(&text)[0];
        assert!([value, "Xk29!fQz"].contains(&found.value(&text)), "{text}");
    }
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
fn finds_passwords_that_start_like_a_variable() {
    assert_all_generic(&[
        "DB_PASSWORD=$K$FHd8L4D5",
        "DB_PASSWORD=%6rH3r&WJ6guWb",
        "password: \"*w$V@qTtsKGg\"",
        "the password is Marzec$Falcon#Garage",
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

#[test]
fn finds_passwords_that_start_like_a_reference() {
    let value = ["&Kx9", "vTq2", "Lm"].concat();
    assert_eq!(only(&format!("password={value}")).kind, Kind::GenericSecret);
    let value = ["&Kxz", "vTqw", "Lm"].concat();
    assert_eq!(
        only(&format!("password=\"{value}\"")).kind,
        Kind::GenericSecret
    );
    assert_eq!(
        only(&format!("password={value}!")).kind,
        Kind::GenericSecret
    );
    assert_eq!(
        only(&format!("password: :{value}")).kind,
        Kind::GenericSecret
    );
}
