#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    // elevado, os terminais embutidos se comportam diferente: reabre como usuário normal
    if devvo::platform::elevation::relaunch_unelevated() {
        return Ok(());
    }
    devvo::ui::run()
}
