use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::material_list::MaterialList;

/// Uma lista de materiais (.json) carregada na aba de checklist,
/// com o numero de vezes que a schematic sera construida.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoadedList {
    pub file_name: String,
    pub path: PathBuf,
    pub list: MaterialList,
    pub builds: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedList {
    pub file_name: String,
    pub path: PathBuf,
    pub list: MaterialList,
    pub builds: u32,
}

/// Estado completo da checklist, salvo automaticamente e exportavel/importavel.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChecklistState {
    pub version: u32,
    pub lists: Vec<SavedList>,
    pub checked: Vec<String>,
}

pub struct Checklist {
    pub lists: Vec<LoadedList>,
    /// IDs dos itens ja marcados como coletados.
    pub checked: HashSet<String>,
}

impl Checklist {
    pub fn new() -> Self {
        Self {
            lists: Vec::new(),
            checked: HashSet::new(),
        }
    }

    /// Arquivo de estado local (appdata do usuario), sobrescrevivel com LITEMATIC_STATE_FILE.
    pub fn state_path() -> Option<PathBuf> {
        if let Ok(p) = std::env::var("LITEMATIC_STATE_FILE") {
            return Some(PathBuf::from(p));
        }
        #[cfg(windows)]
        let dir = std::env::var("APPDATA").ok().map(PathBuf::from);
        #[cfg(not(windows))]
        let dir = std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join(".config"));
        dir.map(|d| d.join("LitematicEditor").join("checklist_state.json"))
    }

    pub fn to_state(&self) -> ChecklistState {
        ChecklistState {
            version: 1,
            lists: self
                .lists
                .iter()
                .map(|l| SavedList {
                    file_name: l.file_name.clone(),
                    path: l.path.clone(),
                    list: l.list.clone(),
                    builds: l.builds,
                })
                .collect(),
            checked: self.checked.iter().cloned().collect(),
        }
    }

    pub fn from_state(state: ChecklistState) -> Self {
        Self {
            lists: state
                .lists
                .into_iter()
                .map(|l| LoadedList {
                    file_name: l.file_name,
                    path: l.path,
                    list: l.list,
                    builds: l.builds.max(1),
                })
                .collect(),
            checked: state.checked.into_iter().collect(),
        }
    }

    pub fn load_saved() -> Self {
        let Some(path) = Self::state_path() else { return Self::new() };
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<ChecklistState>(&text) {
                Ok(state) => Self::from_state(state),
                Err(_) => Self::new(),
            },
            Err(_) => Self::new(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::state_path() else { return Ok(()) };
        let text = serde_json::to_string_pretty(&self.to_state()).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // Escrita atomica para nao corromper o progresso se o programa fechar no meio
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_file(&mut self, path: &Path) -> Result<(), String> {
        let list = MaterialList::from_file(path)?;
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        if self.lists.iter().any(|l| l.path == path) {
            return Err(format!("'{file_name}' já foi adicionada"));
        }
        self.lists.push(LoadedList {
            file_name,
            path: path.to_path_buf(),
            list,
            builds: 1,
        });
        let _ = self.save();
        Ok(())
    }

    pub fn add_state_file(&mut self, path: &Path) -> Result<bool, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("JSON inválido: {e}"))?;
        // Um arquivo de estado tem "lists" e "checked"; um JSON de materiais tem "items"
        if value.get("lists").is_some() && value.get("checked").is_some() {
            let state: ChecklistState = serde_json::from_value(value).map_err(|e| format!("Estado inválido: {e}"))?;
            let restored = Self::from_state(state);
            self.lists = restored.lists;
            self.checked = restored.checked;
            let _ = self.save();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Soma os itens de todas as listas multiplicados por `builds`.
    pub fn totals(&self) -> BTreeMap<String, u64> {
        let mut totals: BTreeMap<String, u64> = BTreeMap::new();
        for loaded in &self.lists {
            let mult = loaded.builds.max(1) as u64;
            for entry in &loaded.list.items {
                *totals.entry(entry.id.clone()).or_insert(0) += entry.count.saturating_mul(mult);
            }
        }
        totals
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.checked.remove(id) {
            self.checked.insert(id.to_string());
        }
        let _ = self.save();
    }

    pub fn clear_checks(&mut self) {
        self.checked.clear();
        let _ = self.save();
    }

    pub fn remove_list(&mut self, idx: usize) {
        if idx < self.lists.len() {
            self.lists.remove(idx);
            let _ = self.save();
        }
    }

    pub fn set_builds(&mut self, idx: usize, builds: u32) {
        if let Some(l) = self.lists.get_mut(idx) {
            l.builds = builds;
            let _ = self.save();
        }
    }

    pub fn collected_count(&self, totals: &BTreeMap<String, u64>) -> usize {
        totals.keys().filter(|id| self.checked.contains(*id)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_json() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Casa Medieval 1.json")
    }

    #[test]
    fn adds_multiple_and_multiplies() {
        let mut c = Checklist::new();
        let p = example_json();
        c.add_file(&p).unwrap();
        c.add_file(&p).unwrap_err(); // duplicado
        c.set_builds(0, 3);
        let totals = c.totals();
        assert_eq!(totals.get("minecraft:cobblestone"), Some(&240));
        assert_eq!(totals.len(), 31);
        c.toggle("minecraft:cobblestone");
        assert_eq!(c.collected_count(&totals), 1);
    }

    #[test]
    fn state_roundtrip_preserves_lists_and_checks() {
        let mut c = Checklist::new();
        c.add_file(&example_json()).unwrap();
        c.set_builds(0, 2);
        c.toggle("minecraft:cobblestone");

        let state = serde_json::to_string(&c.to_state()).unwrap();
        let restored = Checklist::from_state(serde_json::from_str(&state).unwrap());
        assert_eq!(restored.lists.len(), 1);
        assert_eq!(restored.lists[0].builds, 2);
        assert_eq!(restored.lists[0].list.items.len(), 31);
        assert!(restored.checked.contains("minecraft:cobblestone"));
        assert_eq!(restored.totals().get("minecraft:cobblestone"), Some(&160));
    }
}
