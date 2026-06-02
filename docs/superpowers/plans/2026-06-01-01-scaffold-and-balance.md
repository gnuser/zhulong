# Zhulong — Increment 1: Workspace Scaffold + the `Balance` Type

> **For agentic workers:** REQUIRED: Use superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Stand up the `zhulong` Cargo workspace from an empty directory and implement the first real piece of the account model — checked integer arithmetic and the `Balance` type — fully test-driven.

**Architecture:** `zhulong` is a single-process, WAL-backed, deterministic prediction-market engine. This increment only creates the workspace shell and the `types` crate's `Balance` (available/frozen funds, checked u64 math). No WAL, no engine, no async yet — those are later increments.

**Tech Stack:** Rust (nightly, edition 2024), `thiserror`. Strict clippy (`arithmetic_side_effects = deny`, `unwrap_used = warn`, pedantic/nursery) forces checked arithmetic in non-test code.

**Approach:** Build the account-model foundation test-first, in small, teachable commits.

---

## Chunk 1: Scaffold + Balance

### Task 1: Empty workspace that builds

**Files (all under `~/ai/zhulong/`):**
- Create: `Cargo.toml` (workspace root)
- Create: `rust-toolchain.toml`, `rustfmt.toml`, `.gitignore`, `README.md`, `LICENSE`
- Create: `crates/types/Cargo.toml`, `crates/types/src/lib.rs`

- [ ] **Step 1: Init the repo**

```bash
cd ~/ai/zhulong && git init
```

- [ ] **Step 2: Write root `Cargo.toml`**

```toml
[workspace]
resolver = "2"
members = ["crates/*"]

[workspace.package]
edition = "2024"

[workspace.dependencies]
thiserror = "2"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
nursery = { level = "warn", priority = -1 }
cast_possible_truncation = "deny"
cast_sign_loss = "deny"
arithmetic_side_effects = "deny"
unwrap_used = "warn"
```

- [ ] **Step 3: Write toolchain + format + ignore + license + readme**

`rust-toolchain.toml`:
```toml
[toolchain]
channel = "nightly"
components = ["rustfmt", "clippy"]
```

`rustfmt.toml`:
```toml
edition = "2024"
max_width = 100
use_field_init_shorthand = true
use_try_shorthand = true
```

`.gitignore`:
```
/target
```

`LICENSE` — MIT (placeholder default; swap if you prefer Apache-2.0/CC0). Use the standard MIT text with `Copyright (c) 2026 CJ`.

`README.md`:
```markdown
# Zhulong (烛龙)

A single-process, write-ahead-logged, **deterministic** prediction-market
engine in Rust — built from scratch, one step at a time, with every line of
code and every design decision open and free, no restrictions.

> 烛龙:视为昼,瞑为夜,不食不寝不息 —— a being whose output depends only on its
> own state. That is the engine: the same WAL replayed always yields the same
> state.

Companion to the tutorial series at https://cryptocj.org. Work in progress.
```

- [ ] **Step 4: Write the `types` crate skeleton**

`crates/types/Cargo.toml`:
```toml
[package]
name = "zhulong-types"
version = "0.1.0"
edition.workspace = true

[dependencies]
thiserror.workspace = true

[lints]
workspace = true
```

`crates/types/src/lib.rs`:
```rust
//! Core domain types for the Zhulong prediction-market engine.
```

- [ ] **Step 5: Verify the empty workspace builds**

Run: `cargo build --workspace`
Expected: compiles cleanly (one crate, no warnings).

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore: scaffold zhulong workspace (nightly, edition 2024, strict clippy)"
```

---

### Task 2: `checked_math` — the arithmetic the whole engine rests on

`arithmetic_side_effects = deny` forbids bare `+`/`-` on balances. Centralize the checked ops so every money operation funnels through them.

**Files:**
- Create: `crates/types/src/checked_math.rs`
- Modify: `crates/types/src/lib.rs` (add `mod checked_math;`)

- [ ] **Step 1: Write the failing tests**

Create `crates/types/src/checked_math.rs`:
```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MathError {
    #[error("insufficient: need {needed}, have {available}")]
    Insufficient { needed: u64, available: u64 },
    #[error("arithmetic overflow")]
    Overflow,
}

/// Checked subtract, returning `Insufficient` on underflow.
///
/// # Errors
/// Returns `Insufficient` if `current < amount`.
pub fn checked_sub(current: u64, amount: u64) -> Result<u64, MathError> {
    current.checked_sub(amount).ok_or(MathError::Insufficient {
        needed: amount,
        available: current,
    })
}

/// Checked add, returning `Overflow` on overflow.
///
/// # Errors
/// Returns `Overflow` if the sum exceeds `u64::MAX`.
pub fn checked_add(current: u64, amount: u64) -> Result<u64, MathError> {
    current.checked_add(amount).ok_or(MathError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_ok() {
        assert_eq!(checked_sub(100, 40).unwrap(), 60);
    }

    #[test]
    fn sub_underflow_is_insufficient() {
        let err = checked_sub(40, 100).unwrap_err();
        assert!(matches!(
            err,
            MathError::Insufficient { needed: 100, available: 40 }
        ));
    }

    #[test]
    fn add_ok() {
        assert_eq!(checked_add(100, 40).unwrap(), 140);
    }

    #[test]
    fn add_overflow() {
        assert!(matches!(
            checked_add(u64::MAX, 1).unwrap_err(),
            MathError::Overflow
        ));
    }
}
```

- [ ] **Step 2: Wire the module**

In `crates/types/src/lib.rs` add:
```rust
mod checked_math;
```

- [ ] **Step 3: Run tests**

Run: `cargo test -p zhulong-types checked_math`
Expected: PASS (4 tests).

- [ ] **Step 4: Commit**

```bash
git add crates/types
git commit -m "feat(types): checked_math (checked_sub/checked_add) for money ops"
```

---

### Task 3: `Balance` — available vs frozen funds

The account's money, split into spendable (`avail`) and reserved-by-open-orders (`order_frozen`). Private fields; the only way to change it is through methods that conserve `total` and never go negative.

**Files:**
- Create: `crates/types/src/balance.rs`
- Modify: `crates/types/src/lib.rs` (add `mod balance;` + re-export)

- [ ] **Step 1: Write `Balance` with its full test suite**

Create `crates/types/src/balance.rs`:
```rust
use std::fmt;

use thiserror::Error;

use crate::checked_math::{self, MathError};

#[derive(Debug, Error)]
pub enum BalanceError {
    #[error("insufficient funds: need {needed}, have {available}")]
    InsufficientFunds { needed: u64, available: u64 },
    #[error("arithmetic overflow")]
    Overflow,
}

impl From<MathError> for BalanceError {
    fn from(e: MathError) -> Self {
        match e {
            MathError::Insufficient { needed, available } => {
                Self::InsufficientFunds { needed, available }
            }
            MathError::Overflow => Self::Overflow,
        }
    }
}

/// A user's funds: `avail` is spendable, `order_frozen` is reserved by resting
/// bid orders. `total()` is conserved across lock/unlock.
#[derive(Debug, Clone)]
pub struct Balance {
    avail: u64,
    order_frozen: u64,
}

impl Balance {
    #[must_use]
    pub const fn new(initial: u64) -> Self {
        Self { avail: initial, order_frozen: 0 }
    }

    #[must_use]
    pub const fn avail(&self) -> u64 {
        self.avail
    }

    #[must_use]
    pub const fn frozen(&self) -> u64 {
        self.order_frozen
    }

    /// Returns `avail + order_frozen`.
    ///
    /// # Panics
    /// Panics if the sum overflows `u64` (indicates a bug).
    #[must_use]
    pub const fn total(&self) -> u64 {
        match self.avail.checked_add(self.order_frozen) {
            Some(t) => t,
            None => panic!("balance total overflow"),
        }
    }

    /// Increase available balance (deposit, trade proceeds).
    ///
    /// # Errors
    /// Returns `Overflow` if the result exceeds `u64::MAX`.
    pub fn credit(&mut self, amount: u64) -> Result<(), BalanceError> {
        self.avail = checked_math::checked_add(self.avail, amount)?;
        Ok(())
    }

    /// Decrease available balance (withdrawal).
    ///
    /// # Errors
    /// Returns `InsufficientFunds` if `avail < amount`.
    pub fn debit(&mut self, amount: u64) -> Result<(), BalanceError> {
        self.avail = checked_math::checked_sub(self.avail, amount)?;
        Ok(())
    }

    /// Move funds from available to frozen (bid order placement).
    ///
    /// # Errors
    /// Returns `InsufficientFunds` if `avail < amount`, or `Overflow` on frozen overflow.
    pub fn lock(&mut self, amount: u64) -> Result<(), BalanceError> {
        self.avail = checked_math::checked_sub(self.avail, amount)?;
        self.order_frozen = checked_math::checked_add(self.order_frozen, amount)?;
        Ok(())
    }

    /// Move funds from frozen back to available (order cancel).
    ///
    /// # Errors
    /// Returns `InsufficientFunds` if `frozen < amount`, or `Overflow` on avail overflow.
    pub fn unlock(&mut self, amount: u64) -> Result<(), BalanceError> {
        self.order_frozen = checked_math::checked_sub(self.order_frozen, amount)?;
        self.avail = checked_math::checked_add(self.avail, amount)?;
        Ok(())
    }

    /// Decrease frozen balance (order filled, funds spent).
    ///
    /// # Errors
    /// Returns `InsufficientFunds` if `frozen < amount`.
    pub fn spend_frozen(&mut self, amount: u64) -> Result<(), BalanceError> {
        self.order_frozen = checked_math::checked_sub(self.order_frozen, amount)?;
        Ok(())
    }
}

impl fmt::Display for Balance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Balance(avail={}, frozen={})", self.avail, self.order_frozen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_balance() {
        let b = Balance::new(100);
        assert_eq!(b.avail(), 100);
        assert_eq!(b.frozen(), 0);
        assert_eq!(b.total(), 100);
    }

    #[test]
    fn lock_and_unlock_conserves_total() {
        let mut b = Balance::new(100);
        b.lock(60).expect("lock");
        assert_eq!((b.avail(), b.frozen(), b.total()), (40, 60, 100));
        b.unlock(60).expect("unlock");
        assert_eq!((b.avail(), b.frozen(), b.total()), (100, 0, 100));
    }

    #[test]
    fn lock_insufficient_leaves_balance_unchanged() {
        let mut b = Balance::new(100);
        let err = b.lock(200).unwrap_err();
        assert!(matches!(
            err,
            BalanceError::InsufficientFunds { needed: 200, available: 100 }
        ));
        assert_eq!(b.avail(), 100);
    }

    #[test]
    fn unlock_insufficient() {
        let mut b = Balance::new(100);
        b.lock(50).expect("lock");
        assert!(matches!(
            b.unlock(100).unwrap_err(),
            BalanceError::InsufficientFunds { .. }
        ));
        assert_eq!(b.frozen(), 50);
    }

    #[test]
    fn credit_and_debit() {
        let mut b = Balance::new(100);
        b.credit(50).expect("credit");
        assert_eq!(b.avail(), 150);
        b.debit(30).expect("debit");
        assert_eq!(b.avail(), 120);
    }

    #[test]
    fn debit_insufficient() {
        let mut b = Balance::new(100);
        assert!(matches!(
            b.debit(200).unwrap_err(),
            BalanceError::InsufficientFunds { needed: 200, available: 100 }
        ));
        assert_eq!(b.avail(), 100);
    }

    #[test]
    fn spend_frozen_reduces_total() {
        let mut b = Balance::new(100);
        b.lock(60).expect("lock");
        b.spend_frozen(30).expect("spend");
        assert_eq!((b.frozen(), b.total()), (30, 70));
    }

    #[test]
    fn spend_frozen_insufficient() {
        let mut b = Balance::new(100);
        b.lock(60).expect("lock");
        assert!(matches!(
            b.spend_frozen(100).unwrap_err(),
            BalanceError::InsufficientFunds { .. }
        ));
        assert_eq!(b.frozen(), 60);
    }

    #[test]
    fn credit_overflow() {
        let mut b = Balance::new(u64::MAX);
        assert!(matches!(b.credit(1).unwrap_err(), BalanceError::Overflow));
    }

    #[test]
    fn lock_spend_unlock_sequence() {
        let mut b = Balance::new(1000);
        b.lock(300).expect("lock");
        b.spend_frozen(200).expect("spend");
        b.unlock(100).expect("unlock");
        assert_eq!((b.avail(), b.frozen(), b.total()), (800, 0, 800));
    }
}
```

- [ ] **Step 2: Wire the module + re-export**

In `crates/types/src/lib.rs`:
```rust
mod balance;
mod checked_math;

pub use balance::{Balance, BalanceError};
```

- [ ] **Step 3: Run tests**

Run: `cargo test -p zhulong-types`
Expected: PASS (4 checked_math + 10 balance = 14 tests).

- [ ] **Step 4: Clippy clean**

Run: `cargo clippy --workspace --all-targets`
Expected: no warnings on `balance.rs`/`checked_math.rs`/`lib.rs` (test `unwrap()` is `warn`-level and acceptable; the codebase convention allows it in tests).

- [ ] **Step 5: Commit**

```bash
git add crates/types
git commit -m "feat(types): Balance (avail/frozen) with checked, conserving ops"
```

---

## Done criteria

- `~/ai/zhulong` is a git repo with a building workspace (nightly, edition 2024, strict clippy).
- `zhulong-types` exposes `Balance` + `BalanceError`, 14 tests green.
- Clean, small commits that read as a chapter: scaffold → checked_math → Balance.

## Next increments (not in scope here — one small chapter each)

1. ID newtypes + domain enums (`OrderId`/`MarketId`/`UserId`/`EventId`, `OrderSide`/`MarketSide`/…).
2. `Position` (shares available/frozen), `Order`, `Account`.
3. `Command` + `EngineEvent` (with rkyv) — adds `rkyv`/`serde` to the `types` crate.

Each increment lands its commits, then we publish the matching blog chapter.
