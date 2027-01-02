use unicode_normalization::UnicodeNormalization;

use crate::id::PREFIX;

/// The name of the floor, which parts can be placed on.
pub const FLOOR: &str = "ground";

/// Turns a visible name into an alias, such as `Old Señor's Chest` into `old-senor-s-chest`.
pub fn alias_of(name: &str) -> Result<String, String> {
    let alias = join_words(name);
    if alias.is_empty() {
        return Err(format!(
            "must have at least one letter or number, got {name:?}"
        ));
    }
    if alias == FLOOR {
        return Err(format!(
            "{name:?} gives the alias \"{FLOOR}\", which is the floor. Use another name"
        ));
    }
    Ok(alias)
}

/// Finds the alias that a reference means, such as `empuñadura` for `empunadura`.
///
/// An ID means only itself, so one of a deleted part never finds another.
pub fn meant_alias(reference: &str) -> Option<String> {
    (!reference.starts_with(PREFIX)).then(|| join_words(reference))
}

fn join_words(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .nfd()
        .filter(|c| !is_accent(*c))
        .collect();
    // Letters of other scripts must be whole again, or their marks would split the word.
    let composed: String = plain.nfc().collect();
    let words: Vec<&str> = composed
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.join("-")
}

/// Tells whether a text has the form of an alias. What counts as an accent may change with Unicode.
pub fn is_alias(text: &str) -> bool {
    text != FLOOR
        && text
            .split('-')
            .all(|word| !word.is_empty() && word.chars().all(char::is_alphanumeric))
}

/// Adds a number to an alias if it is taken, such as `chest-2`.
pub fn free_alias(alias: String, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(&alias) {
        return alias;
    }
    let mut number = 2;
    loop {
        let numbered = format!("{alias}-{number}");
        if !is_taken(&numbered) {
            return numbered;
        }
        number += 1;
    }
}

fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::alias_of;

    #[test]
    fn makes_an_alias_from_any_name() {
        let cases = [
            ("Cofre", "cofre"),
            ("TAPA", "tapa"),
            ("Cañón Ñandú", "canon-nandu"),
            // The same accents as separate characters, as macOS writes them.
            ("Can\u{303}o\u{301}n", "canon"),
            ("ÁÉÍÓÚ Ü", "aeiou-u"),
            ("  Pata   delantera\tizquierda ", "pata-delantera-izquierda"),
            ("Pata 1", "pata-1"),
            ("--Hoja_(vieja)!--", "hoja-vieja"),
            ("part_01", "part-01"),
            ("İstanbul", "istanbul"),
            ("Меч", "меч"),
            ("ガラス", "ガラス"),
            ("Ground 2", "ground-2"),
        ];
        for (name, alias) in cases {
            assert_eq!(alias_of(name).as_deref(), Ok(alias), "{name}");
        }
    }

    #[test]
    fn rejects_names_without_a_usable_alias() {
        for name in ["", "   ", "\t\n", "¡!", "---", "🗡️"] {
            let problem = alias_of(name).expect_err(name);
            assert!(problem.starts_with("must have at least one letter or number, got"));
        }
        for name in ["ground", "GROUND", " Gröund "] {
            let problem = alias_of(name).expect_err(name);
            assert!(problem.contains("which is the floor"));
        }
    }
}
