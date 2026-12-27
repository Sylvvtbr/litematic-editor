// No Windows, usa o subsistema grafico (nao abre janela de console/cmd).
#![windows_subsystem = "windows"]

mod catalog;
mod i18n;
mod litematic;

use std::path::PathBuf;
use std::sync::Arc;

use catalog::{Catalog, Icons, WINDOW_ICON_PNG};
use egui::{Align, Align2, Color32, ColorImage, FontId, Layout, RichText, Sense, Stroke, TextureOptions, Vec2};
use i18n::{Lang, Strings};
use litematic::Schematic;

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

fn main() -> eframe::Result {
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
        "Litematic Editor",
        options,
        Box::new(|cc| {
            configure_style(&cc.egui_ctx);
            Ok(Box::new(EditorApp::new(cc)))
        }),
    )
}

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

struct EditorApp {
    catalog: Catalog,
    icons: Icons,
    lang_override: Option<Lang>,
    strings: Strings,
    schem: Option<Schematic>,
    path_input: String,
    status: Option<Status>,
    picker: Option<Picker>,
    hovered_row: Option<usize>,
    window_icon: Option<egui::TextureHandle>,
}

impl EditorApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
            schem: None,
            path_input: String::new(),
            status: None,
            picker: None,
            hovered_row: None,
            window_icon,
        };
        if let Some(path) = initial_file_arg() {
            app.load_file(path, &cc.egui_ctx);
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
        match schem.write_to(&dest, &self.catalog) {
            Ok(()) => {
                self.path_input = dest.to_string_lossy().into_owned();
                if let Some(s) = &mut self.schem {
                    s.path = dest;
                }
                self.status = Some(Status::Success(self.strings.saved.to_string()));
            }
            Err(err) => {
                self.status = Some(Status::Error(format!("{} {err}", self.strings.save_error)));
            }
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

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Arrastrar e soltar arquivo .litematic
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("litematic")))
                .collect()
        });
        if let Some(path) = dropped.first() {
            self.load_file(path.clone(), ctx);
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
                ui.label(RichText::new(self.strings.title).size(23.0).color(TEXT));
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
                    // Botao pequeno para voltar a deteccao automatica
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

            // Linha de carregamento (apenas um campo + botao de pasta)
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
            ui.add_space(8.0);

            ui.label(RichText::new(self.strings.materials_title).size(26.0));

            let materials = self.sorted_materials();
            let pt_br = self.strings.lang == Lang::PtBr;

            // Titulos das duas colunas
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

            // Um unico ScrollArea envolve as duas colunas => scroll 100% sincronizado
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

                                    let icon_pos = rect.left() + 7.0;
                                    let icon_rect = egui::Rect::from_min_size(
                                        egui::pos2(icon_pos, rect.center().y - ICON_SIZE / 2.0),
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

                                    let text_x = icon_rect.right() + 10.0;
                                    let name = self.catalog.display_name(shown_id, pt_br);
                                    let color = if is_changed && col_idx == 1 {
                                        Color32::from_rgb(175, 185, 255)
                                    } else {
                                        TEXT
                                    };
                                    ui.painter().text(
                                        egui::pos2(text_x, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &name,
                                        FontId::proportional(16.0),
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

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // Status / resumo
                ui.vertical(|ui| {
                    if let Some(status) = &self.status {
                        let color = match status {
                            Status::Info(_) => DIM,
                            Status::Error(_) => Color32::from_rgb(255, 125, 125),
                            Status::Success(_) => Color32::from_rgb(125, 225, 155),
                        };
                        ui.label(RichText::new(status.message()).color(color).size(13.0));
                    } else if self.schem.is_some() {
                        let changed = self
                            .schem
                            .as_ref()
                            .map(|s| format!("{} · {} {}", s.display_name, s.replacement_count(), self.strings.modified_count))
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(format!("{} {} · {changed}", materials.len(), self.strings.materials_count))
                                .color(DIM)
                                .size(13.0),
                        );
                    } else {
                        ui.label(RichText::new(self.strings.drag_drop).color(DIM).size(12.0));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let save = ui.add_enabled(
                        self.schem.is_some(),
                        egui::Button::new(RichText::new(self.strings.save_as).size(15.0)).min_size(Vec2::new(126.0, 36.0)),
                    );
                    if save.clicked() {
                        self.open_save_dialog();
                    }
                });
            });
        });

        self.draw_picker(ctx);
    }
}

impl EditorApp {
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
                                ui.painter().text(
                                    egui::pos2(icon_rect.right() + 8.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    def.name(pt_br),
                                    FontId::proportional(15.0),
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

fn initial_file_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--lang" {
            args.next();
            continue;
        }
        if arg == "--en" || arg == "--pt-br" {
            continue;
        }
        let path = PathBuf::from(&arg);
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("litematic")) {
            return Some(path);
        }
    }
    None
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
