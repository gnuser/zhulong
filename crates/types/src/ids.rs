use std::fmt;

/// Defines a `u64` newtype ID with the common derives and a `Display` impl.
macro_rules! define_id {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(pub u64);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

define_id!(OrderId);
define_id!(MarketId);
define_id!(UserId);
define_id!(EventId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_just_the_number() {
        assert_eq!(OrderId(42).to_string(), "42");
        assert_eq!(EventId(7).to_string(), "7");
    }

    #[test]
    fn equality_and_copy() {
        let a = MarketId(10);
        let b = a; // Copy, not move
        assert_eq!(a, b);
        assert_ne!(OrderId(1), OrderId(2));
    }

    #[test]
    fn usable_as_map_key() {
        use std::collections::HashMap;
        let mut m = HashMap::new();
        m.insert(UserId(1), "alice");
        m.insert(UserId(2), "bob");
        assert_eq!(m[&UserId(1)], "alice");
    }
}
