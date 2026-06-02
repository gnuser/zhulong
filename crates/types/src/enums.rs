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
