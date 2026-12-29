// No Windows, usa o subsistema grafico (nao abre janela de console/cmd).
#![windows_subsystem = "windows"]

fn main() -> eframe::Result {
    litematic_core::app::run_app("Litematic Editor", |cc| litematic_viewer3d::Viewer::new(cc))
}
