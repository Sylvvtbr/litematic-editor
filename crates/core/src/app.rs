use std::path::PathBuf;
use std::sync::Arc;

use crate::catalog::{Catalog, Icons, WINDOW_ICON_PNG};
use crate::checklist::Checklist;
use egui::{Align, Align2, Color32, ColorImage, FontId, Layout, RichText, Sense, Stroke, TextureOptions, Vec2};
use crate::i18n::{Lang, Strings};
use crate::litematic::Schematic;
use crate::material_list::{stack_breakdown, MaterialList};

/// Hook opcional para o visualizador 3D (implementado na versao principal).
pub trait Viewer3d {
    /// Se o visualizador esta disponivel nesta builds
    fn is_enabled(&self) -> bool {
        true
    }
    /// Desenha o viewport e os botoes de controle dentro do `ui` fornecido.
    fn show(&mut self, _ctx: &egui::Context, _ui: &mut egui::Ui, _schem: Option<&Schematic>, _lang: Lang) {}
}

/// Versao leve: nao desenha nada.
pub struct NoViewer;

impl Viewer3d for NoViewer {
    fn is_enabled(&self) -> bool {
        false
    }
}

pub fn run_app<V: Viewer3d + 'static>(title: &str, make_viewer: impl FnOnce(&eframe::CreationContext<'_>) -> V) -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 860.0])
            .with_min_inner_size([720.0, 520.0]),
        ..Default::default()
    };

    let decoded = image::load_from_memory(WINDOW_ICON_PNG).expect("icone invalido").to_rgba8();
    let (w, h) = decoded.dimensions();
    let icon = Arc::new(egui::IconData {
        rgba: decoded.as_raw().to_vec(),
        width: w,
        height: h,
    });
    options.viewport = options.viewport.with_icon(icon);

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            configure_style(&cc.egui_ctx);
            let viewer = make_viewer(cc);
            Ok(Box::new(EditorApp::<V>::new(cc, viewer)))
        }),
    )
}

const BG: Color32 = Color32::from_rgb(29, 26, 49);
const PANEL: Color32 = Color32::from_rgb(21, 20, 38);
const FIELD: Color32 = Color32::from_rgb(14, 13, 28);
const ACCENT: Color32 = Color32::from_rgb(75, 64, 150);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(108, 96, 205);
const SELECTED: Color32 = Color32::from_rgb(89, 94, 100);
const ROW_A: Color32 = Color32::from_rgb(35, 34, 50);
const ROW_B: Color32 = Color32::from_rgb(27, 26, 42);
const TEXT: Color32 = Color32::from_rgb(235, 235, 245);
const DIM: Color32 = Color32::from_rgb(160, 158, 185);
const ROW_H: f32 = 48.0;
const ICON_SIZE: f32 = 34.0;

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = Color32::from_rgb(30, 28, 52);
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = ROW_A;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.inactive.bg_fill = ACCENT;
    visuals.widgets.hovered.bg_fill = ACCENT_LIGHT;
    visuals.widgets.active.bg_fill = ACCENT_LIGHT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_LIGHT);
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals(visuals);
}

fn divider(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top() + 1.0;
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, Color32::from_rgb(95, 92, 125)),
    );
    ui.allocate_space(egui::vec2(rect.width(), 3.0));
}

/// Trunca um texto para caber dentro de `max_w`, evitando que ele ultrapasse
/// a aba ou as colunas quando a janela e redimensionada.
fn truncate_text(ui: &egui::Ui, text: &str, font: FontId, max_w: f32) -> String {
    if max_w <= 4.0 {
        return String::new();
    }
    let fits = |s: &str| ui.fonts(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)).rect.width() <= max_w;
    if fits(text) {
        return text.to_string();
    }
    let total = text.chars().count();
    let mut lo = 0usize;
    let mut hi = total;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = text.chars().take(mid).collect();
        if fits(&candidate) && ui.fonts(|f| f.layout_no_wrap(format!("{candidate}..."), font.clone(), Color32::WHITE)).rect.width() <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let prefix: String = text.chars().take(lo).collect();
    format!("{prefix}...")
}

struct Picker {
    original: String,
    query: String,
    active: usize,
    focus_search: bool,
}

enum Status {
    #[allow(dead_code)]
    Info(String),
    Error(String),
    Success(String),
}

impl Status {
    fn message(&self) -> &str {
        match self {
            Status::Info(s) | Status::Error(s) | Status::Success(s) => s,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Editor,
    Checklist,
}

struct EditorApp<V: Viewer3d> {
    catalog: Catalog,
    icons: Icons,
    lang_override: Option<Lang>,
    strings: Strings,
    tab: Tab,
    schem: Option<Schematic>,
    path_input: String,
    export_json: bool,
    checklist: Checklist,
    status: Option<Status>,
    picker: Option<Picker>,
    hovered_row: Option<usize>,
    window_icon: Option<egui::TextureHandle>,
    viewer: V,
}

impl<V: Viewer3d> EditorApp<V> {
    fn new(cc: &eframe::CreationContext<'_>, viewer: V) -> Self {
        let catalog = Catalog::load();
        let icons = Icons::new();
        let logo = image::load_from_memory(WINDOW_ICON_PNG).expect("icone invalido").to_rgba8();
        let (lw, lh) = logo.dimensions();
        let window_icon = Some(cc.egui_ctx.load_texture(
            "app_logo",
            ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], logo.as_raw()),
            TextureOptions::LINEAR,
        ));
        let lang_override = parse_cli_lang();
        let lang = lang_override.unwrap_or_else(Lang::detect);
        let mut app = Self {
            catalog,
            icons,
            lang_override,
            strings: Strings::get(lang),
            tab: Tab::Editor,
            schem: None,
            path_input: String::new(),
            export_json: false,
            checklist: Checklist::load_saved(),
            status: None,
            picker: None,
            hovered_row: None,
            window_icon,
            viewer,
        };
        let (litematic, jsons) = initial_file_args();
        if let Some(path) = litematic {
            app.load_file(path, &cc.egui_ctx);
            if let Some(schem) = &mut app.schem {
                for (orig, new_id) in cli_replacements() {
                    if schem.materials.contains(&orig) {
                        schem.set_replacement(&orig, Some(&new_id));
                    }
                }
            }
        }
        for path in jsons {
            if let Err(err) = app.add_checklist_json(&path) {
                app.status = Some(Status::Error(format!("{} {err}", app.strings.json_error)));
            }
        }
        if !app.checklist.lists.is_empty() && app.schem.is_none() {
            app.tab = Tab::Checklist;
        }
        app
    }

    fn set_lang(&mut self, lang: Lang) {
        self.strings = Strings::get(lang);
    }

    fn load_file(&mut self, path: PathBuf, ctx: &egui::Context) {
        match Schematic::load(&path) {
            Ok(schem) => {
                self.path_input = path.to_string_lossy().into_owned();
                self.schem = Some(schem);
                self.picker = None;
                self.hovered_row = None;
                self.status = None;
                let _ = ctx;
            }
            Err(err) => {
                self.status = Some(Status::Error(format!("{} {err}", self.strings.load_error)));
            }
        }
    }

    fn open_load_dialog(&mut self, ctx: &egui::Context) {
        let mut dialog = rfd::FileDialog::new().add_filter(self.strings.filter_litematic, &["litematic"]);
        if let Some(parent) = PathBuf::from(&self.path_input).parent() {
            if parent.exists() {
                dialog = dialog.set_directory(parent);
            }
        }
        if let Some(path) = dialog.pick_file() {
            self.load_file(path, ctx);
        }
    }

    fn open_save_dialog(&mut self) {
        let Some(schem) = &self.schem else { return };
        let mut dialog = rfd::FileDialog::new()
            .add_filter(self.strings.filter_litematic, &["litematic"])
            .set_file_name(format!("{}-editado.litematic", stem_or("Schematic", &schem.display_name)));
        if let Some(parent) = schem.path.parent() {
            if parent.exists() {
                dialog = dialog.set_directory(parent);
            }
        }
        let Some(dest) = dialog.save_file() else { return };
        let export = self.export_json;
        let json_result = match schem.write_to(&dest, &self.catalog) {
            Ok(()) => {
                if export {
                    let list = MaterialList::from_schematic(schem);
                    let json_dest = dest.with_extension("json");
                    match list.to_json_string() {
                        Ok(text) => std::fs::write(&json_dest, text)
                            .map(|_| self.strings.saved_both.to_string())
                            .map_err(|e| format!("{} {}", self.strings.save_error, e)),
                        Err(e) => Err(format!("{} {}", self.strings.save_error, e)),
                    }
                } else {
                    Ok(self.strings.saved.to_string())
                }
            }
            Err(err) => Err(format!("{} {err}", self.strings.save_error)),
        };

        match json_result {
            Ok(msg) => {
                self.path_input = dest.to_string_lossy().into_owned();
                if let Some(s) = &mut self.schem {
                    s.path = dest;
                }
                self.status = Some(Status::Success(msg));
            }
            Err(msg) => self.status = Some(Status::Error(msg)),
        }
    }

    fn open_add_json_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter(self.strings.filter_json, &["json"]);
        if let Some(parent) = self
            .checklist
            .lists
            .last()
            .and_then(|l| l.path.parent())
            .filter(|p| p.exists())
        {
            dialog = dialog.set_directory(parent);
        }
        let Some(paths) = dialog.pick_files() else { return };
        for path in paths {
            if let Err(err) = self.add_checklist_json(&path) {
                self.status = Some(Status::Error(format!("{} {err}", self.strings.json_error)));
            }
        }
    }

    /// Adiciona um JSON de materiais ou restaura um estado exportado da checklist.
    fn add_checklist_json(&mut self, path: &PathBuf) -> Result<(), String> {
        if self.checklist.add_state_file(path)? {
            self.status = None;
        } else {
            self.checklist.add_file(path)?;
        }
        Ok(())
    }

    fn open_export_checklist_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter(self.strings.filter_json, &["json"])
            .set_file_name("checklist-progresso.json");
        if let Some(parent) = Checklist::state_path().and_then(|p| p.parent().filter(|p| p.exists()).map(|p| p.to_path_buf())) {
            dialog = dialog.set_directory(parent);
        }
        let Some(dest) = dialog.save_file() else { return };
        let state = self.checklist.to_state();
        match serde_json::to_string_pretty(&state).map_err(|e| e.to_string()).and_then(|text| {
            std::fs::write(&dest, text).map_err(|e| e.to_string())
        }) {
            Ok(()) => self.status = Some(Status::Success(self.strings.checklist_saved.to_string())),
            Err(err) => self.status = Some(Status::Error(format!("{} {err}", self.strings.save_error))),
        }
    }

    fn sorted_materials(&self) -> Vec<String> {
        let pt_br = self.strings.lang == Lang::PtBr;
        let mut items = match &self.schem {
            Some(s) => s.materials.clone(),
            None => Vec::new(),
        };
        items.sort_by(|a, b| {
            self.catalog
                .display_name(a, pt_br)
                .to_lowercase()
                .cmp(&self.catalog.display_name(b, pt_br).to_lowercase())
                .then_with(|| a.cmp(b))
        });
        items
    }

    fn draw_folder_button(&self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
        let bg = if response.hovered() {
            Color32::from_rgb(190, 190, 210)
        } else {
            Color32::from_rgb(230, 230, 240)
        };
        let p = ui.painter();
        p.rect_filled(rect, 6.0, bg);
        // Desenho simples de pasta
        let x = rect.left() + 9.0;
        let y = rect.top() + 11.0;
        let w = rect.width() - 18.0;
        let h = rect.height() - 20.0;
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x, y + 4.0), egui::pos2(x + w, y + h)),
            2.0,
            Color32::from_rgb(35, 32, 60),
        );
        p.rect_filled(
            egui::Rect::from_min_max(egui::pos2(x, y), egui::pos2(x + w * 0.45, y + 7.0)),
            2.0,
            Color32::from_rgb(35, 32, 60),
        );
        response
    }
}

impl<V: Viewer3d> eframe::App for EditorApp<V> {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Arrastrar e soltar arquivos .litematic e .json
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .filter(|p| {
                    p.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("litematic") || e.eq_ignore_ascii_case("json")
                    })
                })
                .collect()
        });
        for path in dropped {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                if let Err(err) = self.add_checklist_json(&path) {
                    self.status = Some(Status::Error(format!("{} {err}", self.strings.json_error)));
                }
            } else {
                self.load_file(path, ctx);
            }
        }

        // CLI / env override de idioma
        if let Some(lang) = parse_cli_lang() {
            if self.lang_override != Some(lang) {
                self.lang_override = Some(lang);
                self.set_lang(lang);
            }
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin {
                        left: 24,
                        right: 24,
                        top: 14,
                        bottom: 18,
                    }),
            )
            .show(ctx, |ui| {
                ui.add_space(2.0);

                // Cabeçalho: título + ícone + seletor de idioma
                ui.horizontal(|ui| {
                    let reserve = if self.lang_override.is_some() { 235.0 } else { 165.0 };
                    let title_font = FontId::proportional(23.0);
                    let title_max = (ui.available_width() - reserve - 40.0).max(80.0);
                    let title = truncate_text(ui, self.strings.title, title_font.clone(), title_max);
                    ui.label(RichText::new(title).font(title_font).color(TEXT));
                    if let Some(tex) = &self.window_icon {
                        ui.add_space(4.0);
                        ui.image((tex.id(), Vec2::splat(28.0)));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let auto_lang = Lang::detect();
                        let mut cur = self.lang_override.unwrap_or(auto_lang);
                        egui::ComboBox::from_label("")
                            .selected_text(match self.lang_override {
                                None => format!("{} ({})", self.strings.auto, auto_lang.code()),
                                Some(l) => l.code().to_string(),
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut cur, Lang::PtBr, "Português (BR)");
                                ui.selectable_value(&mut cur, Lang::En, "English");
                            });
                        if cur != self.lang_override.unwrap_or(auto_lang) {
                            self.lang_override = Some(cur);
                            self.set_lang(cur);
                        }
                        if self.lang_override.is_some()
                            && ui
                                .button(RichText::new(format!("↻ {}", self.strings.auto)).size(11.0))
                                .on_hover_text(self.strings.language)
                                .clicked()
                        {
                            self.lang_override = None;
                            self.set_lang(Lang::detect());
                        }
                    });
                });

                ui.add_space(8.0);

                // Linha de carregamento (campo + botao de pasta)
                ui.horizontal(|ui| {
                    let width = ui.available_width() - 46.0;
                    let field = egui::TextEdit::singleline(&mut self.path_input)
                        .desired_width(width)
                        .font(FontId::proportional(16.0))
                        .hint_text(self.strings.load_hint)
                        .frame(true);
                    ui.add_sized([width, 38.0], field);
                    ui.add_space(6.0);
                    if self.draw_folder_button(ui).on_hover_text(self.strings.load_button).clicked() {
                        let ctx2 = ctx.clone();
                        self.open_load_dialog(&ctx2);
                    }
                });

                ui.add_space(10.0);
                divider(ui);
                self.draw_tabs(ui);

                // Respiro interno para que textos e botoes nao encostem nas bordas do painel
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 6,
                        top: 0,
                        bottom: 6,
                    })
                    .show(ui, |ui| match self.tab {
                        Tab::Editor => self.draw_editor_tab(ctx, ui),
                        Tab::Checklist => self.draw_checklist_tab(ctx, ui),
                    });
            });

        self.draw_picker(ctx);
    }
}

impl<V: Viewer3d> EditorApp<V> {
    fn draw_tabs(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (tab, text) in [
                (Tab::Editor, self.strings.tab_editor),
                (Tab::Checklist, self.strings.tab_checklist),
            ] {
                let active = self.tab == tab;
                let w = 310.0_f32.min((ui.available_width() - 8.0) / 2.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 48.0), Sense::click());
                let bg = if active {
                    Color32::from_rgb(62, 56, 112)
                } else if resp.hovered() {
                    Color32::from_rgb(48, 44, 90)
                } else {
                    Color32::from_rgb(40, 37, 76)
                };
                let mut corners = egui::CornerRadius::same(0);
                corners.nw = 12;
                corners.ne = 12;
                ui.painter().rect_filled(rect, corners, bg);
                if active {
                    ui.painter().line_segment(
                        [egui::pos2(rect.left(), rect.bottom() - 1.0), egui::pos2(rect.right(), rect.bottom() - 1.0)],
                        Stroke::new(1.0_f32, Color32::from_rgb(72, 66, 128)),
                    );
                }
                let font_size = (24.0 * (w - 28.0) / 240.0).clamp(13.0, 24.0);
                let font = FontId::proportional(font_size);
                let label = truncate_text(ui, text, font.clone(), w - 28.0);
                ui.painter().text(
                    egui::pos2(rect.left() + 14.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &label,
                    font,
                    TEXT,
                );
                if resp.clicked() {
                    self.tab = tab;
                    self.status = None;
                }
            }
        });
        // fundo da area de conteudo abaixo das abas
        let content_top = ui.cursor().top();
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), content_top - 6.0), egui::pos2(rect.right(), rect.bottom())),
            0.0,
            Color32::from_rgb(40, 37, 76),
        );
        ui.add_space(6.0);
    }

    fn draw_status(&self, ui: &mut egui::Ui) {
        if let Some(status) = &self.status {
            let color = match status {
                Status::Info(_) => DIM,
                Status::Error(_) => Color32::from_rgb(255, 125, 125),
                Status::Success(_) => Color32::from_rgb(125, 225, 155),
            };
            ui.label(RichText::new(status.message()).color(color).size(13.0));
        }
    }

    fn draw_editor_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.label(RichText::new(self.strings.materials_title).size(22.0));

        let materials = self.sorted_materials();
        let pt_br = self.strings.lang == Lang::PtBr;
        let avail = ui.available_size();
        let show_viewer = self.viewer.is_enabled();
        let viewer_w = if show_viewer {
            (avail.x * 0.34).clamp(270.0, 460.0).min(avail.x * 0.48)
        } else {
            0.0
        };
        let lists_w = avail.x - if show_viewer { viewer_w + 10.0 } else { 0.0 };

        ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(lists_w, avail.y), Layout::top_down(Align::LEFT), |ui| {
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            for (col, text) in cols.iter_mut().zip([self.strings.originals, self.strings.choices]) {
                col.allocate_ui_with_layout(
                    Vec2::new(col.available_width(), 30.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        ui.label(RichText::new(text).size(19.0));
                    },
                );
            }
        });
        ui.add_space(6.0);

        let avail_h = ui.available_height() - 56.0;
        egui::ScrollArea::vertical()
            .id_salt("materiais_sincronizados")
            .max_height(avail_h.max(180.0))
            .show(ui, |ui| {
                ui.columns(2, |cols| {
                    for (col_idx, col) in cols.iter_mut().enumerate() {
                        col.vertical(|ui| {
                            for (i, id) in materials.iter().enumerate() {
                                let chosen = self
                                    .schem
                                    .as_ref()
                                    .map(|s| s.replacement_for(id))
                                    .unwrap_or_else(|| id.clone());
                                let is_changed = chosen != *id;
                                let hovered = self.hovered_row == Some(i);
                                let shown_id = if col_idx == 0 { id.as_str() } else { chosen.as_str() };

                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), ROW_H),
                                    Sense::click(),
                                );

                                let bg = if hovered {
                                    SELECTED
                                } else if is_changed && col_idx == 1 {
                                    Color32::from_rgb(52, 46, 102)
                                } else if i % 2 == 0 {
                                    ROW_A
                                } else {
                                    ROW_B
                                };
                                ui.painter().rect_filled(rect, 0.0, bg);
                                if is_changed && col_idx == 1 {
                                    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0_f32, ACCENT_LIGHT), egui::StrokeKind::Inside);
                                }

                                let icon_rect = egui::Rect::from_min_size(
                                    egui::pos2(rect.left() + 9.0, rect.center().y - ICON_SIZE / 2.0),
                                    Vec2::splat(ICON_SIZE),
                                );
                                if let Some(tex) = self.icons.get(ctx, &self.catalog, shown_id) {
                                    ui.painter().image(
                                        tex.id(),
                                        icon_rect,
                                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }

                                let name = self.catalog.display_name(shown_id, pt_br);
                                let font = FontId::proportional(16.0);
                                let max_name_w = rect.right() - (icon_rect.right() + 10.0) - 22.0;
                                let name = truncate_text(ui, &name, font.clone(), max_name_w);
                                let color = if is_changed && col_idx == 1 {
                                    Color32::from_rgb(175, 185, 255)
                                } else {
                                    TEXT
                                };
                                ui.painter().text(
                                    egui::pos2(icon_rect.right() + 10.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &name,
                                    font,
                                    color,
                                );

                                if col_idx == 1 {
                                    let cx = rect.right() - 14.0;
                                    let cy = rect.center().y;
                                    ui.painter().add(egui::Shape::convex_polygon(
                                        vec![
                                            egui::pos2(cx - 4.0, cy - 2.0),
                                            egui::pos2(cx + 4.0, cy - 2.0),
                                            egui::pos2(cx, cy + 3.0),
                                        ],
                                        DIM,
                                        Stroke::NONE,
                                    ));
                                }

                                let tooltip = if col_idx == 0 {
                                    id.clone()
                                } else if is_changed {
                                    format!("{} → {}", id, chosen)
                                } else {
                                    chosen.to_string()
                                };
                                let resp = resp.on_hover_text(tooltip);
                                if resp.hovered() {
                                    self.hovered_row = Some(i);
                                }
                                if resp.clicked() {
                                    self.picker = Some(Picker {
                                        original: id.clone(),
                                        query: String::new(),
                                        active: 0,
                                        focus_search: true,
                                    });
                                }
                            }
                        });
                    }
                });
            });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                if self.status.is_none() {
                    if let Some(schem) = &self.schem {
                        let changed = format!("{} · {} {}", schem.display_name, schem.replacement_count(), self.strings.modified_count);
                        ui.label(
                            RichText::new(format!("{} {} · {changed}", materials.len(), self.strings.materials_count))
                                .color(DIM)
                                .size(13.0),
                        );
                    } else {
                        ui.label(RichText::new(self.strings.drag_drop).color(DIM).size(12.0));
                    }
                }
                self.draw_status(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let save = ui.add_enabled(
                    self.schem.is_some(),
                    egui::Button::new(RichText::new(self.strings.save_as).size(15.0)).min_size(Vec2::new(126.0, 36.0)),
                );
                if save.clicked() {
                    self.open_save_dialog();
                }
                ui.add_space(10.0);
                ui.checkbox(&mut self.export_json, RichText::new(self.strings.export_json).size(12.0));
            });
        });
        }); // fim da coluna esquerda
        if show_viewer {
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(Vec2::new(viewer_w, avail.y), Layout::top_down(Align::LEFT), |ui| {
                self.viewer.show(ctx, ui, self.schem.as_ref(), self.strings.lang);
            });
        }
        }); // fim do horizontal
    }

    fn draw_check_box(&self, ui: &mut egui::Ui, id: &str, rect: egui::Rect, hovered: bool) {
        let checked = self.checklist.checked.contains(id);
        let bg = if hovered {
            ACCENT_LIGHT
        } else {
            Color32::from_rgb(74, 66, 140)
        };
        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(110, 102, 190)), egui::StrokeKind::Inside);
        if checked {
            ui.painter().line_segment(
                [egui::pos2(rect.left() + 6.0, rect.center().y + 1.0), egui::pos2(rect.center().x - 1.0, rect.bottom() - 7.0)],
                Stroke::new(2.5_f32, Color32::WHITE),
            );
            ui.painter().line_segment(
                [egui::pos2(rect.center().x - 1.0, rect.bottom() - 7.0), egui::pos2(rect.right() - 6.0, rect.top() + 6.0)],
                Stroke::new(2.5_f32, Color32::WHITE),
            );
        }
    }

    fn draw_checklist_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let json_sources = self.strings.json_sources;
        let add_json_button = self.strings.add_json_button;
        let origin = self.strings.origin;
        let builds = self.strings.builds;
        let remove = self.strings.remove;
        let no_json = self.strings.no_json;
        let items_word = self.strings.items;
        let collected = self.strings.collected;
        let clear_checks = self.strings.clear_checks;
        let export_checklist = self.strings.export_checklist;
        let lang = self.strings.lang;
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(json_sources).size(22.0));
            ui.add_space(8.0);
            if self.draw_folder_button(ui).on_hover_text(add_json_button).clicked() {
                self.open_add_json_dialog();
            }
        });

        if let Some(status) = &self.status {
            ui.add_space(4.0);
            let color = match status {
                Status::Info(_) => DIM,
                Status::Error(_) => Color32::from_rgb(255, 125, 125),
                Status::Success(_) => Color32::from_rgb(125, 225, 155),
            };
            ui.label(RichText::new(status.message()).color(color).size(13.0));
        }

        ui.add_space(10.0);

        // Caixa arredondada com as origens e o multiplicador
        let box_h = (86.0 + self.checklist.lists.len() as f32 * 30.0).clamp(140.0, 240.0);
        let (box_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), box_h), Sense::hover());
        ui.painter().rect_filled(box_rect, 12.0, Color32::from_rgb(51, 47, 96));
        let mid_x = box_rect.left() + box_rect.width() * 0.5;
        ui.painter().line_segment(
            [egui::pos2(mid_x, box_rect.top() + 45.0), egui::pos2(mid_x, box_rect.bottom() - 12.0)],
            Stroke::new(1.0_f32, Color32::from_rgb(95, 90, 155)),
        );
        ui.painter().text(egui::pos2(box_rect.left() + 16.0, box_rect.top() + 24.0), Align2::LEFT_CENTER, origin, FontId::proportional(18.0), TEXT);
        ui.painter().text(egui::pos2(mid_x + 14.0, box_rect.top() + 24.0), Align2::LEFT_CENTER, builds, FontId::proportional(18.0), TEXT);
        ui.painter().line_segment(
            [egui::pos2(box_rect.left() + 12.0, box_rect.top() + 42.0), egui::pos2(box_rect.right() - 12.0, box_rect.top() + 42.0)],
            Stroke::new(1.0_f32, Color32::from_rgb(95, 90, 155)),
        );

        let mut removed = None;
        let mut changed_builds = None;
        for (i, loaded) in self.checklist.lists.iter_mut().enumerate() {
            let y = box_rect.top() + 58.0 + i as f32 * 30.0;
            if y + 26.0 > box_rect.bottom() {
                break;
            }
            let src_font = FontId::proportional(15.0);
            let src_max_w = (mid_x - 24.0) - (box_rect.left() + 16.0);
            let src_name = truncate_text(ui, &loaded.file_name, src_font.clone(), src_max_w);
            ui.painter().text(
                egui::pos2(box_rect.left() + 16.0, y),
                Align2::LEFT_CENTER,
                &src_name,
                src_font,
                TEXT,
            );
            let drag = egui::DragValue::new(&mut loaded.builds)
                .range(1..=9999)
                .speed(0.5)
                .fixed_decimals(0);
            let dv_resp = ui.put(egui::Rect::from_min_size(egui::pos2(mid_x + 14.0, y - 12.0), Vec2::new(78.0, 24.0)), drag);
            if dv_resp.changed() {
                changed_builds = Some((i, loaded.builds));
            }
            dv_resp.on_hover_text(builds);
            let rm_rect = egui::Rect::from_min_size(egui::pos2(box_rect.right() - 30.0, y - 12.0), Vec2::new(22.0, 24.0));
            if ui.interact(rm_rect, ui.make_persistent_id(("rm_json", i)), Sense::click())
                .on_hover_text(remove)
                .clicked()
            {
                removed = Some(i);
            }
            ui.painter().text(
                egui::pos2(box_rect.right() - 19.0, y),
                Align2::CENTER_CENTER,
                "X",
                FontId::proportional(12.0),
                DIM,
            );
        }
        if let Some(i) = removed {
            self.checklist.remove_list(i);
        }
        if let Some((i, b)) = changed_builds {
            self.checklist.set_builds(i, b);
        }

        ui.add_space(12.0);

        let totals = self.checklist.totals();
        let mut sorted: Vec<(String, u64)> = totals.clone().into_iter().collect();
        let pt_br = lang == Lang::PtBr;
        sorted.sort_by(|a, b| {
            self.catalog
                .display_name(&a.0, pt_br)
                .to_lowercase()
                .cmp(&self.catalog.display_name(&b.0, pt_br).to_lowercase())
                .then_with(|| a.0.cmp(&b.0))
        });

        if sorted.is_empty() {
            ui.label(RichText::new(no_json).color(DIM).size(15.0));
        } else {
            let avail_h = ui.available_height() - 56.0;
            let mut toggled: Option<String> = None;
            egui::ScrollArea::vertical()
                .id_salt("checklist_itens")
                .max_height(avail_h.max(180.0))
                .show(ui, |ui| {
                    for (i, (id, total)) in sorted.iter().enumerate() {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
                        let hovered = ui.rect_contains_pointer(rect);
                        let checked = self.checklist.checked.contains(id);
                        let bg = if hovered {
                            SELECTED
                        } else if checked {
                            Color32::from_rgb(30, 44, 42)
                        } else if i % 2 == 0 {
                            ROW_A
                        } else {
                            ROW_B
                        };
                        ui.painter().rect_filled(rect, 0.0, bg);

                        let cb_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 10.0, rect.center().y - 13.0),
                            Vec2::splat(26.0),
                        );
                        let cb_resp = ui.interact(cb_rect, ui.make_persistent_id(("chk_click", id)), Sense::click());
                        if cb_resp.clicked() {
                            toggled = Some(id.clone());
                        }
                        self.draw_check_box(ui, id, cb_rect, cb_resp.hovered());

                        let icon_rect = egui::Rect::from_min_size(
                            egui::pos2(cb_rect.right() + 10.0, rect.center().y - ICON_SIZE / 2.0),
                            Vec2::splat(ICON_SIZE),
                        );
                        let tint = if checked { Color32::from_white_alpha(110) } else { Color32::WHITE };
                        if let Some(tex) = self.icons.get(ctx, &self.catalog, id) {
                            ui.painter().image(
                                tex.id(),
                                icon_rect,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                tint,
                            );
                        }

                        let name = self.catalog.display_name(id, pt_br);
                        let qty_font = FontId::proportional(17.0);
                        let qty = format!("{total} {}", items_word);
                        let qty_w = ui.fonts(|f| f.layout_no_wrap(qty.clone(), qty_font.clone(), Color32::WHITE)).rect.width();
                        let name_font = FontId::proportional(16.0);
                        let name_max_w = (rect.right() - 16.0 - qty_w - 12.0) - (icon_rect.right() + 10.0);
                        let name = truncate_text(ui, &name, name_font.clone(), name_max_w);
                        let name_color = if checked { DIM } else { TEXT };
                        ui.painter().text(
                            egui::pos2(icon_rect.right() + 10.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            &name,
                            name_font,
                            name_color,
                        );

                        ui.painter().text(
                            egui::pos2(rect.right() - 16.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            &qty,
                            qty_font,
                            if checked { DIM } else { TEXT },
                        );

                        // Overlay com a decomposicao em Shulkerboxes / Stacks / itens
                        let hover_rect = egui::Rect::from_min_max(
                            egui::pos2(icon_rect.left(), rect.top()),
                            egui::pos2(rect.right() - 150.0, rect.bottom()),
                        );
                        let breakdown = stack_breakdown(*total, lang);
                        ui.interact(hover_rect, ui.make_persistent_id(("brk", id)), Sense::hover())
                            .on_hover_ui(|ui| {
                                ui.label(RichText::new(&breakdown).size(14.0));
                            });
                    }
                });
            if let Some(id) = toggled {
                self.checklist.toggle(&id);
            }
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let collected_n = self.checklist.collected_count(&totals);
            ui.label(
                RichText::new(format!("{} / {} {}", collected_n, totals.len(), collected))
                    .color(DIM)
                    .size(13.0),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(clear_checks).clicked() {
                    self.checklist.clear_checks();
                }
                ui.add_space(8.0);
                let export = ui.add_enabled(
                    !self.checklist.lists.is_empty(),
                    egui::Button::new(RichText::new(export_checklist).size(12.0)).min_size(Vec2::new(140.0, 30.0)),
                );
                if export.clicked() {
                    self.open_export_checklist_dialog();
                }
            });
        });
    }

    fn draw_picker(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.picker.take() else { return };
        let mut chosen: Option<String> = None;
        let mut closed = false;
        let pt_br = self.strings.lang == Lang::PtBr;
        let results = self.catalog.search(&picker.query, pt_br);

        if picker.active >= results.len() {
            picker.active = 0;
        }

        // Fundo escurecido para dar foco ao seletor de blocos
        egui::Area::new(egui::Id::new("picker_dim"))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(ctx.screen_rect(), 0.0, Color32::from_black_alpha(135));
            });

        egui::Window::new(self.strings.pick_title)
            .collapsible(false)
            .resizable(true)
            .default_size([540.0, 620.0])
            .min_width(380.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} {}", self.strings.original_for, self.catalog.display_name(&picker.original, pt_br))).color(DIM).size(13.0));
                });
                ui.add_space(6.0);

                let search = egui::TextEdit::singleline(&mut picker.query)
                    .desired_width(f32::INFINITY)
                    .hint_text(self.strings.search_hint)
                    .font(FontId::proportional(15.0));
                let resp = ui.add(search);
                if picker.focus_search {
                    resp.request_focus();
                    picker.focus_search = false;
                }

                // Navegacao por teclado
                if resp.has_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        picker.active = (picker.active + 1).min(results.len().saturating_sub(1));
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        picker.active = picker.active.saturating_sub(1);
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(b) = results.get(picker.active) {
                            chosen = Some(b.id.clone());
                        }
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        closed = true;
                    }
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{} {}", results.len(), self.strings.results))
                        .color(DIM)
                        .size(12.0),
                );
                ui.add_space(4.0);

                let row_h = 40.0;
                egui::ScrollArea::vertical()
                    .id_salt("picker_lista")
                    .max_height(440.0)
                    .show(ui, |ui| {
                        for (i, def) in results.iter().enumerate() {
                            let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                            let bg = if i == picker.active {
                                SELECTED
                            } else if i % 2 == 0 {
                                ROW_A
                            } else {
                                ROW_B
                            };
                            ui.painter().rect_filled(rect, 0.0, bg);
                            if let Some(tex) = self.icons.get(ctx, &self.catalog, &def.id) {
                                let icon_rect = egui::Rect::from_min_size(
                                    egui::pos2(rect.left() + 6.0, rect.center().y - 15.0),
                                    Vec2::splat(30.0),
                                );
                                ui.painter().image(
                                    tex.id(),
                                    icon_rect,
                                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                let id_font = FontId::proportional(11.0);
                                let id_w = ui.fonts(|f| f.layout_no_wrap(def.short_id().to_string(), id_font.clone(), Color32::WHITE)).rect.width();
                                let name_font = FontId::proportional(15.0);
                                let name_max_w = (rect.right() - 10.0 - id_w - 10.0) - (icon_rect.right() + 8.0);
                                let name = truncate_text(ui, def.name(pt_br), name_font.clone(), name_max_w);
                                ui.painter().text(
                                    egui::pos2(icon_rect.right() + 8.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &name,
                                    name_font,
                                    TEXT,
                                );
                                ui.painter().text(
                                    egui::pos2(rect.right() - 10.0, rect.center().y),
                                    Align2::RIGHT_CENTER,
                                    def.short_id(),
                                    FontId::proportional(11.0),
                                    DIM,
                                );
                            }
                            let r = r.on_hover_text(&def.id);
                            if r.hovered() {
                                picker.active = i;
                            }
                            if r.clicked() {
                                chosen = Some(def.id.clone());
                            }
                        }
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.strings.reset).clicked() {
                        chosen = Some(picker.original.clone());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(self.strings.cancel).clicked() {
                            closed = true;
                        }
                        if ui.button(self.strings.select).clicked() {
                            if let Some(b) = results.get(picker.active) {
                                chosen = Some(b.id.clone());
                            }
                        }
                    });
                });
            });

        if !closed {
            if let Some(new_id) = chosen {
                if let Some(schem) = &mut self.schem {
                    schem.set_replacement(&picker.original, Some(&new_id));
                }
            } else {
                self.picker = Some(picker);
            }
        }
    }
}

fn cli_replacements() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(rest) = arg.strip_prefix("--replace=") {
            if let Some((orig, new_id)) = rest.split_once('=') {
                out.push((orig.to_string(), new_id.to_string()));
            }
        }
    }
    out
}

fn initial_file_args() -> (Option<PathBuf>, Vec<PathBuf>) {
    let mut litematic = None;
    let mut jsons = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--lang" {
            args.next();
            continue;
        }
        if arg == "--en" || arg == "--pt-br" || arg.starts_with("--replace=") {
            continue;
        }
        let path = PathBuf::from(&arg);
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("litematic")) {
            litematic = Some(path);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            jsons.push(path);
        }
    }
    (litematic, jsons)
}

fn parse_cli_lang() -> Option<Lang> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--lang" {
            if let Some(val) = args.next() {
                let v = val.to_lowercase();
                if v.starts_with("pt") {
                    return Some(Lang::PtBr);
                }
                if v.starts_with("en") {
                    return Some(Lang::En);
                }
            }
        } else if arg == "--pt-br" {
            return Some(Lang::PtBr);
        } else if arg == "--en" {
            return Some(Lang::En);
        }
    }
    None
}

fn stem_or<'a>(fallback: &'a str, name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}
