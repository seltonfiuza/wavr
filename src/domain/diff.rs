#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    HunkHeader,
    Addition,
    Deletion,
    Context,
    Meta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub content: String,
}

/// Parse a GitHub unified diff `patch` string into line-numbered structured lines.
pub fn parse_unified_patch(patch: &str) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    let mut old_num: Option<u32> = None;
    let mut new_num: Option<u32> = None;

    for raw in patch.lines() {
        if raw.starts_with("@@") {
            if let Some((old_start, new_start)) = parse_hunk_header(raw) {
                old_num = Some(old_start);
                new_num = Some(new_start);
            }
            lines.push(DiffLine {
                kind: DiffLineKind::HunkHeader,
                old_line: None,
                new_line: None,
                content: raw.to_string(),
            });
        } else if let Some(rest) = raw.strip_prefix('+') {
            let current_new = new_num;
            if let Some(n) = new_num.as_mut() {
                *n += 1;
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Addition,
                old_line: None,
                new_line: current_new,
                content: rest.to_string(),
            });
        } else if let Some(rest) = raw.strip_prefix('-') {
            let current_old = old_num;
            if let Some(n) = old_num.as_mut() {
                *n += 1;
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Deletion,
                old_line: current_old,
                new_line: None,
                content: rest.to_string(),
            });
        } else if let Some(rest) = raw.strip_prefix(' ') {
            let current_old = old_num;
            let current_new = new_num;
            if let Some(n) = old_num.as_mut() {
                *n += 1;
            }
            if let Some(n) = new_num.as_mut() {
                *n += 1;
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: current_old,
                new_line: current_new,
                content: rest.to_string(),
            });
        } else if raw.starts_with('\\') {
            lines.push(DiffLine {
                kind: DiffLineKind::Meta,
                old_line: None,
                new_line: None,
                content: raw.to_string(),
            });
        } else {
            let current_old = old_num;
            let current_new = new_num;
            if let Some(n) = old_num.as_mut() {
                *n += 1;
            }
            if let Some(n) = new_num.as_mut() {
                *n += 1;
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: current_old,
                new_line: current_new,
                content: raw.to_string(),
            });
        }
    }

    lines
}

fn parse_hunk_header(header: &str) -> Option<(u32, u32)> {
    // Format: @@ -10,7 +10,9 @@ optional context
    let inner = header.strip_prefix("@@")?.split("@@").next()?.trim();
    let mut parts = inner.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;

    let old_start = old_part.split(',').next()?.parse::<u32>().ok()?;
    let new_start = new_part.split(',').next()?.parse::<u32>().ok()?;
    Some((old_start, new_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hunks_and_line_numbers() {
        let patch = "\
@@ -12,4 +12,5 @@ fn demo() {
 let a = 1;
-let b = 2;
+let b = 3;
+let c = 4;
 println!(\"{a}\");
\\ No newline at end of file";

        let parsed = parse_unified_patch(patch);
        assert_eq!(parsed.len(), 7);

        assert_eq!(parsed[0].kind, DiffLineKind::HunkHeader);
        assert_eq!(parsed[0].old_line, None);
        assert_eq!(parsed[0].new_line, None);

        assert_eq!(parsed[1].kind, DiffLineKind::Context);
        assert_eq!(parsed[1].old_line, Some(12));
        assert_eq!(parsed[1].new_line, Some(12));
        assert_eq!(parsed[1].content, "let a = 1;");

        assert_eq!(parsed[2].kind, DiffLineKind::Deletion);
        assert_eq!(parsed[2].old_line, Some(13));
        assert_eq!(parsed[2].new_line, None);
        assert_eq!(parsed[2].content, "let b = 2;");

        assert_eq!(parsed[3].kind, DiffLineKind::Addition);
        assert_eq!(parsed[3].old_line, None);
        assert_eq!(parsed[3].new_line, Some(13));
        assert_eq!(parsed[3].content, "let b = 3;");

        assert_eq!(parsed[4].kind, DiffLineKind::Addition);
        assert_eq!(parsed[4].old_line, None);
        assert_eq!(parsed[4].new_line, Some(14));
        assert_eq!(parsed[4].content, "let c = 4;");

        assert_eq!(parsed[5].kind, DiffLineKind::Context);
        assert_eq!(parsed[5].old_line, Some(14));
        assert_eq!(parsed[5].new_line, Some(15));

        assert_eq!(parsed[6].kind, DiffLineKind::Meta);
    }
}
