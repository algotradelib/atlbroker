//! The agent skill, compiled into the binary, so `atlbroker guide` prints the skill of the atlbroker that runs.

/// `skills/atlbroker-spec/SKILL.md`, whole.
pub const SKILL: &str = include_str!("../skills/atlbroker-spec/SKILL.md");

/// The skill's body: the text after its frontmatter, without the blank lines that open it.
pub fn body() -> &'static str {
    SKILL
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(SKILL, |(_, body)| body.trim_start_matches('\n'))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_skill() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let front: Vec<(&str, &str)> = super::SKILL
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .unwrap()
            .0
            .lines()
            .map(|line| line.split_once(": ").unwrap())
            .collect();
        assert_eq!(front.len(), 2);
        assert_eq!(front[0], ("name", "atlbroker-spec"));
        assert!(root.join("skills").join(front[0].1).join("SKILL.md").is_file());
        assert_eq!(front[1].0, "description");
        assert!(!front[1].1.is_empty() && front[1].1.len() <= 1024);

        let body = super::body();
        assert!(body.starts_with("# "));
        assert!(body.len() <= 9000, "the body is {} bytes", body.len());
        assert!(super::SKILL.is_ascii());

        let chapters: Vec<&str> = crate::reference::CHAPTERS.iter().map(|(n, _)| *n).collect();
        for named in body.split("atlbroker reference ").skip(1) {
            let name: String = named
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                .collect();
            assert!(chapters.contains(&name.as_str()), "the skill names a chapter `{name}`");
        }
    }
}
