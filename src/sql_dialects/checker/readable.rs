use std::borrow::Cow;

use super::super::Checker;

impl Checker {
    /// `sql` as the parser can read it. What the parser has no rules for is replaced by something of the same length, so
    /// that the places of mistakes stay right.
    pub(crate) fn readable(self, sql: &str) -> Cow<'_, str> {
        let marks: &[u8] = match self {
            Self::Access => b"#",
            Self::Filemaker => b"{",
            Self::Informix => b"{:",
            Self::Db2 | Self::Hana => return without_ending(sql),
            _ => return Cow::Borrowed(sql),
        };
        if !sql.bytes().any(|byte| marks.contains(&byte)) {
            return Cow::Borrowed(sql);
        }
        let mut text = sql.as_bytes().to_vec();
        let find = |from: usize, end: &str| sql.get(from..).and_then(|rest| rest.find(end)).map_or(sql.len(), |at| from + at);
        let mut blank = |range: std::ops::Range<usize>| text[range].iter_mut().filter(|byte| **byte != b'\n').for_each(|byte| *byte = b' ');
        let mut replaced = Vec::new();
        let mut at = 0;
        while at < sql.len() {
            let left = &sql.as_bytes()[at..];
            at = match left[0] {
                quote @ (b'\'' | b'"' | b'`') => find(at + 1, char::from(quote).encode_utf8(&mut [0; 4])) + 1,
                b'[' if self == Self::Access => find(at, "]") + 1,
                b'-' if left.starts_with(b"--") => find(at, "\n"),
                b'/' if left.starts_with(b"/*") => find(at + 2, "*/") + 2,
                // A date: #2026-01-31#
                b'#' if self == Self::Access => {
                    let end = find(at + 1, "#");
                    let is_date = end < sql.len() && sql[at + 1..end].bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-/:, .".contains(&byte));
                    if is_date {
                        replaced.extend([(at, b'\''), (end, b'\'')]);
                        end + 1
                    } else {
                        at + 1
                    }
                }
                // A date: {d '2026-01-31'}
                b'{' if self == Self::Filemaker => {
                    let word = left[1..].iter().take_while(|byte| byte.is_ascii_alphabetic()).count();
                    let end = find(at, "}");
                    if word > 0 && end < sql.len() {
                        blank(at..at + 1 + word);
                        blank(end..end + 1);
                    }
                    at + 1 + word
                }
                // A comment.
                b'{' if self == Self::Informix => {
                    let end = (find(at, "}") + 1).min(sql.len());
                    blank(at..end);
                    end
                }
                // database:table
                b':' if self == Self::Informix && left.get(1).is_some_and(|next| next.is_ascii_alphabetic()) && at > 0 && sql.as_bytes()[at - 1].is_ascii_alphanumeric() => {
                    replaced.push((at, b'.'));
                    at + 1
                }
                _ => at + 1,
            };
        }
        for (at, byte) in replaced {
            text[at] = byte;
        }
        String::from_utf8(text).map_or(Cow::Borrowed(sql), Cow::Owned)
    }
}

/// `sql` without what the parser expects something else after than Db2 and SAP HANA have there.
fn without_ending(sql: &str) -> Cow<'_, str> {
    let query = sql.trim_end_matches(|value: char| value.is_whitespace() || value == ';');
    for ending in [["FOR", "READ", "ONLY"].as_slice(), &["FOR", "FETCH", "ONLY"], &["FOR", "JSON"], &["FOR", "XML"]] {
        let start = ending.iter().rev().try_fold(query, |left, word| {
            let left = left.trim_end();
            let start = left.len().checked_sub(word.len()).filter(|start| left.is_char_boundary(*start))?;
            let is_word = left[start..].eq_ignore_ascii_case(word) && left[..start].ends_with(char::is_whitespace);
            is_word.then(|| &left[..start])
        });
        if let Some(start) = start.map(str::len) {
            let blank: String = sql[start..query.len()].chars().map(|value| if value == '\n' { '\n' } else { ' ' }).collect();
            return Cow::Owned(format!("{}{blank}{}", &sql[..start], &sql[query.len()..]));
        }
    }
    Cow::Borrowed(sql)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_parser_cannot_read_is_replaced_in_place() {
        for (checker, sql, expected) in [
            (Checker::Access, "SELECT '#1#', [a#], #1/31/2026# FROM é", "SELECT '#1#', [a#], '1/31/2026' FROM é"),
            (Checker::Access, "SELECT #a; 'b'#", "SELECT #a; 'b'#"),
            (Checker::Filemaker, "SELECT {d '2026-01-31'}, '{d x}'", "SELECT    '2026-01-31' , '{d x}'"),
            (Checker::Informix, "SELECT {it's\né} a FROM shop:orders -- {", "SELECT      \n    a FROM shop.orders -- {"),
            (Checker::Informix, "SELECT x::int, ':a:b' FROM a", "SELECT x::int, ':a:b' FROM a"),
            (Checker::Informix, "SELECT {a", "SELECT   "),
            (Checker::Db2, "SELECT a FROM b for  read\nonly;", "SELECT a FROM b          \n    ;"),
            (Checker::Hana, "SELECT 'x FOR JSON'", "SELECT 'x FOR JSON'"),
            (Checker::Hana, "SELECT \"é\" FROM b FOR JSON", "SELECT \"é\" FROM b         "),
            (Checker::Generic, "SELECT {a} #b#", "SELECT {a} #b#"),
        ] {
            assert_eq!(checker.readable(sql), expected);
            assert_eq!(checker.readable(sql).len(), sql.len());
        }
    }
}
