//! The format reference, compiled into the binary, so `atlbroker reference` prints the reference of the atlbroker
//! that runs.

/// The reference's index, `docs/reference/README.md`.
pub const INDEX: &str = include_str!("../docs/reference/README.md");

/// Each chapter of `docs/reference/`, by its file stem.
pub const CHAPTERS: [(&str, &str); 5] = [
    ("spec-file", include_str!("../docs/reference/spec-file.md")),
    ("calls", include_str!("../docs/reference/calls.md")),
    ("replies", include_str!("../docs/reference/replies.md")),
    ("diagnostics", include_str!("../docs/reference/diagnostics.md")),
    ("header", include_str!("../docs/reference/header.md")),
];

/// A chapter's text by its name.
pub fn chapter(name: &str) -> Option<&'static str> {
    CHAPTERS.iter().find(|(n, _)| *n == name).map(|(_, text)| *text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_chapter_is_listed() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/reference");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n != "README.md")
            .collect();
        files.sort();
        let mut listed: Vec<String> = super::CHAPTERS.iter().map(|(n, _)| format!("{n}.md")).collect();
        listed.sort();
        assert_eq!(files, listed);
        for (name, _) in super::CHAPTERS {
            assert!(
                super::INDEX.contains(&format!("({name}.md)")),
                "{name} is not in the index"
            );
        }
    }
}
