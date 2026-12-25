use ares_detect::scan;

fn assert_clean(text: &str) {
    let found = scan(text);
    assert!(found.is_empty(), "{text}: {found:?}");
}

#[test]
fn ignores_identifiers_and_hashes() {
    assert_clean("commit 9fceb02d0ae598e95dc970b74767f19372d61af8");
    assert_clean("id: 550e8400-e29b-41d4-a716-446655440000");
    assert_clean("sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
    assert_clean("integrity sha512-v2kDEe57lecTulaDIuNTPy3Ry4gLGJ6Z1O3vE1krgXZNrsQ+LFTGHVx==");
    assert_clean("sum = \"d0a5c400df2834b80a4c3327b3aad3a4c4cd4de0629063962b03235697506a28\"");
}

#[test]
fn ignores_times_and_versions() {
    assert_clean("at 1766620800 or 1766620800000 or 1766620800000000");
    assert_clean("2025-12-25T10:15:30.123456Z 20251225101530");
    assert_clean("\"js-tokens\": \"^4.0.0-beta.12\"");
    assert_clean("\"@scope/token\": \"^10.2.3-rc.1\"");
}

#[test]
fn ignores_base64_images() {
    let pixels = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk";
    assert_clean(&format!("data:image/png;base64,{}", pixels.repeat(40)));
}

#[test]
fn ignores_placeholders() {
    assert_clean("password = \"changeme123!\"");
    assert_clean("API_KEY=your_api_key_1A");
    assert_clean("api_key: <YOUR-KEY-1a>");
    assert_clean("secret=${VAULT_SECRET_1a}");
    assert_clean("token: process.env.GITHUB_TOKEN1");
    assert_clean("token = os.environ[\"GH_TOKEN\"]");
    assert_clean("password: op://Private/Database1/password");
    assert_clean("secret_key = \"xxxxxxxxXXXX1234\"");
    assert_clean(&format!("ghp_{}", "x".repeat(36)));
    assert_clean(&format!("AKIA{}", "IOSFODNN7EXAMPLE"));
    assert_clean("postgres://user:password@localhost:5432/app");
    assert_clean("postgres://app:${DB_PASSWORD}@localhost/app");
}

#[test]
fn ignores_ordinary_code() {
    assert_clean("let token = parser.next_token();");
    assert_clean("password: Option<String>,");
    assert_clean("if password == expectedPassword1 { return; }");
    assert_clean("const token = await getToken(user1, \"admin\");");
    assert_clean("secret: my-app-secret-1");
    assert_clean("PWD=/Users/dev/Projects/app2");
    assert_clean("max_tokens = 100000");
    assert_clean("password: 'Please enter Password 1'");
    assert_clean("write to jane.doe@example.com");
    assert_clean("http://localhost:3000/@scope/package");
}

#[test]
fn ignores_empty_and_multibyte_text() {
    assert_clean("");
    assert_clean("zażółć gęślą jaźń 🦀 token: 🦀🦀");
    assert_clean("password=\"");
    assert_clean("secret:");
}

#[test]
fn ignores_prose_about_secrets() {
    assert_clean("the password is required");
    assert_clean("The password is Required!");
    assert_clean("token is expired");
    assert_clean("set the token to undefined");
    assert_clean("hasło jest niepoprawne");
    assert_clean("Hasło jest Nieprawidłowe!");
    assert_clean("the secret is AuthService2");
    assert_clean("the token is user.sessionToken");
    assert_clean("the token is user.sessionToken2");
    assert_clean("the token is base64-encoded");
    assert_clean("the token is HS256-signed");
    assert_clean("the secret is k8s-managed");
    assert_clean("send the token to jane.doe2@company.com");
}
