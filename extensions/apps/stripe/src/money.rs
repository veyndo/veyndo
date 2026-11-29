//! Exact conversion between the core's minor units with explicit scale and Stripe's per-currency amount unit; no float, no cents assumption, inexact values are refused.

/// Currencies Stripe charges in whole units.
const ZERO_DECIMAL: &[&str] = &[
    "BIF", "CLP", "DJF", "GNF", "JPY", "KMF", "KRW", "MGA", "PYG", "RWF", "VND", "VUV", "XAF",
    "XOF", "XPF",
];
/// Zero-decimal currencies Stripe still expects as two-decimal amounts that are multiples of 100.
const TWO_DECIMAL_WHOLE: &[&str] = &["ISK", "UGX"];
/// Currencies Stripe charges in thousandths whose last digit must be 0.
const THREE_DECIMAL: &[&str] = &["BHD", "JOD", "KWD", "OMR", "TND"];

/// The exponent of Stripe's API amount unit for an ISO 4217 code.
pub fn stripe_exponent(currency: &str) -> u32 {
    let c = currency.to_ascii_uppercase();
    if ZERO_DECIMAL.contains(&c.as_str()) {
        0
    } else if THREE_DECIMAL.contains(&c.as_str()) {
        3
    } else {
        2
    }
}

/// The ISO 4217 minor-unit scale the core uses for currencies Stripe reports (balances, payouts).
pub fn iso_scale(currency: &str) -> u32 {
    if TWO_DECIMAL_WHOLE.contains(&currency.to_ascii_uppercase().as_str()) {
        0
    } else {
        stripe_exponent(currency)
    }
}

fn pow10(n: u32) -> Option<i64> {
    10_i64.checked_pow(n)
}

/// The Stripe API amount for `amount` minor units of `currency` with the core's `scale`.
pub fn to_stripe(amount: i64, currency: &str, scale: u32) -> Result<i64, &'static str> {
    if amount < 0 || scale > 4 || currency.len() != 3 {
        return Err("Invalid amount or currency precision");
    }
    let exponent = stripe_exponent(currency);
    let value = if exponent >= scale {
        amount
            .checked_mul(pow10(exponent - scale).ok_or("Amount overflow")?)
            .ok_or("Amount overflow")?
    } else {
        let divisor = pow10(scale - exponent).ok_or("Amount overflow")?;
        if amount % divisor != 0 {
            return Err("Amount is finer than the currency unit Stripe accepts");
        }
        amount / divisor
    };
    let c = currency.to_ascii_uppercase();
    if (TWO_DECIMAL_WHOLE.contains(&c.as_str()) && value % 100 != 0)
        || (THREE_DECIMAL.contains(&c.as_str()) && value % 10 != 0)
    {
        return Err("Amount is finer than the currency unit Stripe accepts");
    }
    // Stripe's documented maximum for one charge amount (eight digits in the API unit is common; the field is 99,999,999,999 at most).
    if value > 99_999_999_999 {
        return Err("Amount exceeds the Stripe maximum");
    }
    Ok(value)
}

/// Rounds a Stripe amount down to a unit Stripe accepts for the currency (fees, never invoice amounts).
pub fn round_down(value: i64, currency: &str) -> i64 {
    let c = currency.to_ascii_uppercase();
    let unit = if TWO_DECIMAL_WHOLE.contains(&c.as_str()) {
        100
    } else if THREE_DECIMAL.contains(&c.as_str()) {
        10
    } else {
        1
    };
    value - value.rem_euclid(unit)
}

/// The core minor units for a Stripe API amount; refuses values the core scale cannot hold exactly.
pub fn from_stripe(value: i64, currency: &str, scale: u32) -> Result<i64, &'static str> {
    if value < 0 || scale > 4 {
        return Err("Invalid provider amount");
    }
    let exponent = stripe_exponent(currency);
    if exponent >= scale {
        let divisor = pow10(exponent - scale).ok_or("Amount overflow")?;
        if value % divisor != 0 {
            return Err("Provider amount is finer than the invoice currency precision");
        }
        Ok(value / divisor)
    } else {
        value
            .checked_mul(pow10(scale - exponent).ok_or("Amount overflow")?)
            .ok_or("Amount overflow")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_two_decimal_currencies_are_identity() {
        assert_eq!(to_stripe(1999, "EUR", 2), Ok(1999));
        assert_eq!(from_stripe(1999, "eur", 2), Ok(1999));
        assert_eq!(to_stripe(0, "USD", 2), Ok(0));
    }

    #[test]
    fn zero_and_three_decimal_currencies_keep_their_unit() {
        assert_eq!(to_stripe(7123, "JPY", 0), Ok(7123));
        assert_eq!(to_stripe(7120, "KWD", 3), Ok(7120));
        assert_eq!(from_stripe(7120, "KWD", 3), Ok(7120));
        // Stripe needs the last fils digit to be zero.
        assert!(to_stripe(7123, "KWD", 3).is_err());
    }

    #[test]
    fn backwards_compatible_two_decimal_whole_currencies_are_scaled_exactly() {
        assert_eq!(to_stripe(500, "ISK", 0), Ok(50_000));
        assert_eq!(from_stripe(50_000, "ISK", 0), Ok(500));
        assert!(from_stripe(50_050, "ISK", 0).is_err());
        assert!(to_stripe(5, "UGX", 2).is_err());
    }

    #[test]
    fn fees_round_down_to_a_chargeable_unit() {
        assert_eq!(round_down(333, "KWD"), 330);
        assert_eq!(round_down(12_345, "ISK"), 12_300);
        assert_eq!(round_down(49, "EUR"), 49);
    }

    #[test]
    fn a_finer_core_scale_must_divide_exactly() {
        assert_eq!(to_stripe(12_340, "EUR", 3), Ok(1234));
        assert!(to_stripe(12_345, "EUR", 3).is_err());
        assert_eq!(from_stripe(1234, "EUR", 3), Ok(12_340));
    }

    #[test]
    fn negative_overflowing_and_oversized_amounts_are_refused() {
        assert!(to_stripe(-1, "EUR", 2).is_err());
        assert!(to_stripe(i64::MAX, "ISK", 0).is_err());
        assert!(to_stripe(100_000_000_000, "EUR", 2).is_err());
        assert!(from_stripe(-5, "EUR", 2).is_err());
        assert!(to_stripe(1, "EURO", 2).is_err());
    }
}
