//! Random IDs for new rolls, scans and variants (§9.6).

use halid_core::model::IdSource;

/// IDs from the operating system's random source.
#[derive(Clone, Copy, Debug, Default)]
pub struct RandomIds;

impl IdSource for RandomIds {
    fn hex(&mut self, digits: usize) -> String {
        let mut bytes = vec![0u8; digits.div_ceil(2)];
        getrandom::fill(&mut bytes).expect("the operating system's random source is available");
        let mut s: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        s.truncate(digits);
        s
    }
}

#[cfg(test)]
mod tests {
    use halid_core::model::RollId;

    use super::*;

    #[test]
    fn random_ids_have_the_right_shape_and_differ() {
        let a = RollId::generate(&mut RandomIds);
        let b = RollId::generate(&mut RandomIds);
        assert_ne!(a, b);
        assert_eq!(a.as_str().len(), 14);
        assert!(
            a.as_str()[2..]
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "{a}"
        );
        assert_eq!(RandomIds.hex(7).len(), 7);
    }
}
