use regex::Regex;

use crate::changelog_release::{ChangelogItem, ChangelogRelease, ChangelogSection};

/// Parses the `CHANGELOG.md` of a published tool. Two heading styles coexist:
/// the generated one, `## [1.2.0](compare-url) (2026-11-29)`, and the
/// hand-written one, `## 1.0.1 - 2026-11-20`.
pub(crate) struct ChangelogParser {
    release_headings: [Regex; 2],
    section_heading: Regex,
    item: Regex,
    trailing_commit: Regex,
    link: Regex,
    bold: Regex,
    code: Regex,
    whitespace: Regex,
}

impl ChangelogParser {
    pub(crate) fn new() -> Self {
        Self {
            release_headings: [
                pattern(
                    r"^#{1,2}\s+\[?v?(\d+\.\d+\.\d+[0-9A-Za-z.+-]*)\]?(?:\([^)]*\))?\s*\((\d{4}-\d{2}-\d{2})\)\s*$",
                ),
                pattern(
                    r"^#{1,2}\s+v?(\d+\.\d+\.\d+[0-9A-Za-z.+-]*)\s+-\s+(\d{4}-\d{2}-\d{2})\s*$",
                ),
            ],
            section_heading: pattern(r"^#{3,4}\s+(.+?)\s*$"),
            item: pattern(r"^[-*]\s+(.*)$"),
            trailing_commit: pattern(r"\s*\(\[([0-9a-f]{7,40})\]\([^)]*\)\)\s*$"),
            link: pattern(r"\[([^\]]+)\]\([^)]*\)"),
            bold: pattern(r"\*\*([^*]+)\*\*"),
            code: pattern(r"`([^`]+)`"),
            whitespace: pattern(r"\s+"),
        }
    }

    /// Releases that list at least one section, in document order.
    pub(crate) fn parse(&self, markdown: &str) -> Vec<ChangelogRelease> {
        let mut releases: Vec<ChangelogRelease> = Vec::new();

        for line in markdown.lines() {
            if let Some(heading) = self
                .release_headings
                .iter()
                .find_map(|heading| heading.captures(line))
            {
                releases.push(ChangelogRelease {
                    version: heading[1].to_string(),
                    date: heading[2].to_string(),
                    sections: Vec::new(),
                });
                continue;
            }

            let Some(release) = releases.last_mut() else {
                continue;
            };

            if let Some(heading) = self.section_heading.captures(line) {
                release.sections.push(ChangelogSection {
                    title: heading[1].to_string(),
                    items: Vec::new(),
                });
                continue;
            }

            let (Some(item), Some(section)) =
                (self.item.captures(line), release.sections.last_mut())
            else {
                continue;
            };

            let commit = self.trailing_commit.captures(&item[1]);
            let text = self.to_plain_text(&self.trailing_commit.replace(&item[1], ""));

            if !text.is_empty() {
                section.items.push(ChangelogItem {
                    text,
                    hash: commit.map(|commit| commit[1].to_string()),
                });
            }
        }

        releases
            .into_iter()
            .filter(|release| !release.sections.is_empty())
            .collect()
    }

    /// Strips the markdown that conventional-changelog puts in commit
    /// messages, so the stored text can be rendered as a text node.
    fn to_plain_text(&self, markdown: &str) -> String {
        let text = self.link.replace_all(markdown, "$1");
        let text = self.bold.replace_all(&text, "$1");
        let text = self.code.replace_all(&text, "$1");

        self.whitespace.replace_all(&text, " ").trim().to_string()
    }
}

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("static changelog pattern is valid")
}
