use crate::finding::Kind;

const HIDDEN: &str = "••••";
const PREFIX_LEN: usize = 4;
const PREFIX_MIN_VALUE: usize = 16;

pub(crate) fn preview(kind: Kind, value: &str) -> String {
    match kind {
        Kind::PrivateKey | Kind::AwsSecretKey | Kind::GenericSecret => HIDDEN.to_owned(),
        Kind::ConnectionString | Kind::UrlCredentials => HIDDEN.to_owned(),
        Kind::Pesel | Kind::Nip => HIDDEN.to_owned(),
        Kind::PaymentCard => format!("{HIDDEN} {}", last_digits(value)),
        Kind::Iban => format!("{}{HIDDEN}", prefix(value, 2)),
        _ if value.chars().count() < PREFIX_MIN_VALUE => HIDDEN.to_owned(),
        _ => format!("{}{HIDDEN}", prefix(value, PREFIX_LEN)),
    }
}

fn prefix(value: &str, len: usize) -> String {
    value.chars().take(len).collect()
}

fn last_digits(value: &str) -> String {
    let digits: Vec<char> = value.chars().filter(char::is_ascii_digit).collect();
    let hidden = digits.len().saturating_sub(4);
    digits[hidden..].iter().collect()
}
