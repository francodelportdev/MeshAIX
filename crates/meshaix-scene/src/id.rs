/// The start of every ID. An alias never has it, because it has no underscores.
pub const PREFIX: &str = "part_";
/// Crockford's base 32, without letters that look like numbers.
const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LENGTH: usize = 8;

/// Makes an ID that `is_taken` does not know, such as `part_01JG7M9Q`.
pub fn new_id(is_taken: impl Fn(&str) -> bool) -> Result<String, getrandom::Error> {
    loop {
        let id = random_id()?;
        if !is_taken(&id) {
            return Ok(id);
        }
    }
}

/// Tells whether a text could have been made by `new_id`.
pub fn is_id(text: &str) -> bool {
    text.strip_prefix(PREFIX).is_some_and(|digits| {
        digits.len() == LENGTH && digits.bytes().all(|digit| DIGITS.contains(&digit))
    })
}

fn random_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; LENGTH];
    getrandom::fill(&mut bytes)?;
    let digits = bytes.map(|byte| char::from(DIGITS[usize::from(byte) % DIGITS.len()]));
    Ok(PREFIX.chars().chain(digits).collect())
}
