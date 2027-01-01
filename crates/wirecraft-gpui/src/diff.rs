//! Line diff (LCS) for comparing two exchanges.

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Same(usize, usize, String),
    Del(usize, String),
    Add(usize, String),
}

/// Pretty-print JSON so structurally equal bodies line up; other text is returned unchanged.
pub fn normalise(text: &str) -> String {
    if text.trim_start().starts_with(['{', '['])
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(text)
    {
        return serde_json::to_string_pretty(&v).unwrap_or_else(|_| text.to_string());
    }
    text.to_string()
}

/// Above this many table cells the changed middle is shown as one replaced block instead.
const MAX_CELLS: usize = 4_000_000;

pub fn lines(a: &str, b: &str) -> Vec<Line> {
    let a: Vec<&str> = a.lines().collect();
    let b: Vec<&str> = b.lines().collect();
    // trim the common prefix and suffix so the table stays small
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (am, bm) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut out: Vec<Line> = (0..pre).map(|i| Line::Same(i + 1, i + 1, a[i].into())).collect();
    let (n, m) = (am.len(), bm.len());
    if n * m > MAX_CELLS {
        out.extend(am.iter().enumerate().map(|(i, t)| Line::Del(pre + i + 1, t.to_string())));
        out.extend(bm.iter().enumerate().map(|(j, t)| Line::Add(pre + j + 1, t.to_string())));
    } else {
        // dp[i][j] = LCS length of am[i..] and bm[j..]
        let w = m + 1;
        let mut dp = vec![0u32; (n + 1) * w];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i * w + j] = if am[i] == bm[j] { dp[(i + 1) * w + j + 1] + 1 } else { dp[(i + 1) * w + j].max(dp[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && am[i] == bm[j] {
                out.push(Line::Same(pre + i + 1, pre + j + 1, am[i].into()));
                i += 1;
                j += 1;
            } else if j < m && (i >= n || dp[i * w + j + 1] > dp[(i + 1) * w + j]) {
                out.push(Line::Add(pre + j + 1, bm[j].into()));
                j += 1;
            } else {
                out.push(Line::Del(pre + i + 1, am[i].into()));
                i += 1;
            }
        }
    }
    out.extend((0..suf).map(|k| {
        let (ia, ib) = (a.len() - suf + k, b.len() - suf + k);
        Line::Same(ia + 1, ib + 1, a[ia].into())
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaced_line_keeps_numbering() {
        assert_eq!(lines("a\nb\nc", "a\nx\nc"), vec![
            Line::Same(1, 1, "a".into()),
            Line::Del(2, "b".into()),
            Line::Add(2, "x".into()),
            Line::Same(3, 3, "c".into())
        ]);
    }

    #[test]
    fn empty_sides_and_json() {
        assert_eq!(lines("", "a"), vec![Line::Add(1, "a".into())]);
        assert!(lines("", "").is_empty());
        assert_eq!(normalise("{\"a\":1}"), "{\n  \"a\": 1\n}");
        assert_eq!(normalise("{oops"), "{oops");
    }
}
