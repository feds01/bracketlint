//! Sets of names, such as the tags of a dialect, that a name is quick to look
//! up in.

use crate::keywords::Name;

/// The number of slots in a [NameSet], at least twice as many as the names in
/// the longest list, so that most names are in the slot that they hash to.
const SLOTS: usize = 128;

/// What the hash of a [Name] multiplies it by: 2⁶⁴ divided by the golden ratio,
/// an odd multiplier that spreads the bits of a hash well.
const MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;

/// Sorted names, e.g. the tags of a dialect, in a table that the hash of a
/// [Name] indexes, which is built at compile time, so that finding a name takes
/// about one comparison of two integers, rather than a binary search with a
/// call to `memcmp` at each step. A name that is too long to be a [Name] is
/// found by a binary search instead.
pub(crate) struct NameSet {
    /// The names, sorted.
    names: &'static [&'static str],

    /// Each name that is short enough to be a [Name], in the slot that it
    /// hashes to, or else the first free slot after it. A free slot holds the
    /// empty name, which isn't one of the names.
    slots: [Name; SLOTS],
}

impl NameSet {
    /// The set of `names`, which are sorted.
    pub(crate) const fn new(names: &'static [&'static str]) -> Self {
        assert!(names.len() * 2 <= SLOTS, "a name set has too few slots for its names");

        let mut slots = [Name(0); SLOTS];
        let mut index = 0;
        while index < names.len() {
            let name = Name::new(names[index]);
            if name.0 != Name::LONG.0 {
                let mut slot = Self::slot(name);
                while slots[slot].0 != 0 {
                    slot = (slot + 1) % SLOTS;
                }
                slots[slot] = name;
            }
            index += 1;
        }

        Self { names, slots }
    }

    /// The slot that `name` hashes to.
    const fn slot(name: Name) -> usize {
        let (low, high) = (name.0 as u64, (name.0 >> 64) as u64);
        let hash = (low ^ high.rotate_left(29)).wrapping_mul(MULTIPLIER);
        (hash >> (u64::BITS - SLOTS.trailing_zeros())) as usize
    }

    /// Whether `name` is one of the names.
    pub(crate) fn contains(&self, name: &str) -> bool {
        let packed = Name::new(name);
        if packed == Name::LONG {
            return self.names.binary_search(&name).is_ok();
        }

        let mut slot = Self::slot(packed);
        while self.slots[slot] != Name(0) {
            if self.slots[slot] == packed {
                return true;
            }
            slot = (slot + 1) % SLOTS;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::NameSet;

    #[test]
    fn each_name_is_found() {
        static NAMES: &[&str] = &["a", "date", "default", "default_if_none", "truncatewords_html"];
        static SET: NameSet = NameSet::new(NAMES);

        for name in NAMES {
            assert!(SET.contains(name), "{name:?}");
        }
        for name in ["", "b", "dat", "defaults", "default_if_nones", "truncatewords_htm"] {
            assert!(!SET.contains(name), "{name:?}");
        }
    }
}
