mod colab_runner;
mod commands;
mod config;
mod models;
mod remote_scripts;
mod secrets;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_environment_info,
            commands::get_settings,
            commands::save_settings,
            commands::get_presets,
            commands::save_presets,
            commands::fetch_colab_usage,
            commands::fetch_colab_sessions,
            commands::adopt_colab_session,
            commands::start_vm_and_serve,
            commands::hot_swap_model,
            commands::stop_vm_session,
            commands::test_api_endpoint,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ColabDesktop");
}
