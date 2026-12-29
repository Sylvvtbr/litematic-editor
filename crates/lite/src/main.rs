// No Windows, usa o subsistema grafico (nao abre janela de console/cmd).
#![windows_subsystem = "windows"]

fn main() -> eframe::Result {
    litematic_core::app::run_app("Litematic Editor Lite", |_cc| litematic_core::app::NoViewer)
}
