//! Times a full tree scan: `cargo run --release -p storage-janitor-core --example scan_bench -- <path>`

use std::path::Path;
use std::time::Instant;
use storage_janitor_core::inventory::{build_inventory, KnowledgeBase};
use storage_janitor_core::tree::{scan, Node, NodeKind, ScanProgress};
use storage_janitor_core::volume::disk_breakdown;

fn count_nodes(node: &Node) -> (u64, u64) {
    let folders = u64::from(node.kind == NodeKind::Folder);
    node.children.iter().fold((folders, 1), |(folder_total, node_total), child| {
        let (child_folders, child_nodes) = count_nodes(child);
        (folder_total + child_folders, node_total + child_nodes)
    })
}

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| "/System/Volumes/Data".into());
    let started = Instant::now();
    let tree = scan(Path::new(&root), &ScanProgress::default());
    let elapsed = started.elapsed();
    let (folders, nodes) = count_nodes(&tree);
    println!(
        "{root}: {:.2} GB on disk, {} files, {folders} folders, {nodes} nodes, {} unreadable folders, in {elapsed:.2?}",
        tree.size as f64 / 1e9,
        tree.file_count,
        tree.unreadable,
    );
    if std::env::var("SHOW_UNREADABLE").is_ok() {
        let mut found = Vec::new();
        unreadable_roots(&tree, "", &mut found);
        for path in found.iter().take(40) {
            println!("  unreadable: {path}");
        }
    }
    let knowledge = KnowledgeBase::load_default().expect("knowledge base");
    let home = std::env::var("HOME").unwrap_or_default();
    let sorted = Instant::now();
    let totals = build_inventory(&tree, &home, &knowledge);
    println!("inventory built in {:.2?}", sorted.elapsed());
    for total in &totals {
        let top: Vec<String> = total
            .boxes
            .iter()
            .take(3)
            .map(|item| format!("{} {:.1}", item.name, item.bytes as f64 / 1e9))
            .collect();
        println!("  {:>7.2} GB  {:<16} {}", total.bytes as f64 / 1e9, total.id, top.join(" · "));
    }
    if let Some(breakdown) = disk_breakdown() {
        let gb = |bytes: u64| bytes as f64 / 1e9;
        println!(
            "container {:.1} GB · free {:.1} · purgeable {:.1} · other volumes {:.1} · snapshots {}",
            gb(breakdown.container_bytes),
            gb(breakdown.free_bytes),
            gb(breakdown.purgeable_bytes),
            gb(breakdown.other_volumes_bytes),
            breakdown.local_snapshots.len()
        );
        for volume in &breakdown.volumes {
            println!("  {:>7.2} GB  {}", gb(volume.used_bytes), volume.label);
        }
    }
}

/// Folders at the top of each unreadable subtree, for spotting what access is missing.
#[allow(dead_code)]
fn unreadable_roots(node: &Node, path: &str, found: &mut Vec<String>) {
    if node.unreadable == 0 {
        return;
    }
    if node.children.is_empty() {
        found.push(path.to_string());
    }
    for child in &node.children {
        unreadable_roots(child, &format!("{path}/{}", child.name), found);
    }
}
