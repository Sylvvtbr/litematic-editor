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
                drag_drop: "Arraste um arquivo .litematic para a janela para abrir",
                filter_litematic: "Schematics Litematica",
                original_for: "Original:",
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
                drag_drop: "Drag a .litematic file onto the window to open it",
                filter_litematic: "Litematica Schematics",
                original_for: "Original:",
            },
        }
    }
}
