//! Number templates: exact decimal parsing and template based number formatting.
//!
//! Numbers are handled as decimal digit strings rather than `f64`, so wide values such as
//! `1231231234124.30` keep every digit. See `docs/data-format-templates.md` for the syntax.

/// A decimal number held as digit strings, so no precision is lost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decimal {
    /// Whether the value is below zero.
    pub(crate) negative: bool,
    /// Integer digits without leading zeros (`0` for none).
    pub(crate) int: String,
    /// Fraction digits without trailing zeros.
    pub(crate) frac: String,
}

impl Decimal {
    /// Parses plain decimal text such as `-12.50`, `.5` or `1.5e3`; anything else is `None`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (mantissa, exponent) = match rest.find(['e', 'E']) {
            Some(index) => {
                let exponent: i64 = rest[index + 1..].parse().ok()?;
                if exponent.abs() > 400 {
                    return None;
                }
                (&rest[..index], exponent)
            }
            None => (rest, 0),
        };
        let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if int_part.is_empty() && frac_part.is_empty() {
            return None;
        }
        if !int_part.bytes().all(|byte| byte.is_ascii_digit())
            || !frac_part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        let digits = format!("{int_part}{frac_part}");
        let point = int_part.len() as i64 + exponent;
        Some(Self::from_digits(negative, &digits, point))
    }

    /// Builds a decimal from digits and the number of digits that lie before the point.
    fn from_digits(negative: bool, digits: &str, point: i64) -> Self {
        let len = digits.len() as i64;
        let (int, frac) = if point <= 0 {
            ("0".to_string(), format!("{}{}", "0".repeat((-point) as usize), digits))
        } else if point >= len {
            (format!("{}{}", digits, "0".repeat((point - len) as usize)), String::new())
        } else {
            (digits[..point as usize].to_string(), digits[point as usize..].to_string())
        };
        let int = int.trim_start_matches('0');
        let int = if int.is_empty() { "0" } else { int };
        let frac = frac.trim_end_matches('0');
        let mut value = Self { negative, int: int.to_string(), frac: frac.to_string() };
        if value.is_zero() {
            value.negative = false;
        }
        value
    }

    /// Returns true for zero.
    pub(crate) fn is_zero(&self) -> bool {
        self.int == "0" && self.frac.is_empty()
    }

    /// Multiplies by ten to the power of `places` by moving the decimal point.
    pub(crate) fn shift_left_point(&self, places: usize) -> Self {
        let digits = format!("{}{}", self.int, self.frac);
        Self::from_digits(self.negative, &digits, self.int.len() as i64 + places as i64)
    }

    /// Rounds to `places` decimals, half away from zero. Negative zero becomes plain zero.
    pub(crate) fn round_to(&self, places: usize) -> Self {
        if self.frac.len() <= places {
            return self.clone();
        }
        let round_up = self.frac.as_bytes()[places] >= b'5';
        let mut digits: Vec<u8> = format!("{}{}", self.int, &self.frac[..places]).into_bytes();
        if round_up {
            let mut index = digits.len();
            loop {
                if index == 0 {
                    digits.insert(0, b'1');
                    break;
                }
                index -= 1;
                if digits[index] == b'9' {
                    digits[index] = b'0';
                } else {
                    digits[index] += 1;
                    break;
                }
            }
        }
        let digits = String::from_utf8(digits).unwrap_or_default();
        let int_len = digits.len() - places;
        Self::from_digits(self.negative, &digits, int_len as i64)
    }

    /// Returns the value as `i128` milliseconds-friendly parts: whole units and nine fraction digits.
    pub(crate) fn fraction_nanos(&self) -> u64 {
        let mut digits: String = self.frac.chars().take(9).collect();
        while digits.len() < 9 {
            digits.push('0');
        }
        digits.parse().unwrap_or(0)
    }
}

/// One formatted piece of a template section.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Section {
    prefix: String,
    suffix: String,
    int_min: usize,
    group_sep: Option<char>,
    group_size: usize,
    decimal_sep: Option<char>,
    frac_min: usize,
    frac_max: usize,
}

/// A parsed number template with an optional section for negative values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NumberTemplate {
    positive: Section,
    negative: Option<Section>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Literal(char),
    Zero,
    Hash,
    Separator(char),
}

impl NumberTemplate {
    /// Parses a template, returning a short reason when it is not valid.
    pub(crate) fn parse(template: &str) -> Result<Self, String> {
        let sections = split_sections(template)?;
        match sections.as_slice() {
            [positive] => Ok(Self { positive: parse_section(positive)?, negative: None }),
            [positive, negative] => Ok(Self {
                positive: parse_section(positive)?,
                negative: Some(parse_section(negative)?),
            }),
            _ => Err("a template can have at most two sections separated by ;".to_string()),
        }
    }

    /// Returns a copy with a currency symbol attached next to the number in every section.
    pub(crate) fn with_symbol(&self, symbol: &str, suffix: bool, spaced: bool) -> Self {
        let attach = |section: &Section| {
            let mut section = section.clone();
            let space = if spaced { "\u{a0}" } else { "" };
            if suffix {
                section.suffix = format!("{space}{symbol}{}", section.suffix);
            } else {
                section.prefix = format!("{}{symbol}{space}", section.prefix);
            }
            section
        };
        Self {
            positive: attach(&self.positive),
            negative: self.negative.as_ref().map(attach),
        }
    }

    /// Formats a value that has already been scaled (for example by 100 for percentages).
    pub(crate) fn format(&self, value: &Decimal) -> String {
        let mut negative = value.negative;
        let mut negative_section = self.negative.as_ref().filter(|_| negative);
        let mut section = negative_section.unwrap_or(&self.positive);
        let mut rounded = value.round_to(section.frac_max);
        if rounded.is_zero() && negative {
            // A value that rounds to zero is shown as plain zero, never as -0.
            negative = false;
            negative_section = None;
            section = &self.positive;
            rounded = value.round_to(section.frac_max);
        }
        let used_negative_section = negative_section.is_some();
        let int = if rounded.int == "0" && section.int_min == 0 { "" } else { rounded.int.as_str() };
        let mut int = format!("{}{int}", "0".repeat(section.int_min.saturating_sub(int.len())));
        let mut frac = rounded.frac.clone();
        while frac.len() < section.frac_min {
            frac.push('0');
        }
        if int.is_empty() && frac.is_empty() {
            int.push('0');
        }
        let int = match section.group_sep {
            Some(separator) => group_digits(&int, section.group_size, separator),
            None => int,
        };
        let mut output = String::new();
        if negative && !used_negative_section {
            output.push('-');
        }
        output.push_str(&section.prefix);
        output.push_str(&int);
        if !frac.is_empty() {
            output.push(section.decimal_sep.unwrap_or('.'));
            output.push_str(&frac);
        }
        output.push_str(&section.suffix);
        output
    }
}

/// Inserts `separator` between groups of `size` digits, counting from the right.
fn group_digits(digits: &str, size: usize, separator: char) -> String {
    if size == 0 {
        return digits.to_string();
    }
    let count = digits.chars().count();
    let mut output = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (count - index) % size == 0 {
            output.push(separator);
        }
        output.push(digit);
    }
    output
}

/// Splits on `;` that is not escaped, keeping escapes in place.
fn split_sections(template: &str) -> Result<Vec<String>, String> {
    let mut sections = vec![String::new()];
    let mut chars = template.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                let next = chars.next().ok_or("a template cannot end with \\")?;
                let current = sections.last_mut().ok_or("empty template")?;
                current.push('\\');
                current.push(next);
            }
            ';' => sections.push(String::new()),
            other => sections.last_mut().ok_or("empty template")?.push(other),
        }
    }
    Ok(sections)
}

/// Parses one section of a template.
fn parse_section(text: &str) -> Result<Section, String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        tokens.push(match ch {
            '\\' => Token::Literal(chars.next().ok_or("a template cannot end with \\")?),
            '0' => Token::Zero,
            '#' => Token::Hash,
            '.' | ',' | ' ' | '\u{a0}' | '\'' => Token::Separator(ch),
            other => Token::Literal(other),
        });
    }
    let is_placeholder = |token: &Token| matches!(token, Token::Zero | Token::Hash);
    let first = tokens
        .iter()
        .position(is_placeholder)
        .ok_or("the template needs at least one digit placeholder (0 or #)")?;
    let last = tokens.iter().rposition(is_placeholder).unwrap_or(first);
    let to_text = |tokens: &[Token]| -> String {
        tokens
            .iter()
            .map(|token| match token {
                Token::Literal(ch) | Token::Separator(ch) => *ch,
                Token::Zero => '0',
                Token::Hash => '#',
            })
            .collect()
    };
    let (prefix, suffix) = (to_text(&tokens[..first]), to_text(&tokens[last + 1..]));
    let region = &tokens[first..=last];
    if region.iter().any(|token| matches!(token, Token::Literal(_))) {
        return Err("text is not allowed between digit placeholders".to_string());
    }

    let positions = |wanted: char| -> Vec<usize> {
        region
            .iter()
            .enumerate()
            .filter(|(_, token)| **token == Token::Separator(wanted))
            .map(|(index, _)| index)
            .collect()
    };
    let (dots, commas) = (positions('.'), positions(','));
    let placeholders_after = |index: usize| region[index + 1..].iter().filter(|token| is_placeholder(token)).count();
    let decimal_index = match (dots.as_slice(), commas.as_slice()) {
        ([], []) => None,
        ([.., last_dot], [.., last_comma]) => {
            let (decimal, count) = if last_dot > last_comma { (*last_dot, dots.len()) } else { (*last_comma, commas.len()) };
            if count != 1 {
                return Err("only one decimal separator is allowed".to_string());
            }
            Some(decimal)
        }
        ([only], []) => Some(*only),
        ([], [only]) if placeholders_after(*only) != 3 => Some(*only),
        _ => None,
    };
    let decimal_sep = decimal_index.and_then(|index| match region[index] {
        Token::Separator(ch) => Some(ch),
        _ => None,
    });

    let grouping: Vec<usize> = region
        .iter()
        .enumerate()
        .filter(|(index, token)| matches!(token, Token::Separator(_)) && Some(*index) != decimal_index)
        .map(|(index, _)| index)
        .collect();
    if let Some(decimal) = decimal_index
        && grouping.iter().any(|index| *index > decimal)
    {
        return Err("a grouping separator cannot come after the decimal separator".to_string());
    }
    let group_chars: Vec<char> = grouping
        .iter()
        .filter_map(|index| match region[*index] {
            Token::Separator(ch) => Some(ch),
            _ => None,
        })
        .collect();
    if group_chars.windows(2).any(|pair| pair[0] != pair[1]) {
        return Err("grouping separators must all be the same character".to_string());
    }
    let (group_sep, group_size) = match grouping.last() {
        Some(last_group) => {
            let end = decimal_index.unwrap_or(region.len());
            let size = region[last_group + 1..end].iter().filter(|token| is_placeholder(token)).count();
            if size == 0 {
                return Err("a grouping separator must be followed by digit placeholders".to_string());
            }
            (group_chars.first().copied(), size)
        }
        None => (None, 0),
    };

    let int_end = decimal_index.unwrap_or(region.len());
    let int_min = region[..int_end].iter().filter(|token| **token == Token::Zero).count();
    let (frac_min, frac_max) = match decimal_index {
        Some(index) => (
            region[index + 1..].iter().filter(|token| **token == Token::Zero).count(),
            region[index + 1..].iter().filter(|token| is_placeholder(token)).count(),
        ),
        None => (0, 0),
    };
    Ok(Section { prefix, suffix, int_min, group_sep, group_size, decimal_sep, frac_min, frac_max })
}

#[cfg(test)]
mod tests {
    use super::{Decimal, NumberTemplate};

    fn fmt(template: &str, value: &str) -> String {
        NumberTemplate::parse(template).unwrap().format(&Decimal::parse(value).unwrap())
    }

    #[test]
    fn issue_examples_keep_minimum_digits_and_exact_decimals() {
        assert_eq!(fmt("00.00", "3.01"), "03.01");
        assert_eq!(fmt("00.00", "11.45"), "11.45");
        assert_eq!(fmt("00.00", "1231231234124.30"), "1231231234124.30");
        assert_eq!(fmt("00.00%", "3.01"), "03.01%");
        assert_eq!(fmt("00.0%", "3.04"), "03.0%");
    }

    #[test]
    fn exact_decimal_places_pad_and_round() {
        assert_eq!(fmt("0.00", "5"), "5.00");
        assert_eq!(fmt("0.00", "1.005"), "1.01");
        assert_eq!(fmt("0.00", "-1.005"), "-1.01");
        assert_eq!(fmt("0", "2.5"), "3");
        assert_eq!(fmt("0", "-2.5"), "-3");
        assert_eq!(fmt("0.00", "9.999"), "10.00");
    }

    #[test]
    fn optional_digits_drop_trailing_zeros() {
        assert_eq!(fmt("0.##", "1.50"), "1.5");
        assert_eq!(fmt("0.##", "2"), "2");
        assert_eq!(fmt("0.0#", "2"), "2.0");
    }

    #[test]
    fn grouping_and_decimal_separators_follow_the_template() {
        assert_eq!(fmt("#,##0.00", "1234567.891"), "1,234,567.89");
        assert_eq!(fmt("#.##0,00", "1234567.891"), "1.234.567,89");
        assert_eq!(fmt("# ##0,00", "1234567.891"), "1 234 567,89");
        assert_eq!(fmt("#'##0.00", "1234567.891"), "1'234'567.89");
        assert_eq!(fmt("#,##0", "1234567"), "1,234,567");
        assert_eq!(fmt("0,00", "1.5"), "1,50");
        assert_eq!(fmt("#,##0.00", "12"), "12.00");
    }

    #[test]
    fn negative_numbers_use_a_sign_or_the_negative_section() {
        assert_eq!(fmt("#,##0.00", "-1234.5"), "-1,234.50");
        assert_eq!(fmt("0.00;(0.00)", "-4.5"), "(4.50)");
        assert_eq!(fmt("0.00;(0.00)", "4.5"), "4.50");
        assert_eq!(fmt("$0.00", "-4.5"), "-$4.50");
    }

    #[test]
    fn a_negative_that_rounds_to_zero_has_no_sign() {
        assert_eq!(fmt("0.00", "-0.001"), "0.00");
        assert_eq!(fmt("0.00;(0.00)", "-0.001"), "0.00");
    }

    #[test]
    fn literal_text_and_escapes_are_kept() {
        assert_eq!(fmt("0.0 kg", "3"), "3.0 kg");
        assert_eq!(fmt("\\#0", "5"), "#5");
        assert_eq!(fmt("0\\%", "5"), "5%");
    }

    #[test]
    fn wide_values_keep_every_digit() {
        assert_eq!(
            fmt("#,##0.00", "123456789012345678901234567890.125"),
            "123,456,789,012,345,678,901,234,567,890.13"
        );
    }

    #[test]
    fn exponent_text_is_expanded() {
        assert_eq!(fmt("0.00", "1.5e3"), "1500.00");
        assert_eq!(fmt("0.0000", "2.5E-3"), "0.0025");
    }

    #[test]
    fn percent_style_scaling_is_done_by_moving_the_point() {
        let value = Decimal::parse("0.25").unwrap().shift_left_point(2);
        assert_eq!(NumberTemplate::parse("0%").unwrap().format(&value), "25%");
        let value = Decimal::parse("0.0125").unwrap().shift_left_point(2);
        assert_eq!(NumberTemplate::parse("0.00%").unwrap().format(&value), "1.25%");
    }

    #[test]
    fn invalid_templates_are_rejected() {
        for template in ["", "abc", "0 x 0", "0;0;0", "0\\", "0,0.0,0", "0.0 0"] {
            assert!(NumberTemplate::parse(template).is_err(), "{template:?} should be invalid");
        }
    }

    #[test]
    fn text_that_is_not_a_number_does_not_parse() {
        for text in ["", "abc", "1,234", "1.2.3", "NaN", "inf", "--1", "1e", "-"] {
            assert!(Decimal::parse(text).is_none(), "{text:?} should not parse");
        }
        assert!(Decimal::parse(" 12.5 ").is_some());
        assert!(Decimal::parse(".5").is_some());
    }
}
