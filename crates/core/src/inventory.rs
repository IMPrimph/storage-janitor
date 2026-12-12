//! Sorts a scanned tree into categories ("rooms") using the knowledge base in
//! `locations.json`: every byte of the tree lands in exactly one category, split
//! into boxes (the items a user reads and acts on), each tied to the location
//! entry that explains it.

use crate::tree::{small_files_name, Node, NodeKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[cfg(windows)]
const LOCATIONS_JSON: &str = include_str!("windows/locations.json");
#[cfg(not(windows))]
const LOCATIONS_JSON: &str = include_str!("locations.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Regenerates on its own — removing it loses nothing.
    Safe,
    /// Removable, but the user loses something or should decide.
    Review,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum BoxMode {
    /// The location itself is one box.
    #[serde(rename = "self")]
    Whole,
    /// Each thing inside the location is its own box.
    Children,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Part of what macOS's Storage settings lumps into "System Data".
    #[serde(default)]
    pub system_data: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub path: String,
    pub category: String,
    #[serde(skip_serializing)]
    boxes: BoxMode,
    pub title: String,
    pub verdict: Verdict,
    pub description: String,
    #[serde(default)]
    pub why: Option<String>,
    /// Bundle ids of apps that own this location: removal waits until they quit.
    #[serde(default)]
    pub apps: Vec<String>,
}

impl Location {
    /// An explanation for something found by shape rather than by a fixed location
    /// (a project's node_modules, a large old file). `path` is empty: it isn't a
    /// knowledge-base location.
    pub fn custom(category: &str, title: &str, verdict: Verdict, description: String, why: &str) -> Self {
        Self {
            path: String::new(),
            category: category.into(),
            boxes: BoxMode::Whole,
            title: title.into(),
            verdict,
            description,
            why: Some(why.into()),
            apps: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct KnowledgeDocument {
    categories: Vec<Category>,
    locations: Vec<Location>,
}

/// The categories and known locations, loaded from the embedded `locations.json`.
#[derive(Clone)]
pub struct KnowledgeBase {
    pub categories: Vec<Category>,
    pub locations: Vec<Location>,
}

impl KnowledgeBase {
    pub fn load_default() -> Result<Self, serde_json::Error> {
        let document: KnowledgeDocument = serde_json::from_str(LOCATIONS_JSON)?;
        Ok(Self {
            categories: document.categories,
            locations: document.locations,
        })
    }
}

/// One item the user sees inside a category.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryBox {
    /// User-facing path (`/Users/you/Library/Caches/Foo`); empty for rolled-up small files.
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub file_count: u64,
    pub unreadable_folders: u64,
    pub is_folder: bool,
    /// Index into `KnowledgeBase::locations` of the entry that explains this box.
    pub location: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub id: String,
    pub bytes: u64,
    pub file_count: u64,
    /// Largest first.
    pub boxes: Vec<InventoryBox>,
}

/// Path trie over `locations`, by path component; `*` matches any one component.
#[derive(Default)]
struct PatternNode {
    location: Option<usize>,
    children: HashMap<String, PatternNode>,
    wildcard: Option<Box<PatternNode>>,
}

impl PatternNode {
    fn insert(&mut self, components: &[&str], location: usize) {
        let Some((first, rest)) = components.split_first() else {
            self.location = Some(location);
            return;
        };
        let child = if *first == "*" {
            self.wildcard.get_or_insert_with(Box::default)
        } else {
            self.children.entry((*first).to_string()).or_default()
        };
        child.insert(rest, location);
    }

    /// Exact name beats the wildcard.
    fn child(&self, name: &str) -> Option<&PatternNode> {
        self.children.get(name).or(self.wildcard.as_deref())
    }

    fn has_deeper_patterns(&self) -> bool {
        !self.children.is_empty() || self.wildcard.is_some()
    }
}

fn pattern_trie(home: &str, knowledge: &KnowledgeBase) -> PatternNode {
    let mut patterns = PatternNode::default();
    for (index, location) in knowledge.locations.iter().enumerate() {
        let expanded = match location.path.strip_prefix('~') {
            Some(rest) => format!("{home}{rest}"),
            None => location.path.clone(),
        };
        let components: Vec<&str> = expanded.split('/').filter(|part| !part.is_empty()).collect();
        patterns.insert(&components, index);
    }
    patterns
}

/// The knowledge base's locations arranged for looking up paths. Building it costs a walk over
/// every location, so anything looking up many paths builds one and keeps it.
pub struct PathRules<'a> {
    patterns: PatternNode,
    knowledge: &'a KnowledgeBase,
}

impl<'a> PathRules<'a> {
    pub fn new(home: &str, knowledge: &'a KnowledgeBase) -> Self {
        Self { patterns: pattern_trie(home, knowledge), knowledge }
    }

    /// Index of the location entry that explains `path` (the most specific match).
    pub fn explain(&self, path: &str) -> Option<usize> {
        let mut node = &self.patterns;
        let mut best = self.patterns.location;
        for component in path.split('/').filter(|part| !part.is_empty()) {
            match node.child(component) {
                Some(next) => {
                    node = next;
                    best = next.location.or(best);
                }
                None => break,
            }
        }
        best
    }

    /// Index of the location entry `path` is the folder of, when that entry's rule is about the
    /// things inside it (`/Applications`: each app in it) rather than about the folder itself.
    pub fn contents(&self, path: &str) -> Option<usize> {
        let own = path
            .split('/')
            .filter(|part| !part.is_empty())
            .try_fold(&self.patterns, |node, component| node.child(component))?
            .location?;
        (self.knowledge.locations[own].boxes == BoxMode::Children).then_some(own)
    }
}

/// Sorts `root` (a scan of the Data volume) into categories. `home` is the user's
/// home as a user-facing path, e.g. `/Users/you`.
pub fn build_inventory(root: &Node, home: &str, knowledge: &KnowledgeBase) -> Vec<CategoryTotal> {
    let patterns = pattern_trie(home, knowledge);
    let root_location = patterns.location.expect("locations.json maps '/'");

    let mut sorter = Sorter {
        knowledge,
        totals: HashMap::new(),
    };
    sorter.sort_children(root, "", &patterns, root_location, false);

    let mut totals: Vec<CategoryTotal> = knowledge
        .categories
        .iter()
        .filter_map(|category| sorter.totals.remove(&category.id))
        .filter(|total| total.bytes > 0)
        .collect();
    for total in &mut totals {
        total.boxes.sort_by_key(|item| std::cmp::Reverse(item.bytes));
    }
    totals.sort_by_key(|total| std::cmp::Reverse(total.bytes));
    totals
}

struct Sorter<'a> {
    knowledge: &'a KnowledgeBase,
    totals: HashMap<String, CategoryTotal>,
}

impl Sorter<'_> {
    /// Sorts each child of `node` (at user-facing `path`). `inherited` is the
    /// location governing `node`; `as_boxes` means its children are boxes.
    fn sort_children(
        &mut self,
        node: &Node,
        path: &str,
        patterns: &PatternNode,
        inherited: usize,
        as_boxes: bool,
    ) {
        for child in &node.children {
            if child.kind == NodeKind::SmallFiles {
                self.add_box(child, small_files_name(child.file_count), String::new(), inherited);
                continue;
            }
            let child_path = format!("{path}/{}", child.name);
            let child_patterns = patterns.child(&child.name);
            let matched = child_patterns.and_then(|pattern| pattern.location);
            let governing = matched.unwrap_or(inherited);
            let deeper = child_patterns.is_some_and(PatternNode::has_deeper_patterns);

            if deeper {
                let children_are_boxes = match matched {
                    Some(location) => self.knowledge.locations[location].boxes == BoxMode::Children,
                    None => as_boxes,
                };
                self.sort_children(child, &child_path, child_patterns.unwrap(), governing, children_are_boxes);
            } else if matched.is_some_and(|location| {
                self.knowledge.locations[location].boxes == BoxMode::Children
            }) {
                for grandchild in &child.children {
                    let (name, grandchild_path) = match grandchild.kind {
                        NodeKind::SmallFiles => (small_files_name(grandchild.file_count), String::new()),
                        _ => (grandchild.name.to_string(), format!("{child_path}/{}", grandchild.name)),
                    };
                    self.add_box(grandchild, name, grandchild_path, governing);
                }
            } else {
                self.add_box(child, child.name.to_string(), child_path, governing);
            }
        }
    }

    fn add_box(&mut self, node: &Node, name: String, path: String, location: usize) {
        let category = &self.knowledge.locations[location].category;
        let total = self
            .totals
            .entry(category.clone())
            .or_insert_with(|| CategoryTotal {
                id: category.clone(),
                bytes: 0,
                file_count: 0,
                boxes: Vec::new(),
            });
        total.bytes += node.size;
        total.file_count += node.file_count;
        total.boxes.push(InventoryBox {
            is_folder: node.kind == NodeKind::Folder,
            path,
            name,
            bytes: node.size,
            file_count: node.file_count,
            unreadable_folders: node.unreadable,
            location,
        });
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use crate::tree::{scan, ScanProgress};
    use std::fs;
    use std::path::Path;
    use tempfile::tempdir;

    fn write_file(path: &Path, byte_count: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; byte_count]).unwrap();
    }

    fn inventory_of(root: &Path) -> (Vec<CategoryTotal>, KnowledgeBase) {
        let knowledge = KnowledgeBase::load_default().unwrap();
        let tree = scan(root, &ScanProgress::default());
        (build_inventory(&tree, "/Users/test", &knowledge), knowledge)
    }

    fn category<'a>(totals: &'a [CategoryTotal], id: &str) -> &'a CategoryTotal {
        totals.iter().find(|total| total.id == id).unwrap_or_else(|| panic!("no {id}"))
    }

    #[test]
    fn knowledge_base_is_consistent() {
        let knowledge = KnowledgeBase::load_default().expect("locations.json parses");
        for location in &knowledge.locations {
            assert!(
                knowledge.categories.iter().any(|category| category.id == location.category),
                "{} points at unknown category {}",
                location.path,
                location.category
            );
        }
    }

    /// Safe means "may be deleted for good, in one click". Every such rule is listed
    /// here so a new one can't slip in unnoticed: adding one means changing this test.
    #[test]
    fn the_safe_locations_are_exactly_these() {
        let knowledge = KnowledgeBase::load_default().unwrap();
        let mut safe: Vec<&str> = knowledge
            .locations
            .iter()
            .filter(|location| location.verdict == Verdict::Safe)
            .map(|location| location.path.as_str())
            .collect();
        safe.sort_unstable();
        let expected = [
            "~/.Trash",
            "~/.cache/uv",
            "~/.npm/_cacache",
            "~/.npm/_npx",
            "~/Library/Caches/BraveSoftware",
            "~/Library/Caches/CocoaPods",
            "~/Library/Caches/Firefox",
            "~/Library/Caches/Google/Chrome",
            "~/Library/Caches/Homebrew",
            "~/Library/Caches/Microsoft Edge",
            "~/Library/Caches/Yarn",
            "~/Library/Caches/com.apple.Safari",
            "~/Library/Caches/com.apple.dt.Xcode",
            "~/Library/Caches/com.microsoft.VSCode.ShipIt",
            "~/Library/Caches/com.operasoftware.Opera",
            "~/Library/Caches/com.tinyspeck.slackmacgap.ShipIt",
            "~/Library/Caches/company.thebrowser.Browser",
            "~/Library/Caches/go-build",
            "~/Library/Caches/node-gyp",
            "~/Library/Caches/pip",
            "~/Library/Caches/pnpm",
            "~/Library/Developer/Xcode/DerivedData",
            "~/Library/Developer/Xcode/iOS DeviceSupport",
            "~/Library/Developer/Xcode/watchOS DeviceSupport",
            "~/Library/Logs",
        ];
        assert_eq!(safe, expected);
    }

    #[test]
    fn every_byte_lands_in_exactly_one_category() {
        let disk = tempdir().unwrap();
        let home = disk.path().join("Users/test");
        write_file(&home.join("Library/Caches/com.example.app/blob"), 3 << 20);
        write_file(&home.join("Library/Caches/Google/Chrome/Default/data"), 2 << 20);
        write_file(&home.join("Documents/thesis.pdf"), 2 << 20);
        write_file(&home.join("Projects/app/main.rs"), 100);
        write_file(&home.join(".npm/_cacache/index"), 2 << 20);
        write_file(&home.join(".npm/_logs/debug.log"), 100);
        write_file(&disk.path().join("Applications/Big.app/Contents/binary"), 4 << 20);
        write_file(&disk.path().join("private/var/db/something"), 1 << 20);
        write_file(&disk.path().join("Users/other/secret"), 100);

        let (totals, knowledge) = inventory_of(disk.path());
        let tree = scan(disk.path(), &ScanProgress::default());
        let sum: u64 = totals.iter().map(|total| total.bytes).sum();
        assert_eq!(sum, tree.size, "categories account for the whole tree");

        let caches = category(&totals, "caches");
        let app_cache = caches.boxes.iter().find(|item| item.name == "com.example.app").unwrap();
        assert_eq!(app_cache.path, "/Users/test/Library/Caches/com.example.app");
        assert_eq!(knowledge.locations[app_cache.location].verdict, Verdict::Review);
        let chrome = caches.boxes.iter().find(|item| item.name == "Chrome").unwrap();
        assert_eq!(knowledge.locations[chrome.location].verdict, Verdict::Safe, "specific rule wins");

        let developer = category(&totals, "developer");
        let npm_cache = developer.boxes.iter().find(|item| item.name == "_cacache").unwrap();
        assert_eq!(knowledge.locations[npm_cache.location].title, "npm cache");

        assert!(category(&totals, "applications").boxes.iter().any(|item| item.name == "Big.app"));
        assert!(category(&totals, "documents").boxes.iter().any(|item| item.name == "thesis.pdf"));
        assert!(category(&totals, "home_other").boxes.iter().any(|item| item.name == "Projects"));
        assert!(category(&totals, "other_users").boxes.iter().any(|item| item.name == "other"));
        assert!(category(&totals, "system_files").bytes > 0);
    }

    #[test]
    fn explains_paths_by_most_specific_location() {
        let knowledge = KnowledgeBase::load_default().unwrap();
        let rules = PathRules::new("/Users/test", &knowledge);
        let title = |path: &str| rules.explain(path).map(|index| knowledge.locations[index].title.clone());
        assert_eq!(title("/Users/test/.npm/_cacache/index-v5").as_deref(), Some("npm cache"));
        assert_eq!(title("/Users/test/Library/Caches/com.foo").as_deref(), Some("App cache"));
        assert_eq!(title("/Users/someone").as_deref(), Some("Another account"));
        assert_eq!(title("/Users/test/Projects").as_deref(), Some("Your home folder"));
        assert_eq!(title("/etc").as_deref(), Some("System files"));
    }

    #[test]
    fn tells_a_folder_whose_rule_is_about_its_contents_from_an_item() {
        let knowledge = KnowledgeBase::load_default().unwrap();
        let rules = PathRules::new("/Users/test", &knowledge);
        let rule = |path: &str| rules.contents(path).map(|index| knowledge.locations[index].title.clone());
        assert_eq!(rule("/Applications").as_deref(), Some("Application"));
        assert_eq!(rule("/Users/test/Library/Caches").as_deref(), Some("App cache"));
        assert_eq!(rule("/private/var/folders/ab/cd/C").as_deref(), Some("Private cache"), "a wildcard stands for one folder");
        assert_eq!(rule("/Applications/Foo.app"), None, "an item inside such a folder");
        assert_eq!(rule("/Users/test/Library/Caches/Google/Chrome"), None, "a rule about the folder itself");
        assert_eq!(rule("/Users/test/Projects"), None, "a folder with no rule of its own");
    }

    #[test]
    fn a_single_small_file_is_not_called_files() {
        let disk = tempdir().unwrap();
        write_file(&disk.path().join("Users/test/Documents/note.txt"), 10);
        write_file(&disk.path().join("Users/test/Downloads/a.txt"), 10);
        write_file(&disk.path().join("Users/test/Downloads/b.txt"), 10);
        let (totals, _) = inventory_of(disk.path());
        assert_eq!(category(&totals, "documents").boxes[0].name, "1 small file");
        assert_eq!(category(&totals, "downloads").boxes[0].name, "2 small files");
    }

    #[test]
    fn categories_are_sorted_largest_first() {
        let disk = tempdir().unwrap();
        write_file(&disk.path().join("Users/test/Downloads/big.dmg"), 5 << 20);
        write_file(&disk.path().join("Users/test/Documents/small.txt"), 100);
        let (totals, _) = inventory_of(disk.path());
        assert_eq!(totals[0].id, "downloads");
    }
}

#[cfg(test)]
mod windows_rule_tests {
    use super::*;

    #[test]
    fn windows_system_personal_and_cache_items_have_distinct_verdicts() {
        let document: KnowledgeDocument = serde_json::from_str(include_str!("windows/locations.json")).unwrap();
        let knowledge = KnowledgeBase { categories: document.categories, locations: document.locations };
        let rules = PathRules::new("/Users/Test", &knowledge);
        for (path, expected) in [
            ("/Windows/System32", Verdict::Keep),
            ("/Program Files/Editor", Verdict::Keep),
            ("/Users/Other/Downloads/setup.msi", Verdict::Keep),
            ("/Users/Test/AppData/Local/Temp/session", Verdict::Keep),
            ("/Users/Test/Downloads/setup.msi", Verdict::Review),
            ("/Users/Test/AppData/Local/pip/Cache", Verdict::Safe),
            ("/Users/Test/AppData/Local/Google/Chrome/User Data/Default/Cache/Cache_Data", Verdict::Safe),
            ("/Users/Test/AppData/Local/Google/Chrome/User Data/Default/IndexedDB", Verdict::Keep),
        ] {
            assert_eq!(knowledge.locations[rules.explain(path).unwrap()].verdict, expected, "{path}");
        }
        for rule in &knowledge.locations {
            assert!(knowledge.categories.iter().any(|cat| cat.id == rule.category));
        }
    }
}
