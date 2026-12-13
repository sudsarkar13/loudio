//! What a change does to a file, line by line, for the person to look at.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// " " kept, "+" added, "-" taken out, "…" lines left out here.
    pub sign: String,
    pub text: String,
    /// Its number in the new file, or in the old one when taken out.
    pub number: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<Line>,
}

/// Kept lines shown around each change.
const AROUND: usize = 3;
/// Larger middles are shown as all out, all in.
const MOST_COMPARED: usize = 1_500;
/// More than this is not read, it is trusted.
const MOST_SHOWN: usize = 600;

pub fn diff(before: &str, after: &str) -> Diff {
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (old_mid, new_mid) = (&old[start..old.len() - end], &new[start..new.len() - end]);

    let line = |sign: &str, text: &str, number: usize| Line { sign: sign.into(), text: text.into(), number };
    let mut all: Vec<Line> = new[..start].iter().enumerate().map(|(i, text)| line(" ", text, i + 1)).collect();
    if old_mid.len() > MOST_COMPARED || new_mid.len() > MOST_COMPARED {
        all.extend(old_mid.iter().enumerate().map(|(i, text)| line("-", text, start + i + 1)));
        all.extend(new_mid.iter().enumerate().map(|(i, text)| line("+", text, start + i + 1)));
    } else {
        // The most lines the rests share, from each pair of places.
        let mut shared = vec![vec![0u16; new_mid.len() + 1]; old_mid.len() + 1];
        for i in (0..old_mid.len()).rev() {
            for j in (0..new_mid.len()).rev() {
                shared[i][j] = if old_mid[i] == new_mid[j] {
                    shared[i + 1][j + 1] + 1
                } else {
                    shared[i + 1][j].max(shared[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < old_mid.len() || j < new_mid.len() {
            if i < old_mid.len() && j < new_mid.len() && old_mid[i] == new_mid[j] {
                all.push(line(" ", new_mid[j], start + j + 1));
                (i, j) = (i + 1, j + 1);
            } else if j >= new_mid.len() || (i < old_mid.len() && shared[i + 1][j] >= shared[i][j + 1]) {
                all.push(line("-", old_mid[i], start + i + 1));
                i += 1;
            } else {
                all.push(line("+", new_mid[j], start + j + 1));
                j += 1;
            }
        }
    }
    let tail = new.len() - end;
    all.extend(new[tail..].iter().enumerate().map(|(i, text)| line(" ", text, tail + i + 1)));

    let (added, removed) =
        all.iter().fold((0, 0), |(a, r), l| (a + usize::from(l.sign == "+"), r + usize::from(l.sign == "-")));
    Diff { added, removed, lines: shorten(all) }
}

fn shorten(all: Vec<Line>) -> Vec<Line> {
    let mut near = vec![false; all.len()];
    for (at, _) in all.iter().enumerate().filter(|(_, line)| line.sign != " ") {
        for close in &mut near[at.saturating_sub(AROUND)..(at + AROUND + 1).min(all.len())] {
            *close = true;
        }
    }
    let gap = || Line { sign: "…".into(), text: String::new(), number: 0 };
    let mut shown: Vec<Line> = Vec::new();
    for (line, near) in all.into_iter().zip(near) {
        if shown.len() >= MOST_SHOWN {
            shown.push(gap());
            break;
        }
        if near {
            shown.push(line);
        } else if shown.last().is_none_or(|last| last.sign != "…") {
            shown.push(gap());
        }
    }
    if shown.len() == 1 && shown[0].sign == "…" {
        shown.clear();
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signs(diff: &Diff) -> String {
        diff.lines.iter().map(|line| line.sign.as_str()).collect()
    }

    #[test]
    fn a_changed_line_is_shown_with_a_few_around_it() {
        let before: String = (1..=20).map(|n| format!("line {n}\n")).collect();
        let change = diff(&before, &before.replace("line 10\n", "line ten\n"));
        assert_eq!((change.added, change.removed), (1, 1));
        assert_eq!(signs(&change), "…   -+   …");
        assert_eq!(change.lines[4].number, 10);
    }

    #[test]
    fn a_new_file_is_all_added_and_the_same_text_is_no_change() {
        let change = diff("", "a\nb\n");
        assert_eq!((change.added, change.removed, signs(&change).as_str()), (2, 0, "++"));
        assert!(diff("a\nb\n", "a\nb\n").lines.is_empty());
    }

    #[test]
    fn two_changes_far_apart_are_both_found() {
        let before: String = (1..=30).map(|n| format!("{n}\n")).collect();
        let change = diff(&before, &before.replace("\n5\n", "\nfive\n").replace("\n25\n", "\n"));
        assert_eq!((change.added, change.removed), (1, 2));
        assert_eq!(signs(&change), "…   -+   …   -   …");
    }
}
