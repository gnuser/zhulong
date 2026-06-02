//! Typed IDs for the engine's domain objects.
//!
//! Each ID is a `u64` *newtype* — a one-field wrapper around a `u64` — rather
//! than a bare `u64`. That way the compiler keeps them apart: it won't let you
//! pass a `UserId` where an `OrderId` is expected, even though both are just a
//! number underneath. The four ID types are identical in shape, so instead of
//! writing the same code four times we stamp them out with a small macro.

use std::fmt;

/// Generates a `u64` newtype ID named `$name`, with the standard derives and a
/// `Display` impl that prints just the inner number.
///
/// For example, `define_id!(OrderId);` expands at compile time into a full
/// `struct OrderId(pub u64)` plus its `impl fmt::Display` — exactly as if you
/// had written both out by hand.
macro_rules! define_id {
    // The rule: match one identifier (e.g. `OrderId`) and bind it as `$name`;
    // every `$name` in the body below is replaced with it on expansion.
    ($name:ident) => {
        // Derived traits, in order: printable for debugging (Debug), cheap to
        // copy since it's just a u64 (Clone + Copy), comparable with `==`
        // (PartialEq + Eq), and usable as a HashMap key (Hash).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(pub u64); // tuple struct: the wrapped value is `.0`

        // Display so `OrderId(42).to_string()` is "42", not "OrderId(42)".
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

// Each call stamps out one complete ID type from the template above.
define_id!(OrderId); // an order
define_id!(MarketId); // a market (one order book)
define_id!(UserId); // a user / account
define_id!(EventId); // an event (owns one or more markets)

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
        let b = a; // Copy, not move — `a` is still usable below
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
