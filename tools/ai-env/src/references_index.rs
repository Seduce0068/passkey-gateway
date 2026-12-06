//! Regenerate `~/references/INDEX.md` by scanning `SKILL.md` files.
//!
//! The existing index was hand-maintained and had drifted five months behind.
//! This walks the tree, reads each SKILL.md frontmatter, and writes a nested
//! Markdown index grouped by the first path segment.

use crate::paths::Paths;
use crate::time;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Report {
    pub index_path: PathBuf,
    pub skills: usize,
}

pub fn run(paths: &Paths) -> Result<Report, String> {
    let root = paths.home.join("references");
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }

    let mut entries: Vec<(Vec<String>, String, String)> = Vec::new();
    walk(&root, &root, &mut entries)?;
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut tree: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (segments, title, rel) in &entries {
        let top = segments.first().cloned().unwrap_or_else(|| "(root)".into());
        tree.entry(top)
            .or_default()
            .push((title.clone(), rel.clone()));
    }

    let now = time::now_rfc3339();
    let mut md = String::new();
    md.push_str("# リファレンスインデックス\n\n");
    md.push_str(&format!("Generated: {now} by `ai-env references index`\n\n"));
    md.push_str(&format!(
        "`~/references/` 配下の `SKILL.md` {} 件を走査した結果。手動編集しない。\n\n",
        entries.len()
    ));

    for (top, items) in &tree {
        md.push_str(&format!("## {top}\n\n"));
        for (title, rel) in items {
            md.push_str(&format!("- [{title}](<{rel}>)\n"));
        }
        md.push('\n');
    }

    let index_path = root.join("INDEX.md");
    fs::write(&index_path, md).map_err(|e| format!("write {}: {e}", index_path.display()))?;

    Ok(Report {
        index_path,
        skills: entries.len(),
    })
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(Vec<String>, String, String)>) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            // Skip vendor trees that would flood the index.
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), ".git" | "node_modules" | "target" | ".mintlify") {
                continue;
            }
            walk(root, &path, out)?;
            continue;
        }
        if entry.file_name() != "SKILL.md" {
            continue;
        }
        let rel_dir = match path.parent().and_then(|p| p.strip_prefix(root).ok()) {
            Some(p) => p,
            None => continue,
        };
        let segments: Vec<String> = rel_dir
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        let title = frontmatter_name(&path).unwrap_or_else(|| {
            segments
                .last()
                .cloned()
                .unwrap_or_else(|| "SKILL".into())
        });
        let rel = format!("{}/SKILL.md", rel_dir.display());
        out.push((segments, title, rel));
    }
    Ok(())
}

fn frontmatter_name(path: &Path) -> Option<String> {
    let text = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&text);
    if !text.starts_with("---") {
        return None;
    }
    let end = text[3..].find("\n---")? + 3;
    let front = &text[3..end];
    for line in front.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("name:") {
            let value = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_reads_name() {
        let dir = std::env::temp_dir().join("ai-env-frontmatter-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("SKILL.md");
        fs::write(&path, "---\nname: demo\ndescription: x\n---\nbody\n").unwrap();
        assert_eq!(frontmatter_name(&path), Some("demo".into()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn frontmatter_without_header_is_none() {
        let dir = std::env::temp_dir().join("ai-env-frontmatter-test2");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("SKILL.md");
        fs::write(&path, "no frontmatter\n").unwrap();
        assert_eq!(frontmatter_name(&path), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
