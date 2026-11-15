//! Parsing of page selections such as `1, 3, 5-10, 30, 50-99`.

/// Parses a page selection into zero-based page indexes in ascending order.
///
/// Pages and ranges are separated by commas. A range is two page numbers joined
/// by a dash. Duplicate and overlapping pages are collapsed. Returns a message
/// suitable for showing next to the input when the selection is not valid.
pub(crate) fn parse_page_ranges(input: &str, page_count: usize) -> Result<Vec<usize>, String> {
    if page_count == 0 {
        return Err("There are no pages to select.".to_string());
    }
    if input.trim().is_empty() {
        return Err("Enter page numbers, such as 1, 3, 5-10.".to_string());
    }

    let mut selected = vec![false; page_count];
    for token in input.split(',') {
        let token = token.trim();
        if token.is_empty() {
            return Err("Remove the extra comma.".to_string());
        }
        let (start, end) = match token.split_once('-') {
            Some((start, end)) => (parse_page_number(start)?, parse_page_number(end)?),
            None => {
                let page = parse_page_number(token)?;
                (page, page)
            }
        };
        if start > end {
            return Err(format!("The range {start}-{end} runs backwards."));
        }
        if end > page_count {
            return Err(format!(
                "Page {end} is past the last page ({page_count})."
            ));
        }
        for flag in &mut selected[start - 1..end] {
            *flag = true;
        }
    }

    Ok(selected
        .iter()
        .enumerate()
        .filter_map(|(index, picked)| picked.then_some(index))
        .collect())
}

/// Parses the pages chosen inside one page set of `page_count` pages, numbered from 1 within the set.
///
/// An empty selection means every page of the set. Returns zero-based page indexes within the set.
pub(crate) fn parse_page_ranges_within(input: &str, page_count: usize) -> Result<Vec<usize>, String> {
    if input.trim().is_empty() {
        return Ok((0..page_count).collect());
    }
    parse_page_ranges(input, page_count)
}

/// Parses one one-based page number.
fn parse_page_number(text: &str) -> Result<usize, String> {
    let text = text.trim();
    let page: usize = text
        .parse()
        .map_err(|_| format!("\"{text}\" is not a page number."))?;
    if page == 0 {
        return Err("Pages start at 1.".to_string());
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::{parse_page_ranges, parse_page_ranges_within};

    #[test]
    fn selections_inside_a_page_set_stay_inside_it() {
        // A set of three pages is numbered 1 to 3 whatever comes before it in the report.
        assert_eq!(parse_page_ranges_within("", 3).unwrap(), vec![0, 1, 2]);
        assert_eq!(parse_page_ranges_within(" ", 3).unwrap(), vec![0, 1, 2]);
        assert_eq!(parse_page_ranges_within("2, 3", 3).unwrap(), vec![1, 2]);
        assert_eq!(parse_page_ranges_within("1", 3).unwrap(), vec![0]);
        assert!(parse_page_ranges_within("4", 3).unwrap_err().contains("past the last page"));
        assert!(parse_page_ranges_within("0", 3).is_err());
        assert!(parse_page_ranges_within("x", 3).is_err());
    }

    /// Confirms the mixed form from the requirements expands to the right pages.
    #[test]
    fn mixed_selection_expands_ranges_and_singles() {
        let pages = parse_page_ranges("1, 3, 5-10, 30, 50-99", 120).unwrap();
        assert_eq!(pages.len(), 1 + 1 + 6 + 1 + 50);
        assert_eq!(&pages[..4], &[0, 2, 4, 5]);
        assert_eq!(pages.last(), Some(&98));
        assert!(pages.contains(&29));
    }

    /// Confirms duplicates, overlaps and unsorted input collapse into ascending pages.
    #[test]
    fn duplicates_and_overlaps_collapse() {
        assert_eq!(parse_page_ranges("5, 2-4, 3-6, 2", 10).unwrap(), vec![1, 2, 3, 4, 5]);
        assert_eq!(parse_page_ranges(" 2 - 3 ,7", 10).unwrap(), vec![1, 2, 6]);
    }

    /// Confirms invalid selections produce messages instead of pages.
    #[test]
    fn invalid_selections_are_rejected() {
        for input in ["", "  ", "0", "5-3", "1,,2", "abc", "1-", "-3", "11", "1-11", "1.5"] {
            assert!(parse_page_ranges(input, 10).is_err(), "{input:?} should be rejected");
        }
        assert!(parse_page_ranges("1", 0).is_err());
    }

    /// Confirms the last page and a full range are accepted.
    #[test]
    fn boundaries_are_inclusive() {
        assert_eq!(parse_page_ranges("10", 10).unwrap(), vec![9]);
        assert_eq!(parse_page_ranges("1-3", 3).unwrap(), vec![0, 1, 2]);
    }
}
