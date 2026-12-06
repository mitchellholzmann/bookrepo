use app::support::money;

#[test]
fn an_amount_is_read_as_cents() {
    assert_eq!(money::cents("5"), Some(500));
    assert_eq!(money::cents("7.5"), Some(750));
    assert_eq!(money::cents("7.05"), Some(705));
    assert_eq!(money::cents(" 12.00 "), Some(1200));
    assert_eq!(money::cents("0.99"), Some(99));
}

#[test]
fn a_comma_works_as_the_decimal_mark() {
    assert_eq!(money::cents("7,50"), Some(750));
}

#[test]
fn text_that_is_not_an_amount_is_refused() {
    for text in ["", "five", "-5", "5.123", "1,000.50", ".50", "5 euro", "99999999999"] {
        assert_eq!(money::cents(text), None, "{text}");
    }
}

#[test]
fn an_amount_is_written_with_its_currency() {
    assert_eq!(money::display(500, "eur"), "EUR 5.00");
    assert_eq!(money::display(1205, "usd"), "USD 12.05");
    assert_eq!(money::display(99, "gbp"), "GBP 0.99");
}

#[test]
fn a_price_is_an_amount_the_site_takes_in_one_payment() {
    assert_eq!(money::price("1"), Some(100));
    assert_eq!(money::price("9999.99"), Some(999_999));
    assert_eq!(money::price("0.99"), None);
    assert_eq!(money::price("10000"), None);
    assert_eq!(money::price("five"), None);
}
