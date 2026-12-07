use crate::libraries::{CoreError, Result};

pub struct RecoveryKey;

impl RecoveryKey {
    const ALPHABET: &'static [u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    pub const GROUPS: usize = 5;
    pub const GROUP_LEN: usize = 5;

    pub fn generate() -> Result<String> {
        let mut bytes = [0u8; Self::GROUPS * Self::GROUP_LEN];
        getrandom::fill(&mut bytes).map_err(|e| CoreError::Crypto(e.to_string()))?;
        let chars: Vec<char> = bytes
            .iter()
            .map(|b| Self::ALPHABET[(*b as usize) % Self::ALPHABET.len()] as char)
            .collect();
        Ok(chars
            .chunks(Self::GROUP_LEN)
            .map(|c| c.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("-"))
    }

    pub fn normalize(key: &str) -> String {
        key.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect()
    }

    pub fn is_well_formed(normalized: &str) -> bool {
        normalized.len() == Self::GROUPS * Self::GROUP_LEN
    }
}
