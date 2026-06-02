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
