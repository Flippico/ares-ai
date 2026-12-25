use std::collections::HashMap;

/// For each name, tells whether another one looks the same but is spelled differently.
pub fn lookalikes(names: &[&str]) -> Vec<bool> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    for name in names {
        let spellings = groups.entry(shape(name)).or_default();
        let name = name.to_lowercase();
        if !spellings.contains(&name) {
            spellings.push(name);
        }
    }
    let has_other = |name: &&str| groups.get(&shape(name)).is_some_and(|all| all.len() > 1);
    names.iter().map(has_other).collect()
}

/// True when a word has both Latin letters and letters that only look Latin.
pub(crate) fn mixes_alphabets(text: &str) -> bool {
    let is_disguised = |c: char| !c.is_ascii() && plain(c) != c;
    let mut words = text.split('.');
    words.any(|word| word.contains(is_disguised) && !word.contains(is_foreign))
}

/// A letter that has no Latin twin shows that a word is really in another alphabet.
fn is_foreign(c: char) -> bool {
    let is_other_alphabet = matches!(c, '\u{0370}'..='\u{03FF}' | '\u{0400}'..='\u{052F}');
    is_other_alphabet && plain(c) == c
}

fn shape(name: &str) -> String {
    name.to_lowercase().chars().map(plain).collect()
}

/// Letters of other alphabets that look like a Latin one.
fn plain(c: char) -> char {
    match c {
        'а' | 'α' => 'a',
        'в' => 'b',
        'с' => 'c',
        'ԁ' => 'd',
        'е' | 'ё' | 'ε' => 'e',
        'ɡ' => 'g',
        'н' => 'h',
        'і' | 'ї' | 'ı' | 'ι' => 'i',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        '1' => 'l',
        'м' => 'm',
        'о' | 'ο' | '0' => 'o',
        'р' | 'ρ' => 'p',
        'ԛ' => 'q',
        'ѕ' => 's',
        'т' | 'τ' => 't',
        'υ' => 'u',
        'ν' => 'v',
        'ԝ' => 'w',
        'х' | 'χ' => 'x',
        'у' => 'y',
        _ => c,
    }
}
