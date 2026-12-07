mod local_web;
mod setup;

use nexa_core::{
    logging::init_logging,
    platform::{app_data_dir, detect_system_info, list_volumes},
    AppSettings, BackupFileIssue, BackupJob, BackupRun, CreateBackupJobInput, DashboardStats,
    Device, LogEntry, StorageLocation, SystemInfo, VolumeInfo,
};
use nexa_db::Database;
use nexa_engine::{execute_local_backup, JobControl};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};

pub struct AppState {
    pub db: Database,
    pub system_info: SystemInfo,
    pub local_device_id: String,
    pub pairing_code: String,
    pub lan_ip: String,
    pub active_controls: Arc<Mutex<HashMap<String, Arc<JobControl>>>>,
}

#[derive(serde::Serialize)]
pub struct PairingInfo {
    pub lan_ip: String,
    pub port: u16,
    pub pairing_code: String,
}

#[tauri::command]
fn get_pairing_info(state: State<'_, AppState>) -> PairingInfo {
    PairingInfo {
        lan_ip: state.lan_ip.clone(),
        port: local_web::LOCAL_WEB_PORT,
        pairing_code: state.pairing_code.clone(),
    }
}

#[tauri::command]
fn pair_remote_device(
    state: State<'_, AppState>,
    name: String,
    hostname: String,
    os_version: String,
    device_type: nexa_core::DeviceType,
    ip_address: Option<String>,
) -> Result<Device, String> {
    let id = format!("manual-{}", hostname.to_lowercase().replace(' ', "-"));
    state
        .db
        .upsert_remote_device(&id, &name, &hostname, &os_version, &device_type, ip_address.as_deref())
        .map_err(map_err)
}

#[tauri::command]
fn remove_device(state: State<'_, AppState>, device_id: String) -> Result<(), String> {
    state.db.remove_device(&device_id).map_err(map_err)
}

fn map_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
fn get_system_info(state: State<'_, AppState>) -> SystemInfo {
    state.system_info.clone()
}

#[tauri::command]
fn get_volumes() -> Vec<VolumeInfo> {
    list_volumes()
}

#[tauri::command]
fn get_dashboard_stats(state: State<'_, AppState>) -> Result<DashboardStats, String> {
    state.db.get_dashboard_stats().map_err(map_err)
}

#[tauri::command]
fn list_devices(state: State<'_, AppState>) -> Result<Vec<Device>, String> {
    state.db.list_devices().map_err(map_err)
}

#[tauri::command]
fn list_jobs(state: State<'_, AppState>) -> Result<Vec<BackupJob>, String> {
    state.db.list_jobs().map_err(map_err)
}

#[tauri::command]
fn create_job(
    state: State<'_, AppState>,
    input: CreateBackupJobInput,
) -> Result<BackupJob, String> {
    state
        .db
        .create_job(input, &state.local_device_id)
        .map_err(map_err)
}

#[tauri::command]
fn delete_job(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    state.db.delete_job(&job_id).map_err(map_err)
}

#[tauri::command]
fn start_job(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<(), String> {
    let job = state
        .db
        .get_job(&job_id)
        .map_err(map_err)?
        .ok_or_else(|| format!("Job '{job_id}' not found"))?;

    let control = JobControl::new();
    {
        let mut map = state.active_controls.lock().map_err(map_err)?;
        if map.contains_key(&job_id) {
            return Err("Job is already running".to_string());
        }
        map.insert(job_id.clone(), control.clone());
    }

    let db = state.db.clone();
    let controls = state.active_controls.clone();
    let jid = job_id.clone();

    std::thread::spawn(move || {
        let app_for_progress = app.clone();
        let res = execute_local_backup(&db, &job, control, move |evt| {
            let _ = app_for_progress.emit("backup-progress", &evt);
        });

        if let Ok(mut map) = controls.lock() {
            map.remove(&jid);
        }

        match res {
            Ok(run) => {
                let _ = app.emit("backup-finished", &run);
            }
            Err(e) => {
                let _ = app.emit("backup-error", serde_json::json!({ "job_id": jid, "error": e.to_string() }));
            }
        }
    });

    Ok(())
}

#[tauri::command]
fn pause_job(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    let map = state.active_controls.lock().map_err(map_err)?;
    if let Some(ctrl) = map.get(&job_id) {
        ctrl.pause();
    }
    Ok(())
}

#[tauri::command]
fn resume_job(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    let map = state.active_controls.lock().map_err(map_err)?;
    if let Some(ctrl) = map.get(&job_id) {
        ctrl.resume();
    }
    Ok(())
}

#[tauri::command]
fn cancel_job(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    let map = state.active_controls.lock().map_err(map_err)?;
    if let Some(ctrl) = map.get(&job_id) {
        ctrl.cancel();
    }
    Ok(())
}

#[tauri::command]
fn list_runs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<BackupRun>, String> {
    state.db.list_runs(limit.unwrap_or(50)).map_err(map_err)
}

#[tauri::command]
fn list_file_issues(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<Vec<BackupFileIssue>, String> {
    state.db.list_file_issues(&run_id).map_err(map_err)
}

#[tauri::command]
fn list_logs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<LogEntry>, String> {
    state.db.list_logs(limit.unwrap_or(200)).map_err(map_err)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(map_err)
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    state.db.save_settings(&settings).map_err(map_err)
}

#[tauri::command]
fn list_storage_locations(state: State<'_, AppState>) -> Result<Vec<StorageLocation>, String> {
    state.db.list_storage_locations().map_err(map_err)
}

#[tauri::command]
fn add_storage_location(
    state: State<'_, AppState>,
    name: String,
    path: String,
    storage_type: String,
) -> Result<StorageLocation, String> {
    state
        .db
        .upsert_storage_location(&name, &path, &storage_type)
        .map_err(map_err)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = app_data_dir();
    let _log_guard = init_logging(&data_dir.join("logs"));
    let db = Database::open(&data_dir.join("nexabackup.db")).expect("Failed to open SQLite database");
    let sys = detect_system_info();
    let local_dev = db
        .ensure_local_device(&sys)
        .expect("Failed to register local device");

    let _ = db.add_log(
        "INFO",
        "system",
        &format!("NexaBackup started on {} ({})", sys.hostname, sys.os_version),
        None,
    );

    let lan_ip = local_web::detect_lan_ip();
    let pairing_code = format!(
        "{:06}",
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(482910))
            % 900_000
            + 100_000
    );

    let db_for_web = db.clone();
    let code_for_web = pairing_code.clone();
    let ip_for_web = lan_ip.clone();

    let state = AppState {
        db,
        system_info: sys,
        local_device_id: local_dev.id,
        pairing_code,
        lan_ip,
        active_controls: Arc::new(Mutex::new(HashMap::new())),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(move |app| {
            // Auto-install to %LOCALAPPDATA%\NexaBackup and create Desktop + Start Menu icons
            setup::ensure_windows_shortcuts();

            // Start local + LAN companion server and always open in default browser
            let _ = local_web::start_local_web_server(local_web::LocalWebContext {
                app: app.handle().clone(),
                db: db_for_web.clone(),
                pairing_code: code_for_web.clone(),
                lan_ip: ip_for_web.clone(),
            });
            let local_url = format!("http://127.0.0.1:{}", local_web::LOCAL_WEB_PORT);
            setup::open_in_default_browser(&local_url);

            let open_item = MenuItem::with_id(app, "open", "Open NexaBackup", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("NexaBackup - Fast. Secure. Reliable.")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            get_pairing_info,
            pair_remote_device,
            remove_device,
            get_volumes,
            get_dashboard_stats,
            list_devices,
            list_jobs,
            create_job,
            delete_job,
            start_job,
            pause_job,
            resume_job,
            cancel_job,
            list_runs,
            list_file_issues,
            list_logs,
            get_settings,
            save_settings,
            list_storage_locations,
            add_storage_location,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NexaBackup");
}
