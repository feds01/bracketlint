//! Suggesting the name that was likely meant by one that doesn't exist.

use rapidfuzz::distance::osa;

/// The name of `names` that is closest to `name`, if it is close enough to be
/// what was meant: one edit for every four letters of `name`, so that `upcse`
/// is `upcase`, but `pluralize` isn't `urlize`. Of names that are as close, the
/// first is picked.
///
/// The edits are those of the optimal string alignment distance, which is the
/// Levenshtein distance, but with a swap of two letters next to each other as
/// one edit rather than two, as it is a common typo. The names are compared by
/// their bytes, as the names in templates are mostly ASCII.
pub fn closest<'n>(name: &str, names: impl IntoIterator<Item = &'n str>) -> Option<&'n str> {
    let most = name.len() / 4;
    if most == 0 {
        return None;
    }

    let letters = letters_of(name);
    let at_most = osa::Args::default().score_cutoff(most);

    names
        .into_iter()
        // Most names are so far from `name` that their lengths or letters show
        // it, which is quicker than measuring the distance: an edit changes the
        // length by at most one, adds at most one letter, and takes at most one
        // away.
        .filter(|other| other.len().abs_diff(name.len()) <= most)
        .filter(|other| {
            let others = letters_of(other);
            let (added, taken) = (others & !letters, letters & !others);
            added.count_ones().max(taken.count_ones()) as usize <= most
        })
        .filter_map(|other| {
            let edits = osa::distance_with_args(name.bytes(), other.bytes(), &at_most)?;
            Some((edits, other))
        })
        .min_by_key(|&(edits, _)| edits)
        .map(|(_, other)| other)
}

/// The letters that `name` has, as a set with a bit for each. Bytes that are 64
/// apart share a bit, which can only make two names look closer than they are.
fn letters_of(name: &str) -> u64 {
    name.bytes().fold(0, |letters, byte| letters | 1 << (byte % 64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_a_name_that_is_close_enough() {
        let filters = ["downcase", "upcase", "urlize"];
        assert_eq!(closest("upcse", filters), Some("upcase"), "a letter is missing");
        assert_eq!(closest("upccase", filters), Some("upcase"), "a letter is added");
        assert_eq!(closest("upcose", filters), Some("upcase"), "a letter is changed");
        assert_eq!(closest("upcaes", filters), Some("upcase"), "two letters are swapped");

        assert_eq!(closest("pluralize", filters), None, "three edits are too many");
        assert_eq!(closest("cut", ["cat"]), None, "the name is too short for an edit");
    }

    #[test]
    fn suggests_the_closest_name() {
        assert_eq!(closest("date_tme", ["date_tmes", "date_time"]), Some("date_tmes"));
        assert_eq!(closest("truncatwords", ["truncate", "truncatewords"]), Some("truncatewords"));
    }
}
