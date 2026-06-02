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
