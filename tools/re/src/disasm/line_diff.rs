//! The longest common subsequence of two instruction listings, as aligned pairs.

/// One aligned row: an index into each side, `None` for a gap.
pub(crate) type AlignedPair = (Option<usize>, Option<usize>);

/// Pairs (old index, new index) of the longest common subsequence of `old` and `new`,
/// with the unpaired lines of either side between them.
pub(crate) fn align<T: PartialEq>(old: &[T], new: &[T]) -> Vec<AlignedPair> {
    let old_count = old.len();
    let new_count = new.len();
    let width = new_count + 1;
    let mut table = vec![0_u32; (old_count + 1) * width];
    let cell = |table: &[u32], x: usize, y: usize| table.get(x * width + y).copied().unwrap_or(0);
    for x in (0..old_count).rev() {
        for y in (0..new_count).rev() {
            let is_same = old.get(x) == new.get(y);
            let value = if is_same {
                cell(&table, x + 1, y + 1) + 1
            } else {
                cell(&table, x + 1, y).max(cell(&table, x, y + 1))
            };
            if let Some(slot) = table.get_mut(x * width + y) {
                *slot = value;
            }
        }
    }
    let mut pairs = Vec::with_capacity(old_count.max(new_count));
    let (mut x, mut y) = (0, 0);
    while x < old_count || y < new_count {
        let is_both_left = x < old_count && y < new_count;
        if is_both_left && old.get(x) == new.get(y) {
            pairs.push((Some(x), Some(y)));
            x += 1;
            y += 1;
            continue;
        }
        let should_take_old =
            y >= new_count || (x < old_count && cell(&table, x + 1, y) >= cell(&table, x, y + 1));
        if should_take_old {
            pairs.push((Some(x), None));
            x += 1;
        } else {
            pairs.push((None, Some(y)));
            y += 1;
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::align;

    #[test]
    fn pairs_the_common_lines_and_marks_the_gaps() {
        let pairs = align(&["a", "b", "c"], &["a", "c", "d"]);
        assert_eq!(
            pairs,
            vec![
                (Some(0), Some(0)),
                (Some(1), None),
                (Some(2), Some(1)),
                (None, Some(2))
            ]
        );
    }
}
