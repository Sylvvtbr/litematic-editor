use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::material_list::MaterialList;

/// Uma lista de materiais (.json) carregada na aba de checklist,
/// com o numero de vezes que a schematic sera construida.
pub struct LoadedList {
    pub file_name: String,
    #[allow(dead_code)]
    pub path: PathBuf,
    pub list: MaterialList,
    pub builds: u32,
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
        Ok(())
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
    }

    pub fn collected_count(&self, totals: &BTreeMap<String, u64>) -> usize {
        totals.keys().filter(|id| self.checked.contains(*id)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn adds_multiple_and_multiplies() {
        let mut c = Checklist::new();
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Casa Medieval 1.json");
        c.add_file(&p).unwrap();
        c.add_file(&p).unwrap_err(); // duplicado
        c.lists[0].builds = 3;
        let totals = c.totals();
        assert_eq!(totals.get("minecraft:cobblestone"), Some(&240));
        assert_eq!(totals.len(), 31);
        c.toggle("minecraft:cobblestone");
        assert_eq!(c.collected_count(&totals), 1);
    }
}
