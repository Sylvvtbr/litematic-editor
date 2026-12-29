mod atlas;
mod camera;
mod renderer;

use eframe::egui_wgpu;
use egui::{Color32, PointerButton, Sense, Stroke, Vec2};
use litematic_core::app::Viewer3d;
use litematic_core::catalog::Catalog;
use litematic_core::i18n::Lang;
use litematic_core::litematic::{as_compound, region_voxels, Schematic};

use atlas::Atlas;
use camera::Camera;
use renderer::{create_resources, Instance, UniformsData, ViewerCallback, ViewerResources};

#[derive(Clone, Debug, PartialEq)]
struct Settings {
    show_grid: bool,
    show_transparent: bool,
    slice_y: i32, // -1 = sem corte; caso contrario mostra ate esta altura
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_grid: true,
            show_transparent: true,
            slice_y: -1,
        }
    }
}

pub struct Viewer {
    wgpu: Option<egui_wgpu::RenderState>,
    catalog: Catalog,
    atlas: Atlas,
    camera: Camera,
    settings: Settings,
    signature: Option<String>,
    center: [f32; 3],
    radius: f32,
    ground_y: f32,
    y_min: i32,
    y_max: i32,
    opaque_count: u32,
    transparent_count: u32,
}

impl Viewer {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let catalog = Catalog::load();
        let atlas = Atlas::load(&catalog);
        let wgpu = cc.wgpu_render_state.clone();
        if let Some(ws) = &wgpu {
            let res = create_resources(ws, &atlas);
            ws.renderer.write().callback_resources.insert(res);
        }
        Self {
            wgpu,
            catalog,
            atlas,
            camera: Camera::default(),
            settings: Settings::default(),
            signature: None,
            center: [0.0; 3],
            radius: 10.0,
            ground_y: -0.02,
            y_min: 0,
            y_max: 1,
            opaque_count: 0,
            transparent_count: 0,
        }
    }

    fn rebuild(&mut self, schem: Option<&Schematic>) {
        let Some(ws) = &self.wgpu else { return };
        let mut appearance = self.atlas.appearance_bytes();
        let width = self.atlas.face_tiles.len() as u32;

        // Aplica substituicoes na tabela de aparência: cada entrada do bloco original
        // passa a apontar para as texturas do bloco novo (sem reconstruir a geometria).
        if let Some(schem) = schem {
            for (orig, new_id) in &schem.replacements {
                let Some(oi) = self.catalog.index_of(orig) else { continue };
                let Some(ni) = self.catalog.index_of(new_id) else { continue };
                let faces = self.atlas.face_tiles[ni];
                for (row, pair) in [[faces[0], faces[1]], [faces[2], faces[3]], [faces[4], faces[5]]].into_iter().enumerate() {
                    let base = (row * width as usize + oi) * 4;
                    appearance[base] = (pair[0] & 0xff) as u8;
                    appearance[base + 1] = (pair[0] >> 8) as u8;
                    appearance[base + 2] = (pair[1] & 0xff) as u8;
                    appearance[base + 3] = (pair[1] >> 8) as u8;
                }
            }
        }

        ws.queue.write_texture(
            egui_wgpu::wgpu::TexelCopyTextureInfo {
                texture: &ws.renderer.read().callback_resources.get::<ViewerResources>().unwrap().appearance_texture,
                mip_level: 0,
                origin: egui_wgpu::wgpu::Origin3d::ZERO,
                aspect: egui_wgpu::wgpu::TextureAspect::All,
            },
            &appearance,
            egui_wgpu::wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            egui_wgpu::wgpu::Extent3d { width, height: 3, depth_or_array_layers: 1 },
        );

        let mut opaque: Vec<Instance> = Vec::new();
        let mut transparent: Vec<Instance> = Vec::new();
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let mut y_min = i32::MAX;
        let mut y_max = i32::MIN;

        if let Some(schem) = schem {
            if let Some(Value::Compound(regions)) = schem.root.get("Regions") {
                for region_val in regions.values() {
                    let Some(region) = as_compound(region_val) else { continue };
                    let Some(geo) = region_voxels(region) else { continue };
                    let Value::List(palette) = &region["BlockStatePalette"] else { continue };
                    let dir = [
                        if geo.size[0] < 0 { -1 } else { 1 },
                        if geo.size[1] < 0 { -1 } else { 1 },
                        if geo.size[2] < 0 { -1 } else { 1 },
                    ];
                    for (x, y, z, pal_idx) in &geo.voxels {
                        let wx = geo.position[0] + dir[0] * *x;
                        let wy = geo.position[1] + dir[1] * *y;
                        let wz = geo.position[2] + dir[2] * *z;
                        y_min = y_min.min(wy);
                        y_max = y_max.max(wy);
                        if self.settings.slice_y >= 0 && wy > self.settings.slice_y {
                            continue;
                        }
                        let orig_id = as_compound(&palette[*pal_idx])
                            .and_then(|m| m.get("Name"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let app_idx = self.catalog.index_of(orig_id).unwrap_or(0) as u32;
                        let eff_id = schem.replacements.get(orig_id).map(|s| s.as_str()).unwrap_or(orig_id);
                        let eff_idx = self.catalog.index_of(eff_id).unwrap_or(0);
                        let pos = [wx as f32, wy as f32, wz as f32];
                        let inst = Instance { pos, app: app_idx };
                        if self.atlas.is_transparent(eff_idx) {
                            transparent.push(inst);
                        } else {
                            opaque.push(inst);
                        }
                        for i in 0..3 {
                            min[i] = min[i].min(pos[i]);
                            max[i] = max[i].max(pos[i]);
                        }
                    }
                }
            }
        }

        if y_min == i32::MAX {
            y_min = 0;
            y_max = 1;
        }
        self.y_min = y_min;
        self.y_max = y_max;
        if min[0].is_finite() {
            self.center = [(min[0] + max[0]) * 0.5 + 0.5, (min[1] + max[1]) * 0.5 + 0.5, (min[2] + max[2]) * 0.5 + 0.5];
            self.radius = (0..3).map(|i| (max[i] - min[i] + 1.0) * 0.5).fold(0.0_f32, f32::max).max(2.0);
            self.ground_y = min[1] - 0.02;
        } else {
            self.center = [0.0; 3];
            self.radius = 10.0;
            self.ground_y = -0.02;
        }

        let mut res = ws.renderer.write();
        let res = res.callback_resources.get_mut::<ViewerResources>().unwrap();
        upload_instances(ws, &mut res.opaque_vb, &opaque);
        upload_instances(ws, &mut res.transparent_vb, &transparent);
        self.opaque_count = opaque.len() as u32;
        self.transparent_count = transparent.len() as u32;
    }
}

fn upload_instances(ws: &egui_wgpu::RenderState, buffer: &mut egui_wgpu::wgpu::Buffer, data: &[Instance]) {
    let needed = (data.len() * std::mem::size_of::<Instance>()).max(16) as u64;
    if needed > buffer.size() {
        *buffer = ws.device.create_buffer(&egui_wgpu::wgpu::BufferDescriptor {
            label: Some("instances"),
            size: needed.next_multiple_of(256),
            usage: egui_wgpu::wgpu::BufferUsages::VERTEX | egui_wgpu::wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    }
    if !data.is_empty() {
        ws.queue.write_buffer(buffer, 0, bytemuck::cast_slice(data));
    }
}

use fastnbt::Value;

impl Viewer3d for Viewer {
    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, schem: Option<&Schematic>, lang: Lang) {
        let s = labels(lang);
        let signature = schem.map(|sc| {
            let mut reps: Vec<_> = sc.replacements.iter().collect();
            reps.sort();
            format!("{:?}|{:?}", sc.path, reps)
        });
        if signature != self.signature {
            self.signature = signature;
            self.rebuild(schem);
        }

        let avail = ui.available_size();
        let btn_w = 38.0;
        let gap = 8.0;
        let viewport_w = (avail.x - btn_w - gap).max(120.0);
        let viewport_h = (avail.y - 52.0).max(140.0);

        ui.label(egui::RichText::new(s.title).size(18.0).color(Color32::from_rgb(235, 235, 245)));
        ui.add_space(6.0);

        let top = ui.cursor().top();
        let left = ui.cursor().left();
        let vp_rect = egui::Rect::from_min_size(egui::pos2(left, top), Vec2::new(viewport_w, viewport_h));
        let ctrl_rect = egui::Rect::from_min_size(egui::pos2(vp_rect.right() + gap, top), Vec2::new(btn_w, viewport_h));

        // Fundo do viewport
        ui.painter().rect_filled(vp_rect, 8.0, Color32::from_rgb(19, 18, 16));
        ui.painter().rect_stroke(vp_rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(72, 66, 128)), egui::StrokeKind::Inside);

        let vp_resp = ui.interact(vp_rect, ui.make_persistent_id("viewer3d_canvas"), Sense::click_and_drag());
        if vp_resp.dragged_by(PointerButton::Primary) {
            let d = vp_resp.drag_motion();
            self.camera.orbit(d.x, d.y);
        }
        if vp_resp.dragged_by(PointerButton::Secondary) || vp_resp.dragged_by(PointerButton::Middle) {
            let d = vp_resp.drag_motion();
            self.camera.pan_screen(d.x, d.y, self.radius * 0.004);
        }
        if ui.rect_contains_pointer(vp_rect) {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.01 {
                self.camera.zoom_by(scroll);
            }
        }
        vp_resp.on_hover_text(s.mouse_hint);

        // Botoes de controle ao lado do viewport
        let mut ctrl_ui = ui.new_child(egui::UiBuilder::new().max_rect(ctrl_rect).layout(egui::Layout::top_down(egui::Align::Center)));
        ctrl_ui.spacing_mut().item_spacing.y = 5.0;
        if ctrl_ui.add_sized([32.0, 30.0], egui::Button::new("↺")).on_hover_text(s.reset).clicked() {
            self.camera.reset();
        }
        if ctrl_ui.button("◈").on_hover_text(s.iso).clicked() { self.camera.preset_iso(); }
        if ctrl_ui.button("⊤").on_hover_text(s.top).clicked() { self.camera.preset_top(); }
        if ctrl_ui.button("◧").on_hover_text(s.front).clicked() { self.camera.preset_front(); }
        if ctrl_ui.button("◨").on_hover_text(s.side).clicked() { self.camera.preset_side(); }
        ctrl_ui.add_space(4.0);
        if ctrl_ui.button("+").on_hover_text(s.zoom_in).clicked() { self.camera.zoom_by(-180.0); }
        if ctrl_ui.button("−").on_hover_text(s.zoom_out).clicked() { self.camera.zoom_by(180.0); }
        ctrl_ui.add_space(4.0);
        if ctrl_ui.button("▦").on_hover_text(s.grid).clicked() { self.settings.show_grid = !self.settings.show_grid; }
        if ctrl_ui.button(if self.camera.ortho { "▣" } else { "◉" }).on_hover_text(s.projection).clicked() {
            self.camera.ortho = !self.camera.ortho;
        }
        if ctrl_ui.button("◐").on_hover_text(s.transparency).clicked() {
            self.settings.show_transparent = !self.settings.show_transparent;
            self.signature = None;
        }
        ctrl_ui.add_space(4.0);
        if ctrl_ui.button("⊟").on_hover_text(s.slice).clicked() {
            self.settings.slice_y = if self.settings.slice_y < 0 { self.y_max } else { -1 };
            self.signature = None;
        }
        // Slider de corte por altura, abaixo do viewport
        let slice_top = vp_rect.bottom() + 8.0;
        let slice_rect = egui::Rect::from_min_max(egui::pos2(left, slice_top), egui::pos2(vp_rect.right(), slice_top + 30.0));
        let mut slice_ui = ui.new_child(egui::UiBuilder::new().max_rect(slice_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let mut cut = if self.settings.slice_y < 0 { self.y_max + 1 } else { self.settings.slice_y - self.y_min + 1 };
        let max_cut = (self.y_max - self.y_min + 2).max(2);
        let changed = slice_ui.add(egui::Slider::new(&mut cut, 0..=max_cut).show_value(false)).changed();
        if changed {
            self.settings.slice_y = if cut == 0 { -1 } else { self.y_min + cut - 1 };
            self.signature = None;
        }
        slice_ui.label(egui::RichText::new(if self.settings.slice_y < 0 {
            s.all_layers.to_string()
        } else {
            format!("{} {}", s.layer, self.settings.slice_y - self.y_min + 1)
        }).size(11.0).color(Color32::from_rgb(160, 158, 185)));

        // Desenha a cena 3D via callback wgpu
        if let Some(ws) = &self.wgpu {
            let aspect = vp_rect.width() / vp_rect.height().max(1.0);
            let (view_proj, cam_pos) = self.camera.view_proj(self.center, self.radius, aspect);
            let uniforms = UniformsData {
                view_proj,
                cam_pos,
                light_dir: [0.42, 0.88, 0.30, 0.0],
                params: [self.settings.show_grid as u32 as f32, self.camera.ortho as u32 as f32, self.settings.slice_y as f32, 0.0],
                bounds: [self.center[0], self.center[1], self.center[2], self.ground_y],
                grid_info: [self.center[0], self.center[2], self.radius * 5.0, 0.0],
                atlas_info: [self.atlas.width as f32, self.atlas.height as f32, (self.atlas.width / 16) as f32, 16.0],
            };
            let pixels_per_point = ctx.pixels_per_point();
            let callback = ViewerCallback {
                uniforms,
                opaque_count: self.opaque_count,
                transparent_count: if self.settings.show_transparent { self.transparent_count } else { 0 },
                pixels: [(vp_rect.width() * pixels_per_point) as u32, (vp_rect.height() * pixels_per_point) as u32],
                grid_on: self.settings.show_grid,
            };
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(vp_rect, callback));
            let _ = ws;
        }
        ui.allocate_space(Vec2::new(avail.x, vp_rect.bottom() + 38.0 - ui.cursor().top()));
    }
}

struct Labels {
    title: &'static str,
    mouse_hint: &'static str,
    reset: &'static str,
    iso: &'static str,
    top: &'static str,
    front: &'static str,
    side: &'static str,
    zoom_in: &'static str,
    zoom_out: &'static str,
    grid: &'static str,
    projection: &'static str,
    transparency: &'static str,
    slice: &'static str,
    all_layers: &'static str,
    layer: &'static str,
}

fn labels(lang: Lang) -> Labels {
    match lang {
        Lang::PtBr => Labels {
            title: "Visualizador 3D:",
            mouse_hint: "Botão esquerdo: girar · Scroll: zoom · Botão direito: mover",
            reset: "Resetar câmera",
            iso: "Vista isométrica",
            top: "Vista de cima",
            front: "Vista frontal",
            side: "Vista lateral",
            zoom_in: "Aproximar",
            zoom_out: "Afastar",
            grid: "Mostrar/ocultar grade",
            projection: "Ortográfica / Perspectiva",
            transparency: "Mostrar/ocultar blocos transparentes",
            slice: "Cortar por camada",
            all_layers: "Todas as camadas",
            layer: "Camada",
        },
        Lang::En => Labels {
            title: "3D Viewer:",
            mouse_hint: "Left button: orbit · Scroll: zoom · Right button: pan",
            reset: "Reset camera",
            iso: "Isometric view",
            top: "Top view",
            front: "Front view",
            side: "Side view",
            zoom_in: "Zoom in",
            zoom_out: "Zoom out",
            grid: "Toggle grid",
            projection: "Orthographic / Perspective",
            transparency: "Toggle transparent blocks",
            slice: "Layer slice",
            all_layers: "All layers",
            layer: "Layer",
        },
    }
}
