//! The difference between two texts, line by line, for showing what a change would do.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DiffLine {
    Same(String),
    Removed(String),
    Added(String),
    /// Unchanged lines left out.
    Skipped(usize),
}

/// How many unchanged lines are shown around a change.
const CONTEXT: usize = 2;
/// Beyond this many lines on a side, the texts are shown one after the other rather than compared.
const MAX_COMPARED: usize = 2000;

fn compare(old: &[&str], new: &[&str]) -> Vec<DiffLine> {
    if old.len() > MAX_COMPARED || new.len() > MAX_COMPARED {
        return old
            .iter()
            .map(|line| DiffLine::Removed((*line).to_owned()))
            .chain(new.iter().map(|line| DiffLine::Added((*line).to_owned())))
            .collect();
    }
    // The longest run of lines the two have in common, counted from the end.
    let mut common = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::new());
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push(DiffLine::Same(old[i].to_owned()));
            (i, j) = (i + 1, j + 1);
        } else if i < old.len() && (j == new.len() || common[i + 1][j] >= common[i][j + 1]) {
            lines.push(DiffLine::Removed(old[i].to_owned()));
            i += 1;
        } else {
            lines.push(DiffLine::Added(new[j].to_owned()));
            j += 1;
        }
    }
    lines
}

/// Every line, nothing left out.
pub(super) fn full_diff(old: &str, new: &str) -> Vec<DiffLine> {
    compare(&old.lines().collect::<Vec<_>>(), &new.lines().collect::<Vec<_>>())
}

/// The lines to show, with long unchanged stretches left out.
pub(super) fn line_diff(old: &str, new: &str) -> Vec<DiffLine> {
    let all = compare(&old.lines().collect::<Vec<_>>(), &new.lines().collect::<Vec<_>>());
    let changed: Vec<usize> =
        all.iter().enumerate().filter(|(_, line)| !matches!(line, DiffLine::Same(_))).map(|(index, _)| index).collect();
    if changed.is_empty() {
        return all;
    }
    let near = |index: usize| changed.iter().any(|change| change.abs_diff(index) <= CONTEXT);
    let mut shown = Vec::new();
    let mut skipped = 0;
    for (index, line) in all.into_iter().enumerate() {
        if near(index) {
            if skipped > 0 {
                shown.push(DiffLine::Skipped(std::mem::take(&mut skipped)));
            }
            shown.push(line);
        } else {
            skipped += 1;
        }
    }
    if skipped > 0 {
        shown.push(DiffLine::Skipped(skipped));
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_lines_are_shown_with_a_little_around_them() {
        let old = "a\nb\nc\nd\ne\nf";
        let new = "a\nb\nc\nd\nE\nf";
        assert_eq!(
            line_diff(old, new),
            vec![
                DiffLine::Skipped(2),
                DiffLine::Same("c".into()),
                DiffLine::Same("d".into()),
                DiffLine::Removed("e".into()),
                DiffLine::Added("E".into()),
                DiffLine::Same("f".into()),
            ]
        );
        assert_eq!(line_diff("", "x"), vec![DiffLine::Added("x".into())]);
    }
}
