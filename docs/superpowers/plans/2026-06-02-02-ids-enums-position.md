# Zhulong — Increment 2: IDs, Enums, and Position

> **For agentic workers:** REQUIRED: Use superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Lay down the rest of the domain vocabulary in `crates/types`: typed IDs, the core enums, and `Position` (the shares counterpart of `Balance`).

**Architecture:** Pure data types, no new dependencies. IDs are `u64` newtypes (so the compiler can't confuse an `OrderId` with a `UserId`). Enums are plain labels. `Position` mirrors `Balance` — available vs frozen, conserving, checked arithmetic — but counts shares instead of cash. Serialization derives (`serde`/`rkyv`) are deliberately **not** added yet; they arrive in the increment that first serializes a command to the WAL.

**Tech Stack:** Rust (nightly, edition 2024), `thiserror`. Same strict clippy as increment 1.

**Approach:** Test-first, one small commit per type group.

---

## Chunk 1: vocabulary + Position

### Task 1: Typed IDs

Four `u64` newtypes. Wrapping them in distinct types means `fn(order: OrderId, user: UserId)` can't be called with the arguments swapped — the compiler rejects it. A small macro keeps them DRY.

**Files:**
- Create: `crates/types/src/ids.rs`
- Modify: `crates/types/src/lib.rs` (add `mod ids;` + re-export)

- [ ] **Step 1: Write `ids.rs` with the macro and tests**

```rust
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
```

- [ ] **Step 2: Wire the module**

In `crates/types/src/lib.rs` add `mod ids;` and `pub use ids::{EventId, MarketId, OrderId, UserId};`

- [ ] **Step 3: Run tests**

Run: `cargo test -p zhulong-types ids`
Expected: PASS (3 tests).

- [ ] **Step 4: Commit**

```bash
git add crates/types
git commit -m "feat(types): typed u64 IDs (OrderId/MarketId/UserId/EventId)"
```

---

### Task 2: Domain enums

The fixed vocabulary of labels the engine speaks in. Plain enums, no logic yet.

**Files:**
- Create: `crates/types/src/enums.rs`
- Modify: `crates/types/src/lib.rs`

- [ ] **Step 1: Write `enums.rs`**

```rust
/// Which side of the book an order sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSide {
    Bid,
    Ask,
}

/// Limit (rest at a price) vs Market (take whatever's available).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderType {
    Limit,
    Market,
}

/// Which outcome token an order is denominated in. NO orders get normalized
/// onto the YES book later; this records what the user actually asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketSide {
    Yes,
    No,
}

/// Lifecycle of a market.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketStatus {
    Active,
    Resolved,
    Cancelled,
}

/// Lifecycle of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    Open,
    PartiallyFilled,
    Filled,
    Cancelled,
}

/// How a resolved event paid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResult {
    Yes,
    No,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_are_copy_and_comparable() {
        let s = OrderSide::Bid;
        let t = s; // Copy
        assert_eq!(s, t);
        assert_ne!(OrderSide::Bid, OrderSide::Ask);
        assert_ne!(MarketSide::Yes, MarketSide::No);
        assert_eq!(OrderStatus::Open, OrderStatus::Open);
    }
}
```

- [ ] **Step 2: Wire the module**

In `lib.rs` add `mod enums;` and
`pub use enums::{EventResult, MarketSide, MarketStatus, OrderSide, OrderStatus, OrderType};`

- [ ] **Step 3: Run tests**

Run: `cargo test -p zhulong-types enums`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/types
git commit -m "feat(types): core domain enums (sides, types, statuses, result)"
```

---

### Task 3: `Position` — shares, available vs frozen

The same shape as `Balance`, but for shares: `available` can be sold or locked into ask orders; `frozen` is reserved by resting asks. Conserving, checked, private fields — money-safety discipline applied to shares. Reuses `checked_math` from increment 1.

**Files:**
- Create: `crates/types/src/position.rs`
- Modify: `crates/types/src/lib.rs`

- [ ] **Step 1: Write `position.rs` with its tests**

```rust
use std::fmt;

use thiserror::Error;

use crate::checked_math::{self, MathError};

#[derive(Debug, Error)]
pub enum PositionError {
    #[error("insufficient shares: need {needed}, have {available}")]
    InsufficientShares { needed: u64, available: u64 },
    #[error("arithmetic overflow")]
    Overflow,
}

impl From<MathError> for PositionError {
    fn from(e: MathError) -> Self {
        match e {
            MathError::Insufficient { needed, available } => {
                Self::InsufficientShares { needed, available }
            }
            MathError::Overflow => Self::Overflow,
        }
    }
}

/// A user's holding in one market: `available` shares can be sold or locked
/// into ask orders; `frozen` shares are reserved by resting asks. `total()`
/// is conserved across lock/unlock.
#[derive(Debug, Clone)]
pub struct Position {
    available: u64,
    frozen: u64,
}

impl Position {
    #[must_use]
    pub const fn new(initial: u64) -> Self {
        Self { available: initial, frozen: 0 }
    }

    #[must_use]
    pub const fn available(&self) -> u64 {
        self.available
    }

    #[must_use]
    pub const fn frozen(&self) -> u64 {
        self.frozen
    }

    /// Returns `available + frozen`.
    ///
    /// # Panics
    /// Panics if the sum overflows `u64` (indicates a bug).
    #[must_use]
    pub const fn total(&self) -> u64 {
        match self.available.checked_add(self.frozen) {
            Some(t) => t,
            None => panic!("position total overflow"),
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.available == 0 && self.frozen == 0
    }

    /// Increase available shares (buyer receives shares on a fill).
    ///
    /// # Errors
    /// Returns `Overflow` if the result exceeds `u64::MAX`.
    pub fn add(&mut self, qty: u64) -> Result<(), PositionError> {
        self.available = checked_math::checked_add(self.available, qty)?;
        Ok(())
    }

    /// Move shares from available to frozen (ask order placement).
    ///
    /// # Errors
    /// Returns `InsufficientShares` if `available < qty`.
    pub fn lock(&mut self, qty: u64) -> Result<(), PositionError> {
        self.available = checked_math::checked_sub(self.available, qty)?;
        self.frozen = checked_math::checked_add(self.frozen, qty)?;
        Ok(())
    }

    /// Move shares from frozen back to available (order cancel).
    ///
    /// # Errors
    /// Returns `InsufficientShares` if `frozen < qty`.
    pub fn unlock(&mut self, qty: u64) -> Result<(), PositionError> {
        self.frozen = checked_math::checked_sub(self.frozen, qty)?;
        self.available = checked_math::checked_add(self.available, qty)?;
        Ok(())
    }

    /// Decrease frozen shares (shares sold on a fill).
    ///
    /// # Errors
    /// Returns `InsufficientShares` if `frozen < qty`.
    pub fn spend_frozen(&mut self, qty: u64) -> Result<(), PositionError> {
        self.frozen = checked_math::checked_sub(self.frozen, qty)?;
        Ok(())
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Position(available={}, frozen={})", self.available, self.frozen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_empty() {
        let p = Position::new(100);
        assert_eq!((p.available(), p.frozen(), p.total()), (100, 0, 100));
        assert!(!p.is_empty());
        assert!(Position::new(0).is_empty());
    }

    #[test]
    fn add_shares() {
        let mut p = Position::new(0);
        p.add(50).expect("add");
        assert_eq!(p.available(), 50);
    }

    #[test]
    fn lock_and_unlock_conserves_total() {
        let mut p = Position::new(100);
        p.lock(60).expect("lock");
        assert_eq!((p.available(), p.frozen(), p.total()), (40, 60, 100));
        p.unlock(60).expect("unlock");
        assert_eq!((p.available(), p.frozen(), p.total()), (100, 0, 100));
    }

    #[test]
    fn lock_insufficient_leaves_position_unchanged() {
        let mut p = Position::new(100);
        assert!(matches!(
            p.lock(200).unwrap_err(),
            PositionError::InsufficientShares { needed: 200, available: 100 }
        ));
        assert_eq!(p.available(), 100);
    }

    #[test]
    fn spend_frozen_reduces_total() {
        let mut p = Position::new(100);
        p.lock(60).expect("lock");
        p.spend_frozen(30).expect("spend");
        assert_eq!((p.frozen(), p.total()), (30, 70));
    }

    #[test]
    fn spend_frozen_insufficient() {
        let mut p = Position::new(100);
        p.lock(60).expect("lock");
        assert!(matches!(
            p.spend_frozen(100).unwrap_err(),
            PositionError::InsufficientShares { .. }
        ));
        assert_eq!(p.frozen(), 60);
    }

    #[test]
    fn add_overflow() {
        let mut p = Position::new(u64::MAX);
        assert!(matches!(p.add(1).unwrap_err(), PositionError::Overflow));
    }

    #[test]
    fn lock_spend_unlock_sequence() {
        let mut p = Position::new(100);
        p.lock(40).expect("lock");
        p.spend_frozen(25).expect("spend");
        p.unlock(15).expect("unlock");
        assert_eq!((p.available(), p.frozen(), p.total()), (75, 0, 75));
    }
}
```

- [ ] **Step 2: Wire the module**

In `lib.rs` add `mod position;` and `pub use position::{Position, PositionError};`

- [ ] **Step 3: Run tests + clippy**

Run: `cargo test -p zhulong-types`
Expected: PASS (increment 1's 14 + IDs 3 + enums 1 + position 7 = 25).
Run: `cargo clippy --workspace --all-targets`
Expected: clean (test `unwrap()` is the accepted `warn`-level convention).

- [ ] **Step 4: Commit**

```bash
git add crates/types
git commit -m "feat(types): Position (shares, available/frozen, checked, conserving)"
```

---

## Done criteria

- `crates/types` exposes `OrderId`/`MarketId`/`UserId`/`EventId`, the six core enums, and `Position` + `PositionError`.
- `cargo test -p zhulong-types` green (≈25 tests); `cargo clippy --workspace --all-targets` clean.
- No new dependencies — still just `thiserror`.

## Notes for later increments (not in scope)

- `serde` (gateway JSON) and `rkyv` (WAL serialization) derives get added to IDs/enums in the increment that first needs them — with the narrative "now we serialize, so now we add the dep."
- `SettlementType` (the YES/NO settlement matrix) belongs with the matching/settlement increment, where its logic is actually used.
- `Order` and `Account` come next, composing these pieces.
