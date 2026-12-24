//! AmoxliCode v1.1 - Explorador de Archivos Lateral Opcional + Indicadores Git.
//!
//! Oculto por defecto para mantener la ligereza de AmoxliCode. Se despliega a
//! voluntad (Ctrl+E o botón "Archivos") con animación suave, incluye un filtro
//! rápido instantáneo arriba para no sufrir navegando carpetas anidadas como en
//! otros IDEs, e indicadores ligeros de estado Git (`M` modificado, `+` nuevo y
//! rama actual).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

pub const TREE_WIDTH: f32 = 248.0;
pub const TREE_HEADER_HEIGHT: f32 = 30.0;
pub const TREE_FILTER_HEIGHT: f32 = 28.0;
pub const TREE_ROW_HEIGHT: f32 = 23.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitBadge {
    Clean,
    Modified,
    Untracked,
}

#[derive(Clone, Debug)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub rel_hint: Option<String>,
    pub depth: usize,
    pub is_dir: bool,
    pub is_expanded: bool,
    pub git: GitBadge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeHit {
    OpenFolderBtn,
    RefreshBtn,
    CloseBtn,
    FilterInput,
    ClearFilterBtn,
    Row(usize),
}

pub struct FileTree {
    pub is_open: bool,
    pub filter_focused: bool,
    pub filter_query: String,
    pub root_dir: Option<PathBuf>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub entries: Vec<TreeEntry>,
    pub scroll_offset: usize,
    pub git_branch: Option<String>,
    git_status: HashMap<PathBuf, GitBadge>,
    all_files_cache: Vec<PathBuf>,
    open_toggle_time: Instant,
    has_toggled: bool,
}

impl FileTree {
    pub fn new() -> Self {
        Self {
            is_open: false,
            filter_focused: false,
            filter_query: String::new(),
            root_dir: None,
            expanded_dirs: HashSet::new(),
            entries: Vec::new(),
            scroll_offset: 0,
            git_branch: None,
            git_status: HashMap::new(),
            all_files_cache: Vec::new(),
            open_toggle_time: Instant::now(),
            has_toggled: false,
        }
    }

    /// Factor 0.0..=1.0 de deslizamiento suave al abrir/cerrar.
    pub fn slide_progress(&self) -> f32 {
        if !self.has_toggled {
            return if self.is_open { 1.0 } else { 0.0 };
        }
        let elapsed = self.open_toggle_time.elapsed().as_secs_f32();
        let raw = (elapsed / 0.15).clamp(0.0, 1.0);
        // easeOutCubic
        let eased = 1.0 - (1.0 - raw).powi(3);
        if self.is_open {
            eased
        } else {
            1.0 - eased
        }
    }

    pub fn is_animating(&self) -> bool {
        self.has_toggled && self.open_toggle_time.elapsed().as_secs_f32() < 0.17
    }

    pub fn effective_width(&self) -> f32 {
        let p = self.slide_progress();
        if p <= 0.001 {
            0.0
        } else {
            (TREE_WIDTH * p).round()
        }
    }

    pub fn toggle(&mut self, fallback_file: Option<&Path>) {
        self.is_open = !self.is_open;
        self.has_toggled = true;
        self.open_toggle_time = Instant::now();
        if !self.is_open {
            self.filter_focused = false;
        } else if self.root_dir.is_none() {
            let dir = fallback_file
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .or_else(|| std::env::current_dir().ok());
            if let Some(d) = dir {
                self.set_root(d);
            }
        } else {
            self.refresh_git_only();
            self.rebuild_entries();
        }
    }

    pub fn set_root(&mut self, dir: PathBuf) {
        let canonical = std::fs::canonicalize(&dir).unwrap_or(dir);
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(canonical.clone());
        self.root_dir = Some(canonical);
        self.scroll_offset = 0;
        self.filter_query.clear();
        if !self.is_open {
            self.is_open = true;
            self.has_toggled = true;
            self.open_toggle_time = Instant::now();
        }
        self.refresh_all();
    }

    pub fn refresh_all(&mut self) {
        self.refresh_file_cache();
        self.refresh_git_only();
        self.rebuild_entries();
    }

    pub fn refresh_git_only(&mut self) {
        self.git_branch = None;
        self.git_status.clear();
        let Some(root) = &self.root_dir else {
            return;
        };

        if let Ok(out) = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
        {
            if out.status.success() {
                let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !b.is_empty() {
                    self.git_branch = Some(b);
                }
            }
        }

        let toplevel = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim().to_string()))
            .unwrap_or_else(|| root.clone());

        if let Ok(out) = Command::new("git")
            .arg("-C")
            .arg(&toplevel)
            .args(["status", "--porcelain", "-uall"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if line.len() < 4 {
                        continue;
                    }
                    let code = &line[..2];
                    let rel = line[3..].trim().trim_matches('"');
                    let full = std::fs::canonicalize(toplevel.join(rel))
                        .unwrap_or_else(|_| toplevel.join(rel));
                    let badge = if code.contains('?') {
                        GitBadge::Untracked
                    } else {
                        GitBadge::Modified
                    };
                    self.git_status.insert(full, badge);
                }
            }
        }
    }

    fn refresh_file_cache(&mut self) {
        self.all_files_cache.clear();
        let Some(root) = self.root_dir.clone() else {
            return;
        };
        collect_project_files(&root, 0, &mut self.all_files_cache);
    }

    pub fn toggle_dir(&mut self, path: &Path) {
        if self.expanded_dirs.contains(path) {
            self.expanded_dirs.remove(path);
        } else {
            self.expanded_dirs.insert(path.to_path_buf());
        }
        self.rebuild_entries();
    }

    pub fn rebuild_entries(&mut self) {
        self.entries.clear();
        let Some(root) = self.root_dir.clone() else {
            return;
        };

        let q = self.filter_query.trim().to_lowercase();
        if !q.is_empty() {
            for file in &self.all_files_cache {
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let rel = file
                    .strip_prefix(&root)
                    .unwrap_or(file)
                    .to_string_lossy()
                    .into_owned();
                if rel.to_lowercase().contains(&q) {
                    let parent_hint = file
                        .strip_prefix(&root)
                        .ok()
                        .and_then(|p| p.parent())
                        .map(|p| p.to_string_lossy().into_owned())
                        .filter(|s| !s.is_empty());
                    let git = self
                        .git_status
                        .get(file)
                        .copied()
                        .unwrap_or(GitBadge::Clean);
                    self.entries.push(TreeEntry {
                        path: file.clone(),
                        name,
                        rel_hint: parent_hint,
                        depth: 0,
                        is_dir: false,
                        is_expanded: false,
                        git,
                    });
                    if self.entries.len() >= 250 {
                        break;
                    }
                }
            }
        } else {
            self.walk_tree_dir(&root, 0);
        }

        if self.scroll_offset >= self.entries.len() {
            self.scroll_offset = self.entries.len().saturating_sub(1);
        }
    }

    fn walk_tree_dir(&mut self, dir: &Path, depth: usize) {
        if depth > 10 {
            return;
        }
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            return;
        };
        let mut items: Vec<(bool, String, PathBuf)> = read_dir
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name == ".git" || name == "node_modules" || name == "target" {
                    return None;
                }
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                Some((is_dir, name, e.path()))
            })
            .collect();

        // Carpetas primero, luego orden alfabético sin distinguir mayúsculas
        items.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });

        for (is_dir, name, path) in items {
            let expanded = is_dir && self.expanded_dirs.contains(&path);
            let git = if is_dir {
                self.dir_git_badge(&path)
            } else {
                self.git_status
                    .get(&path)
                    .copied()
                    .unwrap_or(GitBadge::Clean)
            };
            self.entries.push(TreeEntry {
                path: path.clone(),
                name,
                rel_hint: None,
                depth,
                is_dir,
                is_expanded: expanded,
                git,
            });
            if expanded {
                self.walk_tree_dir(&path, depth + 1);
            }
        }
    }

    fn dir_git_badge(&self, dir: &Path) -> GitBadge {
        let mut has_untracked = false;
        for (p, &badge) in &self.git_status {
            if p.starts_with(dir) {
                match badge {
                    GitBadge::Modified => return GitBadge::Modified,
                    GitBadge::Untracked => has_untracked = true,
                    GitBadge::Clean => {}
                }
            }
        }
        if has_untracked {
            GitBadge::Untracked
        } else {
            GitBadge::Clean
        }
    }

    pub fn scroll_by(&mut self, delta_lines: isize, visible_rows: usize) {
        let max_scroll = self.entries.len().saturating_sub(visible_rows.max(1));
        if delta_lines < 0 {
            self.scroll_offset = self.scroll_offset.saturating_sub((-delta_lines) as usize);
        } else {
            self.scroll_offset = (self.scroll_offset + delta_lines as usize).min(max_scroll);
        }
    }

    pub fn root_title(&self) -> String {
        match &self.root_dir {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string_lossy().into_owned()),
            None => "Sin carpeta".to_string(),
        }
    }

    pub fn hit_test(&self, mx: f32, my: f32, top_y: f32, bottom_y: f32) -> Option<TreeHit> {
        let w = self.effective_width();
        if w < 20.0 || mx < 0.0 || mx > w || my < top_y || my > bottom_y {
            return None;
        }
        let rel_y = my - top_y;
        if rel_y < TREE_HEADER_HEIGHT {
            if mx >= w - 28.0 {
                return Some(TreeHit::CloseBtn);
            } else if mx >= w - 56.0 {
                return Some(TreeHit::RefreshBtn);
            } else if mx >= w - 88.0 {
                return Some(TreeHit::OpenFolderBtn);
            }
            return Some(TreeHit::OpenFolderBtn);
        }
        if rel_y < TREE_HEADER_HEIGHT + TREE_FILTER_HEIGHT {
            if !self.filter_query.is_empty() && mx >= w - 30.0 {
                return Some(TreeHit::ClearFilterBtn);
            }
            return Some(TreeHit::FilterInput);
        }
        let list_y = rel_y - TREE_HEADER_HEIGHT - TREE_FILTER_HEIGHT - 4.0;
        if list_y >= 0.0 {
            let idx = self.scroll_offset + (list_y / TREE_ROW_HEIGHT) as usize;
            if idx < self.entries.len() {
                return Some(TreeHit::Row(idx));
            }
        }
        None
    }
}

fn collect_project_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 7 || out.len() >= 1800 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if out.len() >= 1800 {
            break;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | "dist" | "build" | "__pycache__" | ".next"
        ) {
            continue;
        }
        let path = entry.path();
        if let Ok(ft) = entry.file_type() {
            if ft.is_dir() {
                collect_project_files(&path, depth + 1, out);
            } else if ft.is_file() {
                out.push(path);
            }
        }
    }
}
