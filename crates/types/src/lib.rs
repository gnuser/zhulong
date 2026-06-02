//! Core domain types for the Zhulong prediction-market engine.

mod balance;
mod checked_math;
mod ids;

pub use balance::{Balance, BalanceError};
pub use ids::{EventId, MarketId, OrderId, UserId};
