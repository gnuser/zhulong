//! Core domain types for the Zhulong prediction-market engine.

mod balance;
mod checked_math;
mod enums;
mod ids;

pub use balance::{Balance, BalanceError};
pub use enums::{EventResult, MarketSide, MarketStatus, OrderSide, OrderStatus, OrderType};
pub use ids::{EventId, MarketId, OrderId, UserId};
