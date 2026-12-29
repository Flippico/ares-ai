use ares_detect::{Finding, Kind, Severity, scan};

fn only(text: &str) -> Finding {
    let mut found = scan(text);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn finds_payment_cards() {
    for number in [
        "4539739182736459",
        "4539 7391 8273 6459",
        "5309-7391-8273-6454",
        "375973918273645",
        "3759 739182 73645",
        "6011739182736451",
    ] {
        let finding = only(&format!("card {number}, exp 12/30"));
        assert_eq!(finding.kind, Kind::PaymentCard);
        let last: String = number.chars().skip(number.len() - 4).collect();
        assert_eq!(finding.preview, format!("•••• {last}"));
    }
}

#[test]
fn ignores_numbers_that_are_not_cards() {
    assert!(scan("4539739182736458").is_empty());
    assert!(scan("1234567812345670").is_empty());
    assert!(scan("id-4539739182736459").is_empty());
    assert!(scan("45397391827364594539").is_empty());
    assert!(scan("0.4539739182736459").is_empty());
}

#[test]
fn finds_ibans() {
    for iban in [
        "PL60109024020000000647158392",
        "PL60 1090 2402 0000 0006 4715 8392",
        "DE77100500001273948265",
        "GB14 MIDL 4005 1572 8391 64",
    ] {
        let finding = only(&format!("pay to {iban} TODAY"));
        assert_eq!(finding.kind, Kind::Iban);
        assert_eq!(finding.preview, format!("{}••••", &iban[..2]));
    }
}

#[test]
fn ignores_invalid_ibans() {
    assert!(scan("PL60109024020000000647158393").is_empty());
    assert!(scan("DE7710050000127394826").is_empty());
    assert!(scan("ZZ77100500001273948265").is_empty());
}

#[test]
fn finds_pesel() {
    for number in ["90021463827", "02270803624"] {
        let finding = only(&format!("PESEL: {number}."));
        assert_eq!(finding.kind, Kind::Pesel);
        assert_eq!(finding.severity, Severity::High);
        assert_eq!(finding.preview, "••••");
    }
}

#[test]
fn ignores_invalid_pesel() {
    assert!(scan("90021463826").is_empty());
    assert!(scan("48123456789").is_empty());
    assert!(scan("00000000000").is_empty());
    assert!(scan("order_90021463827").is_empty());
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
    let text = "4539739182736459 and 4539 7391 8273 6459";
    assert_eq!(scan(text).len(), 1);
}

#[test]
fn ignores_the_public_samples() {
    for text in [
        "card 4242424242424242",
        "card 4242 4242 4242 4242",
        "card 4111-1111-1111-1111",
        "card 5555555555554444",
        "PESEL 44051401359",
        "NIP 123-456-32-18",
        "pay to GB82 WEST 1234 5698 7654 32 now",
        "pay to DE89370400440532013000 now",
        "PL61 1090 1014 0000 0712 1981 2874",
    ] {
        assert!(scan(text).is_empty(), "{text}");
        assert!(ares_detect::locate(text).is_empty(), "{text}");
    }
    // The sample keys of AWS.
    let id = ["AKIA", "IOSFODNN7", "EXAMPLE"].concat();
    let key = ["wJalrXUtnFEMI/K7MDENG/", "bPxRfiCY", "EXAMPLEKEY"].concat();
    let pair = format!("aws_access_key_id={id}\naws_secret_access_key={key}");
    assert!(scan(&pair).is_empty());
}

#[test]
fn finds_a_number_next_to_a_sample() {
    let text = "cards 4242424242424242 and 4539739182736459";
    let finding = only(text);
    assert_eq!(finding.preview, "•••• 6459");
}

#[test]
fn ignores_a_table_of_long_numbers() {
    assert!(
        scan("[\n    1859910466990425,\n    4539739182736459,\n    932731440258426,\n]").is_empty()
    );
    let cards = "[\"4539739182736459\", \"6011739182736451\"]";
    assert_eq!(scan(cards).len(), 2);
    assert_eq!(scan("4539739182736459, 6011739182736451").len(), 2);
}
