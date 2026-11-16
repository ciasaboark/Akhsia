//! The built-in list of currencies offered by the Currency number format.

/// One currency with the conventions used to write it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Currency {
    /// ISO 4217 code, also the stored identifier.
    pub(crate) code: &'static str,
    /// Name shown in the currency list.
    pub(crate) name: &'static str,
    /// Symbol written next to the number.
    pub(crate) symbol: &'static str,
    /// True when the symbol follows the number.
    pub(crate) suffix: bool,
    /// True when a no-break space separates symbol and number.
    pub(crate) spaced: bool,
    /// Conventional digits and separators for the currency.
    pub(crate) template: &'static str,
}

const fn currency(
    code: &'static str,
    name: &'static str,
    symbol: &'static str,
    suffix: bool,
    spaced: bool,
    template: &'static str,
) -> Currency {
    Currency { code, name, symbol, suffix, spaced, template }
}

/// Every currency the application offers, in the order shown to the user.
pub(crate) const CURRENCIES: &[Currency] = &[
    currency("USD", "US Dollar", "$", false, false, "#,##0.00"),
    currency("EUR", "Euro", "€", true, true, "#.##0,00"),
    currency("GBP", "Pound Sterling", "£", false, false, "#,##0.00"),
    currency("JPY", "Japanese Yen", "¥", false, false, "#,##0"),
    currency("CHF", "Swiss Franc", "CHF", false, true, "#'##0.00"),
    currency("CAD", "Canadian Dollar", "CA$", false, false, "#,##0.00"),
    currency("AUD", "Australian Dollar", "A$", false, false, "#,##0.00"),
    currency("NZD", "New Zealand Dollar", "NZ$", false, false, "#,##0.00"),
    currency("CNY", "Chinese Yuan", "CN¥", false, false, "#,##0.00"),
    currency("INR", "Indian Rupee", "₹", false, false, "#,##0.00"),
    currency("BRL", "Brazilian Real", "R$", false, true, "#.##0,00"),
    currency("MXN", "Mexican Peso", "MX$", false, false, "#,##0.00"),
    currency("KRW", "South Korean Won", "₩", false, false, "#,##0"),
    currency("PLN", "Polish Zloty", "zł", true, true, "# ##0,00"),
    currency("CZK", "Czech Koruna", "Kč", true, true, "# ##0,00"),
    currency("HUF", "Hungarian Forint", "Ft", true, true, "# ##0"),
    currency("DKK", "Danish Krone", "kr.", true, true, "#.##0,00"),
    currency("NOK", "Norwegian Krone", "kr", true, true, "# ##0,00"),
    currency("SEK", "Swedish Krona", "kr", true, true, "# ##0,00"),
    currency("ZAR", "South African Rand", "R", false, true, "# ##0,00"),
    currency("SGD", "Singapore Dollar", "S$", false, false, "#,##0.00"),
    currency("HKD", "Hong Kong Dollar", "HK$", false, false, "#,##0.00"),
    currency("TRY", "Turkish Lira", "₺", false, false, "#.##0,00"),
    currency("ILS", "Israeli Shekel", "₪", false, true, "#,##0.00"),
    currency("RUB", "Russian Ruble", "₽", true, true, "# ##0,00"),
    currency("AED", "UAE Dirham", "AED", false, true, "#,##0.00"),
    currency("SAR", "Saudi Riyal", "SAR", false, true, "#,##0.00"),
];

/// Looks a currency up by its ISO code.
pub(crate) fn find_currency(code: &str) -> Option<&'static Currency> {
    CURRENCIES.iter().find(|currency| currency.code == code)
}

#[cfg(test)]
mod tests {
    use super::{CURRENCIES, find_currency};
    use crate::formatting::number_template::{Decimal, NumberTemplate};

    fn render(code: &str, value: &str) -> String {
        let currency = find_currency(code).unwrap();
        NumberTemplate::parse(currency.template)
            .unwrap()
            .with_symbol(currency.symbol, currency.suffix, currency.spaced)
            .format(&Decimal::parse(value).unwrap())
    }

    #[test]
    fn every_currency_template_is_valid_and_codes_are_unique() {
        for currency in CURRENCIES {
            assert!(NumberTemplate::parse(currency.template).is_ok(), "{}", currency.code);
            assert_eq!(CURRENCIES.iter().filter(|other| other.code == currency.code).count(), 1);
        }
    }

    #[test]
    fn symbols_go_on_the_conventional_side() {
        assert_eq!(render("USD", "1234.5"), "$1,234.50");
        assert_eq!(render("USD", "-1234.5"), "-$1,234.50");
        assert_eq!(render("EUR", "1234.5"), "1.234,50\u{a0}€");
        assert_eq!(render("EUR", "-1234.5"), "-1.234,50\u{a0}€");
        assert_eq!(render("JPY", "1234.5"), "¥1,235");
        assert_eq!(render("CHF", "1234.5"), "CHF\u{a0}1'234.50");
        assert_eq!(render("SEK", "1234.5"), "1 234,50\u{a0}kr");
    }
}
