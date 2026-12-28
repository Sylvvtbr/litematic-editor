use std::env;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    PtBr,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::PtBr => "pt-BR",
            Lang::En => "EN",
        }
    }

    /// Detecta a lingua da interface do sistema operacional.
    /// Em Windows usa GetUserDefaultUILanguage; em outros sistemas usa LANG/LC_ALL/LANGUAGE.
    /// Pode ser forcadA com LITEMATIC_LANG=pt-BR ou LITEMATIC_LANG=en.
    pub fn detect() -> Self {
        if let Ok(override_lang) = env::var("LITEMATIC_LANG") {
            let v = override_lang.to_lowercase();
            if v.starts_with("pt") {
                return Lang::PtBr;
            }
            if v.starts_with("en") {
                return Lang::En;
            }
        }

        #[cfg(windows)]
        {
            // SAFETY: funcao sem parametros, sempre segura.
            let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
            let primary = lang_id & 0x03ff;
            if primary == 0x16 {
                // LANG_PORTUGUESE (inclui pt-BR e pt-PT)
                return Lang::PtBr;
            }
            if primary == 0x09 {
                return Lang::En;
            }
        }

        #[cfg(not(windows))]
        {
            for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
                if let Ok(val) = env::var(var) {
                    let v = val.to_lowercase();
                    if v.starts_with("pt") {
                        return Lang::PtBr;
                    }
                    if v.starts_with("en") {
                        return Lang::En;
                    }
                }
            }
        }

        Lang::En
    }
}

pub struct Strings {
    pub lang: Lang,
    pub title: &'static str,
    pub load_hint: &'static str,
    pub load_button: &'static str,
    pub materials_title: &'static str,
    pub originals: &'static str,
    pub choices: &'static str,
    pub save_as: &'static str,
    pub materials_count: &'static str,
    pub modified_count: &'static str,
    pub pick_title: &'static str,
    pub search_hint: &'static str,
    pub reset: &'static str,
    pub cancel: &'static str,
    pub select: &'static str,
    pub saved: &'static str,
    pub save_error: &'static str,
    pub load_error: &'static str,
    pub results: &'static str,
    pub language: &'static str,
    pub auto: &'static str,
    pub drag_drop: &'static str,
    pub filter_litematic: &'static str,
    pub original_for: &'static str,
    pub tab_editor: &'static str,
    pub tab_checklist: &'static str,
    pub export_json: &'static str,
    pub saved_both: &'static str,
    pub json_sources: &'static str,
    pub add_json_button: &'static str,
    pub origin: &'static str,
    pub builds: &'static str,
    pub items: &'static str,
    pub collected: &'static str,
    pub clear_checks: &'static str,
    pub no_json: &'static str,
    pub remove: &'static str,
    pub filter_json: &'static str,
    pub json_error: &'static str,
    pub export_checklist: &'static str,
    pub checklist_saved: &'static str,
}

impl Strings {
    pub fn get(lang: Lang) -> Self {
        match lang {
            Lang::PtBr => Self {
                lang,
                title: "Editor de Schematic/Litematic:",
                load_hint: "Clique na pasta para carregar uma schematic .litematic",
                load_button: "Carregar schematic",
                materials_title: "Lista de Materiais:",
                originals: "Originais:",
                choices: "Suas Escolhas:",
                save_as: "Salvar Como...",
                materials_count: "materiais",
                modified_count: "substituições",
                pick_title: "Escolher bloco substituto",
                search_hint: "Digite o nome do bloco ou o ID (ex: stone_bricks)...",
                reset: "Restaurar original",
                cancel: "Cancelar",
                select: "Usar",
                saved: "Schematic salva com sucesso!",
                save_error: "Erro ao salvar:",
                load_error: "Erro ao abrir schematic:",
                results: "resultados",
                language: "Idioma",
                auto: "Automático",
                drag_drop: "Arraste um .litematic ou .json para a janela para abrir",
                filter_litematic: "Schematics Litematica",
                original_for: "Original:",
                tab_editor: "Lista de Materiais:",
                tab_checklist: "Checklist de Itens:",
                export_json: "Exportar lista de materiais como .Json",
                saved_both: "Schematic e lista de materiais (.json) salvos!",
                json_sources: "Json dos Materiais:",
                add_json_button: "Adicionar JSONs",
                origin: "Origem:",
                builds: "Vezes Construída:",
                items: "itens",
                collected: "coletados",
                clear_checks: "Limpar marcas",
                no_json: "Adicione um ou mais JSONs exportados pelo Litematica para montar a lista de coleta",
                remove: "Remover",
                filter_json: "Listas de Materiais JSON",
                json_error: "Erro ao adicionar JSON:",
                export_checklist: "Exportar checklist...",
                checklist_saved: "Progresso da checklist exportado!",
            },
            Lang::En => Self {
                lang,
                title: "Schematic/Litematic Editor:",
                load_hint: "Click the folder button to load a .litematic schematic",
                load_button: "Load schematic",
                materials_title: "Material List:",
                originals: "Originals:",
                choices: "Your Choices:",
                save_as: "Save As...",
                materials_count: "materials",
                modified_count: "replacements",
                pick_title: "Choose replacement block",
                search_hint: "Type a block name or ID (e.g. stone_bricks)...",
                reset: "Restore original",
                cancel: "Cancel",
                select: "Use",
                saved: "Schematic saved successfully!",
                save_error: "Error saving:",
                load_error: "Error opening schematic:",
                results: "results",
                language: "Language",
                auto: "Auto",
                drag_drop: "Drag a .litematic or .json file onto the window to open it",
                filter_litematic: "Litematica Schematics",
                original_for: "Original:",
                tab_editor: "Material List:",
                tab_checklist: "Item Checklist:",
                export_json: "Export material list as .Json",
                saved_both: "Schematic and material list (.json) saved!",
                json_sources: "Material JSONs:",
                add_json_button: "Add JSONs",
                origin: "Source:",
                builds: "Times Built:",
                items: "items",
                collected: "collected",
                clear_checks: "Clear checks",
                no_json: "Add one or more JSONs exported by Litematica to build your collection list",
                remove: "Remove",
                filter_json: "Material List JSONs",
                json_error: "Error adding JSON:",
                export_checklist: "Export checklist...",
                checklist_saved: "Checklist progress exported!",
            },
        }
    }
}
