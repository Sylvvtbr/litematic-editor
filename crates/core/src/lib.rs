pub mod app;
pub mod catalog;
pub mod checklist;
pub mod i18n;
pub mod litematic;
pub mod material_list;

/// Raiz do repositorio (util para testes e caminhos de assets).
pub fn project_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
