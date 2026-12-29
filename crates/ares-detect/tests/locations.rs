use ares_detect::{Kind, locate};

const BODY: &str = "v7Kq2Zp9Xw4Lm8Rt3Bn6Yc1Hs5Dj0Gf7Ua2E";

fn github_token() -> String {
    format!("ghp_{BODY}")
}

fn found(text: &str) -> Vec<(Kind, &str)> {
    let locations = locate(text);
    let pairs = locations.iter().map(|l| (l.kind, l.value(text)));
    pairs.collect()
}

#[test]
fn finds_every_occurrence_in_order() {
    let token = github_token();
    let text = format!("PESEL 90021463827\n{token}\nżółć {token}");
    let expected = [
        (Kind::Pesel, "90021463827"),
        (Kind::GithubToken, token.as_str()),
        (Kind::GithubToken, token.as_str()),
    ];
    assert_eq!(found(&text), expected);
}

#[test]
fn points_at_the_password_of_a_url() {
    let text = "postgres://app:k9Zt4q@db.internal/x";
    assert_eq!(found(text), [(Kind::ConnectionString, "k9Zt4q")]);
}

#[test]
fn a_token_as_a_url_password_is_one_value() {
    let token = github_token();
    let text = format!("https://bot:{token}@github.com/a/b.git");
    assert_eq!(found(&text), [(Kind::GithubToken, token.as_str())]);
}

#[test]
fn keeps_both_a_url_password_and_a_token_in_its_query() {
    let token = github_token();
    let text = format!("https://bob:k9Zt4q@host.dev?t={token}");
    let expected = [
        (Kind::UrlCredentials, "k9Zt4q"),
        (Kind::GithubToken, token.as_str()),
    ];
    assert_eq!(found(&text), expected);
}

#[test]
fn a_password_wins_over_personal_data_inside_it() {
    let text = "password=90021463827#Ab";
    assert_eq!(found(text), [(Kind::GenericSecret, "90021463827#Ab")]);
}

#[test]
fn covers_the_rest_of_a_password_around_a_token() {
    let token = github_token();
    let text = format!("password=Xk29!fQz#{token}");
    let expected = [
        (Kind::GenericSecret, "Xk29!fQz#"),
        (Kind::GithubToken, token.as_str()),
    ];
    assert_eq!(found(&text), expected);
}

#[test]
fn leaves_the_next_query_parameter_alone() {
    let token = github_token();
    let text = format!("/repos?token={token}&per_page=5");
    assert_eq!(found(&text), [(Kind::GithubToken, token.as_str())]);
}

#[test]
fn ignores_ares_masks() {
    for text in [
        "GITHUB_TOKEN=[ares:github-token:1]",
        "password: \"[ares:generic-secret:12]\"",
        "postgres://app:[ares:connection-string:1]@db.internal/x",
    ] {
        assert!(found(text).is_empty(), "{text}");
    }
}

#[test]
fn slugs_round_trip() {
    assert_eq!(Kind::GithubToken.slug(), "github-token");
    assert_eq!(Kind::from_slug("github-token"), Some(Kind::GithubToken));
    assert_eq!(Kind::from_slug("latest"), None);
}
