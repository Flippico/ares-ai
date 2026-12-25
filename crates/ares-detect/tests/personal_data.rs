use ares_detect::{Finding, Kind, Severity, scan};

fn only(text: &str) -> Finding {
    let mut found = scan(text);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn finds_payment_cards() {
    for number in [
        "4242424242424242",
        "4242 4242 4242 4242",
        "5555-5555-5555-4444",
        "378282246310005",
        "3782 822463 10005",
        "6011111111111117",
    ] {
        let finding = only(&format!("card {number}, exp 12/30"));
        assert_eq!(finding.kind, Kind::PaymentCard);
        let last: String = number.chars().skip(number.len() - 4).collect();
        assert_eq!(finding.preview, format!("•••• {last}"));
    }
}

#[test]
fn ignores_numbers_that_are_not_cards() {
    assert!(scan("4242424242424241").is_empty());
    assert!(scan("1234567812345670").is_empty());
    assert!(scan("id-4242424242424242").is_empty());
    assert!(scan("42424242424242424242").is_empty());
    assert!(scan("0.4242424242424242").is_empty());
}

#[test]
fn finds_ibans() {
    for iban in [
        "PL61109010140000071219812874",
        "PL61 1090 1014 0000 0712 1981 2874",
        "DE89370400440532013000",
        "GB82 WEST 1234 5698 7654 32",
    ] {
        let finding = only(&format!("pay to {iban} TODAY"));
        assert_eq!(finding.kind, Kind::Iban);
        assert_eq!(finding.preview, format!("{}••••", &iban[..2]));
    }
}

#[test]
fn ignores_invalid_ibans() {
    assert!(scan("PL61109010140000071219812875").is_empty());
    assert!(scan("DE8937040044053201300").is_empty());
    assert!(scan("ZZ89370400440532013000").is_empty());
}

#[test]
fn finds_pesel() {
    for number in ["44051401359", "02270803624"] {
        let finding = only(&format!("PESEL: {number}."));
        assert_eq!(finding.kind, Kind::Pesel);
        assert_eq!(finding.severity, Severity::High);
        assert_eq!(finding.preview, "••••");
    }
}

#[test]
fn ignores_invalid_pesel() {
    assert!(scan("44051401358").is_empty());
    assert!(scan("48123456789").is_empty());
    assert!(scan("00000000000").is_empty());
    assert!(scan("order_44051401359").is_empty());
}

#[test]
fn finds_nip_only_next_to_the_word() {
    for text in [
        "NIP: 5260250274",
        "nip 526-025-02-74",
        "NIP PL5260250274",
        r#"{"sellerNip": "5260250274"}"#,
        "seller_nip=5260250274",
    ] {
        let finding = only(text);
        assert_eq!(finding.kind, Kind::Nip);
        assert_eq!(finding.severity, Severity::Low);
    }
    assert!(scan("5260250274").is_empty());
    assert!(scan("snip 5260250274").is_empty());
    assert!(scan("NIP: 5260250275").is_empty());
}

#[test]
fn treats_the_same_number_in_two_formats_as_one() {
    let text = "4242424242424242 and 4242 4242 4242 4242";
    assert_eq!(scan(text).len(), 1);
}
