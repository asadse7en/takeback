use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Component, Path};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub files: Vec<String>,
    pub tree: Vec<PreviewNode>,
    pub warnings: Vec<String>,
    pub required_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewNode {
    pub name: String,
    pub folder: bool,
    pub tag: Option<String>,
    pub file_count: usize,
    pub more_files: usize,
    pub album_folder: bool,
    pub children: Vec<PreviewNode>,
}

pub fn tree_from_placements(
    root: &Path,
    placements: &[crate::planner::Placement],
    album_names: &HashSet<String>,
) -> Vec<PreviewNode> {
    let mut root_node = PreviewNode {
        name: root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned()),
        folder: true,
        tag: None,
        file_count: 0,
        more_files: 0,
        album_folder: false,
        children: Vec::new(),
    };

    for placement in placements {
        let destination = Path::new(&placement.dest);
        let Ok(relative) = destination.strip_prefix(root) else {
            continue;
        };
        let parts = relative
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>();
        insert_preview_path(
            &mut root_node,
            &parts,
            placement.tags.first().cloned(),
            album_names,
        );
    }

    finalize_preview_node(&mut root_node);
    vec![root_node]
}

fn insert_preview_path(
    node: &mut PreviewNode,
    parts: &[String],
    tag: Option<String>,
    album_names: &HashSet<String>,
) {
    let Some((name, remaining)) = parts.split_first() else {
        return;
    };
    let is_file = remaining.is_empty();
    let child_index = node
        .children
        .iter()
        .position(|child| child.name.eq_ignore_ascii_case(name) && child.folder != is_file);
    let index = child_index.unwrap_or_else(|| {
        node.children.push(PreviewNode {
            name: name.clone(),
            folder: !is_file,
            tag: if is_file { tag.clone() } else { None },
            file_count: if is_file { 1 } else { 0 },
            more_files: 0,
            album_folder: !is_file && album_names.contains(&name.to_lowercase()),
            children: Vec::new(),
        });
        node.children.len() - 1
    });
    if !is_file {
        node.children[index].album_folder |= album_names.contains(&name.to_lowercase());
        insert_preview_path(&mut node.children[index], remaining, tag, album_names);
    }
}

fn finalize_preview_node(node: &mut PreviewNode) -> usize {
    if !node.folder {
        node.file_count = 1;
        return 1;
    }

    for child in &mut node.children {
        finalize_preview_node(child);
    }
    node.file_count = node.children.iter().map(|child| child.file_count).sum();
    node.children.sort_by(compare_preview_nodes);

    let mut visible_files = 0;
    let mut more_files = 0;
    node.children.retain(|child| {
        if child.folder {
            true
        } else if visible_files < 3 {
            visible_files += 1;
            true
        } else {
            more_files += 1;
            false
        }
    });
    node.more_files = more_files;
    node.file_count
}

fn compare_preview_nodes(left: &PreviewNode, right: &PreviewNode) -> Ordering {
    match (left.folder, right.folder) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        _ => {}
    }
    if left.folder {
        match (
            left.name.eq_ignore_ascii_case("Unsorted"),
            right.name.eq_ignore_ascii_case("Unsorted"),
        ) {
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            _ => {}
        }
    }
    left.name.to_lowercase().cmp(&right.name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{Placement, PlacementKind};
    use std::collections::HashSet;

    fn placement(root: &Path, relative: &str) -> Placement {
        Placement {
            src: format!("source::{relative}"),
            dest: root.join(relative).to_string_lossy().into_owned(),
            kind: PlacementKind::Original,
            tags: Vec::new(),
            live_action: None,
        }
    }

    #[test]
    fn tree_groups_paths_and_keeps_link_tags() {
        let root = Path::new("Photo Library");
        let placements = vec![
            Placement {
                src: "source/photo.jpg".to_string(),
                dest: root
                    .join("2024")
                    .join("05")
                    .join("photo.jpg")
                    .to_string_lossy()
                    .into(),
                kind: PlacementKind::Original,
                tags: Vec::new(),
                live_action: None,
            },
            Placement {
                src: "source/photo.jpg".to_string(),
                dest: root
                    .join("Favorites")
                    .join("photo.jpg")
                    .to_string_lossy()
                    .into(),
                kind: PlacementKind::Link,
                tags: vec!["Link".to_string()],
                live_action: None,
            },
        ];

        let tree = tree_from_placements(root, &placements, &HashSet::new());
        assert_eq!(tree[0].name, "Photo Library");
        assert_eq!(tree[0].children.len(), 2);
        assert_eq!(tree[0].file_count, 2);
        assert!(tree[0].children.iter().any(|node| node.name == "Favorites"
            && node.file_count == 1
            && node.children[0].tag.as_deref() == Some("Link")));
    }

    #[test]
    fn tree_counts_all_files_sorts_folders_and_limits_direct_files() {
        let root = Path::new("Photo Library");
        let placements = [
            "Alpha/a.jpg",
            "Alpha/b.jpg",
            "Alpha/c.jpg",
            "Alpha/d.jpg",
            "Alpha/e.jpg",
            "Alpha/Nested/nested.jpg",
            "Zoo/z.jpg",
            "Unsorted/u.jpg",
            "Beta/beta.jpg",
        ]
        .iter()
        .map(|path| placement(root, path))
        .collect::<Vec<_>>();
        let tree = tree_from_placements(root, &placements, &HashSet::from(["alpha".to_string()]));
        let root_node = &tree[0];

        assert_eq!(root_node.file_count, 9);
        assert_eq!(
            root_node
                .children
                .iter()
                .map(|node| node.name.as_str())
                .collect::<Vec<_>>(),
            ["Alpha", "Beta", "Zoo", "Unsorted"]
        );
        let alpha = root_node
            .children
            .iter()
            .find(|node| node.name == "Alpha")
            .expect("find album folder");
        assert!(alpha.album_folder);
        assert_eq!(alpha.file_count, 6);
        assert_eq!(alpha.more_files, 2);
        assert_eq!(alpha.children.iter().filter(|node| !node.folder).count(), 3);
        assert_eq!(alpha.children[0].name, "Nested");
        assert_eq!(alpha.children[0].file_count, 1);
    }
}
