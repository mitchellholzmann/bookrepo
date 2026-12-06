use std::ops::RangeInclusive;

/// The lowest and the highest amount the site takes in one payment, in cents.
pub const PRICES: RangeInclusive<u32> = 100..=999_999;

/// Reads an amount the way a person types it, such as "5", "7.5" or "7,50", as cents.
pub fn cents(amount: &str) -> Option<u32> {
    let amount = amount.trim().replace(',', ".");
    let (whole, fraction) = amount.split_once('.').unwrap_or((&amount, ""));
    let digits = |part: &str| part.chars().all(|character| character.is_ascii_digit());

    if whole.is_empty() || fraction.len() > 2 || !digits(whole) || !digits(fraction) {
        return None;
    }

    let cents = format!("{fraction:0<2}").parse().ok()?;

    whole.parse::<u32>().ok()?.checked_mul(100)?.checked_add(cents)
}

/// Reads a typed amount as cents, when it is an amount the site takes in one payment.
pub fn price(amount: &str) -> Option<u32> {
    cents(amount).filter(|cents| PRICES.contains(cents))
}

/// An amount in cents as it is written in an email, such as "EUR 7.50".
pub fn display(cents: u32, currency: &str) -> String {
    format!("{} {}.{:02}", currency.to_uppercase(), cents / 100, cents % 100)
}
