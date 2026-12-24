//! Pure helpers of the merged view (UX-MERGED-MODE, lead decision 188, REQ-MSV-070..075): no UI,
//! no I/O. Each service keeps the order it gave; the merged list takes them 1:1 in turn.

/// `a1, b1, a2, b2, ...`. When one side runs out, the rest of the other side follows.
pub fn interleave<T>(a: Vec<T>, b: Vec<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter(), b.into_iter());
    loop {
        match (a.next(), b.next()) {
            (None, None) => break,
            (Some(x), Some(y)) => {
                out.push(x);
                out.push(y);
            }
            (Some(x), None) => {
                out.push(x);
                out.extend(a);
                break;
            }
            (None, Some(y)) => {
                out.push(y);
                out.extend(b);
                break;
            }
        }
    }
    out
}

/// Add new cards after the shown ones (REQ-MSV-072: moving right loads more, or a slow service
/// fills in). The shown positions never change: the new ones from both sides are interleaved
/// and appended.
pub fn append_interleaved<T>(shown: &mut Vec<T>, a_new: Vec<T>, b_new: Vec<T>) {
    shown.extend(interleave(a_new, b_new));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_length() {
        assert_eq!(interleave(vec!["n1", "n2"], vec!["d1", "d2"]), ["n1", "d1", "n2", "d2"]);
    }

    #[test]
    fn one_side_longer() {
        assert_eq!(interleave(vec![1, 3, 5, 7], vec![2]), [1, 2, 3, 5, 7]);
        assert_eq!(interleave(vec![1], vec![2, 4, 6]), [1, 2, 4, 6]);
    }

    #[test]
    fn one_side_empty() {
        assert_eq!(interleave(vec![1, 2], vec![]), [1, 2]);
        assert_eq!(interleave(vec![], vec![3, 4]), [3, 4]);
    }

    #[test]
    fn both_empty() {
        assert!(interleave::<u8>(vec![], vec![]).is_empty());
    }

    #[test]
    fn append_keeps_shown() {
        let mut shown = vec![1, 2, 3];
        append_interleaved(&mut shown, vec![10, 11], vec![20]);
        assert_eq!(shown, [1, 2, 3, 10, 20, 11]);
        append_interleaved(&mut shown, vec![], vec![]);
        assert_eq!(shown.len(), 6);
    }
}
