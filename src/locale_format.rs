//! Writes numbers the way the user's locale does, such as `9,999` or `9.999`.

use num_format::{SystemLocale, ToFormattedString};

thread_local! {
    /// The system locale, read once per thread; `None` when it cannot be read.
    static LOCALE: Option<SystemLocale> = SystemLocale::default().ok();
}

/// Formats a whole number with the user's thousands separator.
///
/// Falls back to plain digits when the locale cannot be read.
pub(crate) fn format_count(number: usize) -> String {
    LOCALE.with(|locale| match locale {
        Some(locale) => (number as u64).to_formatted_string(locale),
        None => number.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::format_count;

    #[test]
    fn small_numbers_have_no_separator() {
        assert_eq!(format_count(7), "7");
        assert_eq!(format_count(999), "999");
    }

    #[test]
    fn large_numbers_keep_their_digits_in_order() {
        let digits: String = format_count(1_234_567).chars().filter(char::is_ascii_digit).collect();
        assert_eq!(digits, "1234567");
    }
}
