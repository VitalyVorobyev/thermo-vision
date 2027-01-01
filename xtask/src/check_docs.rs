//! Rules for text that a compiler does not check.
//!
//! - Text a user can see (README, book, source files, UI, schemas) never names internal planning
//!   material: work item ids, decision records, developer documents.
//! - Relative links in Markdown point to files that exist.
//! - The book has one bibliography. Every citation has an entry there, every entry is cited, and
//!   no other chapter links to a DOI.
//! - Developer documents stay short enough to be read whole.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

/// Every checked file: its path relative to the repository root, with `/` separators, and its text.
pub type Tree = BTreeMap<String, String>;

const BIBLIOGRAPHY: &str = "book/src/references.md";

/// Extensions that are read. Other files count only as link targets, with empty text.
const TEXT_EXTENSIONS: &[&str] = &[
    "md", "rs", "toml", "ts", "tsx", "css", "html", "json", "py", "yml",
];

const SKIPPED_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    "papers",
    "worktrees",
    "dist",
    "pkg",
    "test-results",
];

/// The most lines a developer document may have.
const LINE_LIMITS: &[(&str, usize)] = &[
    ("AGENTS.md", 130),
    ("docs/status.md", 60),
    ("docs/ROADMAP.md", 120),
    ("docs/ARCHITECTURE.md", 180),
    ("docs/upstream.md", 80),
    ("docs/backlog.md", 200),
];

/// The most lines a decision record, a role or a skill may have.
const SHORT_DOC_LIMIT: usize = 80;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is a constant covered by the tests")
}

static INTERNAL: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (regex(r"\bTV-\d+"), "a work item id"),
        (regex(r"(?i)\bbacklog\b"), "the backlog"),
        (regex(r"(?i)\broadmap\b"), "the roadmap"),
        (regex(r"\bADR[- ]?\d+|\bD-\d{3}\b"), "a decision record"),
        (
            regex(r"\bdocs/(decisions|status|ROADMAP|ARCHITECTURE|upstream|literature)"),
            "a developer document",
        ),
        (
            regex(r"\bAGENTS\.md|\bCLAUDE\.md|\.claude/"),
            "agent instructions",
        ),
    ]
});

static LINK: LazyLock<Regex> = LazyLock::new(|| regex(r"\]\(([^)\s]+)\)"));
static CODE_SPAN: LazyLock<Regex> = LazyLock::new(|| regex(r"`[^`]*`"));
static ANCHOR: LazyLock<Regex> = LazyLock::new(|| regex(r#"<a id="([^"]+)"></a>"#));
static DOI: LazyLock<Regex> = LazyLock::new(|| regex(r"doi\.org/"));

/// One broken rule.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    file: String,
    line: usize,
    message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

/// Reads the repository below `root`.
pub fn read_tree(root: &Path) -> std::io::Result<Tree> {
    let mut tree = Tree::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = path
                .strip_prefix(root)
                .expect("the walk starts at root")
                .to_string_lossy()
                .replace('\\', "/");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                // `book/book` is the built book.
                if !SKIPPED_DIRS.contains(&name.as_str()) && relative != "book/book" {
                    pending.push(path);
                }
            } else if kind.is_file() {
                let is_text = path
                    .extension()
                    .is_some_and(|e| TEXT_EXTENSIONS.iter().any(|t| e == *t));
                let text = if is_text {
                    std::fs::read_to_string(&path)?
                } else {
                    String::new()
                };
                tree.insert(relative, text);
            }
        }
    }
    Ok(tree)
}

/// Applies every rule to `tree`.
pub fn check(tree: &Tree) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (file, text) in tree {
        if is_user_facing(file) {
            check_wording(file, text, &mut findings);
        }
        if file.ends_with(".md") {
            check_links(file, text, tree, &mut findings);
        }
        check_size(file, text, &mut findings);
    }
    check_citations(tree, &mut findings);
    findings
}

fn is_user_facing(file: &str) -> bool {
    file == "README.md"
        || file == "CHANGELOG.md"
        || [
            "book/",
            "crates/",
            "web/",
            "schemas/",
            "examples/",
            "tools/",
        ]
        .iter()
        .any(|dir| file.starts_with(dir))
}

fn check_wording(file: &str, text: &str, findings: &mut Vec<Finding>) {
    for (index, line) in text.lines().enumerate() {
        for (pattern, what) in INTERNAL.iter() {
            if let Some(found) = pattern.find(line) {
                findings.push(Finding {
                    file: file.to_owned(),
                    line: index + 1,
                    message: format!("user-facing text names {what}: `{}`", found.as_str()),
                });
            }
        }
    }
}

/// The path that `target`, a link in `file`, points to; `None` if it leaves the repository.
fn resolve(file: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

fn check_links(file: &str, text: &str, tree: &Tree, findings: &mut Vec<Finding>) {
    for (index, line) in text.lines().enumerate() {
        // A link inside a code span is an example, not a link.
        let line = CODE_SPAN.replace_all(line, "");
        for capture in LINK.captures_iter(&line) {
            let target = &capture[1];
            if target.contains("://") || target.starts_with('#') || target.starts_with("mailto:") {
                continue;
            }
            let path = target.split('#').next().unwrap_or(target);
            let exists = resolve(file, path).is_some_and(|resolved| {
                let as_dir = format!("{resolved}/");
                tree.contains_key(&resolved) || tree.keys().any(|k| k.starts_with(&as_dir))
            });
            if !exists {
                findings.push(Finding {
                    file: file.to_owned(),
                    line: index + 1,
                    message: format!("link to a file that does not exist: `{target}`"),
                });
            }
        }
    }
}

fn check_citations(tree: &Tree, findings: &mut Vec<Finding>) {
    let mut entries: BTreeMap<&str, usize> = BTreeMap::new();
    let bibliography = tree.get(BIBLIOGRAPHY).map_or("", String::as_str);
    for (index, line) in bibliography.lines().enumerate() {
        for capture in ANCHOR.captures_iter(line) {
            let key = capture.get(1).map_or("", |m| m.as_str());
            if entries.insert(key, index + 1).is_some() {
                findings.push(Finding {
                    file: BIBLIOGRAPHY.to_owned(),
                    line: index + 1,
                    message: format!("second entry for `{key}`"),
                });
            }
        }
    }

    let mut cited = BTreeSet::new();
    for (file, text) in tree {
        if !file.starts_with("book/src/") || !file.ends_with(".md") || file == BIBLIOGRAPHY {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            for capture in LINK.captures_iter(line) {
                let Some(key) = capture[1]
                    .split_once("references.md#")
                    .map(|(_, key)| key.to_owned())
                else {
                    continue;
                };
                if !entries.contains_key(key.as_str()) {
                    findings.push(Finding {
                        file: file.clone(),
                        line: index + 1,
                        message: format!("citation without a bibliography entry: `{key}`"),
                    });
                }
                cited.insert(key);
            }
            if DOI.is_match(line) {
                findings.push(Finding {
                    file: file.clone(),
                    line: index + 1,
                    message: "a DOI belongs in the bibliography; cite its entry".to_owned(),
                });
            }
        }
    }
    for (key, line) in entries {
        if !cited.contains(key) {
            findings.push(Finding {
                file: BIBLIOGRAPHY.to_owned(),
                line,
                message: format!("entry that no chapter cites: `{key}`"),
            });
        }
    }
}

fn check_size(file: &str, text: &str, findings: &mut Vec<Finding>) {
    let is_short_doc = ["docs/decisions/", ".claude/agents/", ".claude/skills/"]
        .iter()
        .any(|dir| file.starts_with(dir));
    let limit = LINE_LIMITS
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, limit)| *limit)
        .or(is_short_doc.then_some(SHORT_DOC_LIMIT));
    let lines = text.lines().count();
    if let Some(limit) = limit.filter(|limit| lines > *limit) {
        findings.push(Finding {
            file: file.to_owned(),
            line: lines,
            message: format!("{lines} lines, the limit is {limit}: remove what no longer helps"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(files: &[(&str, &str)]) -> Vec<String> {
        let tree = files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
            .collect();
        check(&tree).iter().map(ToString::to_string).collect()
    }

    fn assert_one(files: &[(&str, &str)], expected: &str) {
        let found = messages(files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(expected), "{found:?}");
    }

    #[test]
    fn internal_references_are_refused_in_user_facing_text() {
        for text in [
            "Solved in TV-012.",
            "See the backlog.",
            "On the Roadmap.",
            "As ADR 3 says.",
            "As D-003 says.",
            "See docs/status.md.",
            "See AGENTS.md.",
        ] {
            for file in [
                "README.md",
                "book/src/intro.md",
                "crates/a/src/lib.rs",
                "web/src/App.tsx",
            ] {
                assert_one(&[(file, text)], "user-facing text names");
            }
        }
    }

    #[test]
    fn developer_documents_may_name_them() {
        let text = "TV-012 follows D-003 in docs/decisions.";
        assert!(messages(&[("docs/backlog.md", text), ("AGENTS.md", text)]).is_empty());
    }

    #[test]
    fn a_finding_gives_the_line() {
        let found = messages(&[("README.md", "one\ntwo TV-1\n")]);
        assert!(found[0].starts_with("README.md:2:"), "{found:?}");
    }

    #[test]
    fn broken_relative_links_are_found() {
        let target = ("docs/b.md", "text");
        assert!(messages(&[("docs/a.md", "[b](b.md#part)"), target]).is_empty());
        assert!(messages(&[("README.md", "[docs](docs)"), target]).is_empty());
        assert!(messages(&[("docs/a.md", "[w](https://example.org/x.md)")]).is_empty());
        assert!(messages(&[("docs/a.md", "write `[c](c.md)`")]).is_empty());
        assert_one(&[("docs/a.md", "[c](c.md)"), target], "does not exist");
        assert_one(&[("a.md", "[c](../c.md)")], "does not exist");
    }

    #[test]
    fn citations_and_entries_must_match() {
        let entry = r#"<a id="doe-2001"></a> Doe, 2001. <https://doi.org/10.1/x>"#;
        let citation = "[Doe (2001)](references.md#doe-2001)";
        let chapter = "book/src/a.md";
        assert!(messages(&[(BIBLIOGRAPHY, entry), (chapter, citation)]).is_empty());
        assert_one(
            &[(BIBLIOGRAPHY, ""), (chapter, citation)],
            "without a bibliography entry",
        );
        assert_one(&[(BIBLIOGRAPHY, entry)], "no chapter cites");
        assert_one(
            &[(BIBLIOGRAPHY, ""), (chapter, "https://doi.org/10.1/x")],
            "belongs in the bibliography",
        );
        let twice = format!("{entry}\n{entry}");
        assert_one(
            &[(BIBLIOGRAPHY, &twice), (chapter, citation)],
            "second entry",
        );
    }

    #[test]
    fn developer_documents_have_a_size_limit() {
        let long = "line\n".repeat(SHORT_DOC_LIMIT + 1);
        assert_one(&[("docs/decisions/001-a.md", &long)], "the limit is 80");
        assert!(messages(&[("docs/literature/lens.md", &long)]).is_empty());
    }
}
