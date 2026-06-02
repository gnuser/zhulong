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
