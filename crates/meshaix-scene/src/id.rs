/// The start of every ID. An alias never has it, because it has no underscores.
const PREFIX: &str = "part_";
/// Crockford's base 32, without letters that look like numbers.
const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Makes an ID that `is_taken` does not know, such as `part_01JG7M9Q`.
pub fn new_id(is_taken: impl Fn(&str) -> bool) -> Result<String, getrandom::Error> {
    loop {
        let id = random_id()?;
        if !is_taken(&id) {
            return Ok(id);
        }
    }
}

fn random_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes)?;
    let digits = bytes.map(|byte| char::from(DIGITS[usize::from(byte) % DIGITS.len()]));
    Ok(PREFIX.chars().chain(digits).collect())
}
