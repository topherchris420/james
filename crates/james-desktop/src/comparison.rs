//! Compare the actual selected text without consulting the model or the filesystem.
//! Only line ranges are cached. The two snapshots stay with their existing owner.
use crate::{JamesApp, evidence::Source, theme};
use eframe::egui::{self, cache::ComputerMut};
use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Comparison {
    changes: Vec<[Range<usize>; 2]>,
    grouped: bool,
}

#[derive(Default)]
struct Compare;

impl ComputerMut<[&[&str]; 2], Comparison> for Compare {
    fn compute(&mut self, [left, right]: [&[&str]; 2]) -> Comparison {
        let start = left.iter().zip(right).take_while(|(a, b)| a == b).count();
        let suffix = left[start..]
            .iter()
            .rev()
            .zip(right[start..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let a = &left[start..left.len() - suffix];
        let b = &right[start..right.len() - suffix];
        if a.is_empty() && b.is_empty() {
            return Comparison::default();
        }
        // Cap the longest-common-subsequence table at 1 MiB. For very large
        // differences, keep the entire middle, including any shared lines.
        let stride = b.len() + 1;
        let cells = (a.len() + 1).saturating_mul(stride);
        let grouped = cells > 512 * 1024;
        if a.is_empty() || b.is_empty() || grouped {
            return Comparison {
                changes: vec![[start..start + a.len(), start..start + b.len()]],
                grouped,
            };
        }
        let mut common = vec![0_u16; cells];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                let k = i * stride + j;
                common[k] = if a[i] == b[j] {
                    1 + common[k + stride + 1]
                } else {
                    common[k + 1].max(common[k + stride])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        let mut changes = Vec::new();
        while i < a.len() || j < b.len() {
            let (from, to) = (i, j);
            while i < a.len() || j < b.len() {
                if i < a.len() && j < b.len() && a[i] == b[j] {
                    break;
                }
                let k = i * stride + j;
                if j == b.len() || (i < a.len() && common[k + stride] >= common[k + 1]) {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            if (from, to) != (i, j) {
                changes.push([start + from..start + i, start + to..start + j]);
            }
            // Skip the matching line, if there is one.
            i += 1;
            j += 1;
        }
        Comparison { changes, grouped }
    }
}

// Extend the differing span to whole words so 402 → 407 shows both room
// numbers, instead of highlighting just the final digit of each.
fn span(line: &str, other: &str) -> Range<usize> {
    let shared = |(a, b): &(char, char)| a == b;
    let prefix: usize = line
        .chars()
        .zip(other.chars())
        .take_while(shared)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix: usize = line[prefix..]
        .chars()
        .rev()
        .zip(other[prefix..].chars().rev())
        .take_while(shared)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let mut range = prefix..line.len() - suffix;
    if line[range.clone()].starts_with(char::is_alphanumeric) {
        range.start = line[..prefix].trim_end_matches(char::is_alphanumeric).len();
    }
    if line[range.clone()].ends_with(char::is_alphanumeric) {
        range.end = line.len()
            - line[range.end..]
                .trim_start_matches(char::is_alphanumeric)
                .len();
    }
    range
}

fn display_line(ui: &mut egui::Ui, line: &str, other: Option<&str>) {
    if line.trim().is_empty() {
        ui.small(if line.is_empty() {
            "(empty line)".into()
        } else {
            format!("(whitespace: {})", line.escape_debug())
        });
        return;
    }
    let range = other.map_or(0..0, |other| span(line, other));
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let normal = egui::TextFormat::simple(font.clone(), ui.visuals().text_color());
    let mut mark = egui::TextFormat::simple(font, theme::on_accent(ui));
    mark.background = theme::accent(ui);
    let mut job = egui::text::LayoutJob::default();
    job.append(&line[..range.start], 0., normal.clone());
    job.append(&line[range.clone()], 0., mark);
    job.append(&line[range.end..], 0., normal);
    ui.add(egui::Label::new(job).wrap());
}

fn show(ui: &mut egui::Ui, names: [&str; 2], lines: [&[&str]; 2]) {
    type Cache = egui::cache::FrameCache<Comparison, Compare>;
    let comparison = ui.memory_mut(|mem| mem.caches.cache::<Cache>().get(lines));
    if comparison.changes.is_empty() {
        ui.label("The extracted text lines match.");
        ui.small("Formatting outside the text and line endings are ignored.");
        return;
    }
    let count = comparison.changes.len();
    let id = ui.make_persistent_id(("change", names, lines));
    let mut index = ui
        .data(|data| data.get_temp::<usize>(id))
        .unwrap_or(0)
        .min(count - 1);
    if comparison.grouped {
        ui.small("Large difference. The middle is grouped and may contain matching lines.");
    } else if count > 1 {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(index > 0, egui::Button::new("Previous change"))
                .clicked()
            {
                index -= 1;
            }
            if ui
                .add_enabled(index + 1 < count, egui::Button::new("Next change"))
                .clicked()
            {
                index += 1;
            }
            ui.small(format!("Change {} of {count}", index + 1));
        });
        ui.data_mut(|data| data.insert_temp(id, index));
    }
    let ranges = &comparison.changes[index];
    let paired = ranges.iter().all(|r| r.len() == 1);
    for side in 0..2 {
        let range = &ranges[side];
        let Some(block) = lines[side].get(range.clone()) else {
            return;
        };
        let label = match block.len() {
            0 => "No corresponding lines".into(),
            1 => format!("L{}", range.start + 1),
            _ => format!("L{}–L{}", range.start + 1, range.end),
        };
        ui.colored_label(
            theme::accent(ui),
            format!("S{} · {} · {label}", side + 1, names[side]),
        );
        let other = if paired {
            lines[1 - side].get(ranges[1 - side].start).copied()
        } else {
            None
        };
        for line in block.iter().take(12) {
            display_line(ui, line, other);
        }
        if block.len() > 12 {
            ui.small(format!(
                "Showing 12 of {} lines. Open the source to see the rest.",
                block.len()
            ));
        }
    }
    ui.small("James compared the selected text on this computer. Line endings are ignored.");
}

pub fn sources(ui: &mut egui::Ui, sources: &[Source]) {
    let [a, b] = sources else { return };
    egui::CollapsingHeader::new("Compare text locally")
        .id_salt(("source-comparison", &a.name, &b.name, &a.lines, &b.lines))
        .show(ui, |ui| {
            let rows = [a, b].map(|s| s.lines.iter().map(String::as_str).collect::<Vec<_>>());
            show(ui, [&a.name, &b.name], [&rows[0], &rows[1]]);
        });
}

pub fn draft(ui: &mut egui::Ui, app: &JamesApp) {
    let mut files = app.draft_documents();
    if let (Some((a, first)), Some((b, second)), None) = (files.next(), files.next(), files.next())
    {
        egui::CollapsingHeader::new("Compare text locally")
            .id_salt(("draft-comparison", a, b, first, second))
            .show(ui, |ui| {
                let rows = [first, second].map(|s| s.lines().collect::<Vec<_>>());
                show(ui, [a, b], [&rows[0], &rows[1]]);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertion_and_deletion_keep_their_actual_line_numbers() {
        let a = ["one", "remove", "two", "three"];
        let b = ["one", "two", "insert", "three"];
        let delta = Compare.compute([&a, &b]);
        assert_eq!(delta.changes, [[1..2, 1..1], [3..3, 2..3]]);
        assert_eq!(Compare.compute([&a, &a]), Comparison::default());
        assert_eq!(Compare.compute([&[], &b]).changes, [[0..0, 0..4]]);
    }

    #[test]
    fn highlights_whole_numbers_and_respects_utf8_and_punctuation() {
        let before = "Café 北 • 402, 11am";
        let after = "Café 北 • 407, 11am";
        assert_eq!(&before[span(before, after)], "402");
        assert_eq!(&after[span(after, before)], "407");
        let (a, b) = ("x 🟢 é", "x 🟣 é");
        assert_eq!(&a[span(a, b)], "🟢");
        assert_eq!(&b[span(b, a)], "🟣");
        assert_eq!(&a[span(a, a)], "");
        assert_eq!(&"abcd"[span("abcd", "abc")], "abcd");
    }

    #[test]
    fn large_inputs_trim_matching_edges_and_bound_alignment_work() {
        let mut a = vec!["same"; 20_000];
        let mut b = a.clone();
        b[9900] = "revised";
        assert_eq!(
            Compare.compute([&a, &b]).changes,
            [[9900..9901, 9900..9901]]
        );
        a[2000] = "original";
        let large = Compare.compute([&a, &b]);
        assert!(large.grouped);
        assert_eq!(large.changes, [[2000..9901, 2000..9901]]);
    }

    #[test]
    fn changed_ranges_reconstruct_every_short_input_including_repeated_lines() {
        let inputs: Vec<Vec<&str>> = (1..64u32)
            .map(|bits| {
                (0..bits.ilog2())
                    .map(|i| if bits & (1 << i) == 0 { "" } else { "repeat" })
                    .collect()
            })
            .collect();
        for a in &inputs {
            for b in &inputs {
                let mut result = a.clone();
                let delta = Compare.compute([a, b]);
                for [old, new] in delta.changes.into_iter().rev() {
                    result.splice(old, b[new].iter().copied());
                }
                assert_eq!(result, *b);
            }
        }
    }
}
