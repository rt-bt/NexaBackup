mod discovery;
mod local_web;
mod retention;
mod setup;
mod transfer;
mod updater;

use nexa_core::{
    logging::init_logging,
    platform::{app_data_dir, detect_system_info, list_volumes},
    AppSettings, BackupFileIssue, BackupJob, BackupProgressEvent, BackupRun, CreateBackupJobInput,
    DashboardStats, Device, LogEntry, StorageLocation, SystemInfo, VolumeInfo,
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
    pub active_progress: Arc<Mutex<HashMap<String, BackupProgressEvent>>>,
    pub transfer_mgr: transfer::TransferManager,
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
fn scan_lan_devices(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<Device>, String> {
    let ctx = discovery::DiscoveryContext {
        app,
        db: state.db.clone(),
        local_device_id: state.local_device_id.clone(),
        system_info: state.system_info.clone(),
        lan_ip: state.lan_ip.clone(),
        web_port: local_web::LOCAL_WEB_PORT,
    };
    let _ = discovery::scan_lan_peers(&ctx);
    state.db.list_devices().map_err(map_err)
}

#[tauri::command]
fn connect_peer_qr(
    app: AppHandle,
    state: State<'_, AppState>,
    ip: String,
    port: u16,
    pairing_code: String,
) -> Result<Vec<Device>, String> {
    let ctx = discovery::DiscoveryContext {
        app,
        db: state.db.clone(),
        local_device_id: state.local_device_id.clone(),
        system_info: state.system_info.clone(),
        lan_ip: state.lan_ip.clone(),
        web_port: local_web::LOCAL_WEB_PORT,
    };
    discovery::connect_to_peer(&ctx, &ip, port, &pairing_code)
}

#[tauri::command]
fn list_transfers(state: State<'_, AppState>) -> Vec<transfer::TransferItem> {
    state.transfer_mgr.list()
}

#[tauri::command]
fn get_receive_dir(state: State<'_, AppState>) -> String {
    state.transfer_mgr.receive_dir.to_string_lossy().to_string()
}

#[tauri::command]
fn start_lan_transfer(
    app: AppHandle,
    state: State<'_, AppState>,
    target_ip: String,
    target_name: String,
    source_paths: Vec<String>,
    dest_folder: Option<String>,
) -> Result<transfer::TransferItem, String> {
    state
        .transfer_mgr
        .start_transfer(app, target_ip, target_name, source_paths, dest_folder)
}

#[tauri::command]
fn pause_lan_transfer(
    app: AppHandle,
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<transfer::TransferItem, String> {
    state.transfer_mgr.pause_transfer(&app, &transfer_id)
}

#[tauri::command]
fn resume_lan_transfer(
    app: AppHandle,
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<transfer::TransferItem, String> {
    state.transfer_mgr.resume_transfer(app, &transfer_id)
}

#[tauri::command]
fn delete_lan_transfer(state: State<'_, AppState>, transfer_id: String) -> Result<(), String> {
    state.transfer_mgr.delete_transfer(&transfer_id)
}

#[tauri::command]
fn check_for_update() -> Result<updater::UpdateCheckResult, String> {
    updater::check_for_update()
}

#[tauri::command]
fn install_app_update(app: AppHandle) -> Result<String, String> {
    updater::download_and_install_update(app)
}

#[tauri::command]
fn list_backup_snapshots(state: State<'_, AppState>) -> Vec<retention::BackupSnapshot> {
    retention::list_backup_snapshots(&state.db, &state.transfer_mgr.receive_dir)
}

#[tauri::command]
fn set_snapshot_protected(path: String, protected: bool) -> Result<(), String> {
    retention::set_snapshot_protected(&path, protected)
}

#[tauri::command]
fn run_retention_cleanup(state: State<'_, AppState>) -> usize {
    retention::cleanup_expired_backups(&state.db, &state.transfer_mgr.receive_dir)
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
fn set_job_schedule(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
    schedule_label: String,
) -> Result<(), String> {
    state
        .db
        .update_job_schedule(&job_id, &schedule_label)
        .map_err(map_err)?;
    let _ = app.emit("devices-updated", ());
    Ok(())
}

#[tauri::command]
fn get_active_progress(state: State<'_, AppState>) -> HashMap<String, BackupProgressEvent> {
    state
        .active_progress
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn start_job(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<(), String> {
    trigger_backup_job(
        app,
        state.db.clone(),
        state.active_controls.clone(),
        state.active_progress.clone(),
        state.transfer_mgr.clone(),
        job_id,
    )
}

pub fn trigger_backup_job(
    app: AppHandle,
    db: Database,
    active_controls: Arc<Mutex<HashMap<String, Arc<JobControl>>>>,
    active_progress: Arc<Mutex<HashMap<String, BackupProgressEvent>>>,
    transfer_mgr: transfer::TransferManager,
    job_id: String,
) -> Result<(), String> {
    let job = db
        .get_job(&job_id)
        .map_err(map_err)?
        .ok_or_else(|| format!("Job '{job_id}' not found"))?;

    if let Some(rest) = job.destination_path.strip_prefix("remote://") {
        let mut parts = rest.splitn(2, '/');
        let target_ip = parts.next().unwrap_or("").trim().to_string();
        let raw_folder = parts
            .next()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&job.name);
        let day_folder = nexa_db::today_date_folder();
        let dest_folder = format!("{day_folder}/{raw_folder}");

        transfer_mgr.start_transfer(
            app.clone(),
            target_ip.clone(),
            target_ip.clone(),
            job.source_paths.clone(),
            Some(dest_folder),
        )?;
        let _ = db.mark_job_run_now(&job.id);
        let _ = db.add_log(
            "INFO",
            "backup",
            &format!("Started remote backup '{}' -> {}", job.name, target_ip),
            None,
        );
        let _ = app.emit("devices-updated", ());
        return Ok(());
    }

    let control = JobControl::new();
    {
        let mut map = active_controls.lock().map_err(map_err)?;
        if map.contains_key(&job_id) {
            return Err("Job is already running".to_string());
        }
        map.insert(job_id.clone(), control.clone());
    }

    let jid = job_id.clone();

    std::thread::spawn(move || {
        let app_for_progress = app.clone();
        let prog_map = active_progress.clone();
        let res = execute_local_backup(&db, &job, control, move |evt| {
            if let Ok(mut m) = prog_map.lock() {
                m.insert(evt.job_id.clone(), evt.clone());
            }
            let _ = app_for_progress.emit("backup-progress", &evt);
        });

        if let Ok(mut map) = active_controls.lock() {
            map.remove(&jid);
        }
        if let Ok(mut m) = active_progress.lock() {
            m.remove(&jid);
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
    let sys_for_web = sys.clone();
    let local_id_for_web = local_dev.id.clone();
    let transfer_mgr = transfer::TransferManager::new(data_dir.clone());
    let transfer_for_web = transfer_mgr.clone();
    let transfer_for_sched = transfer_mgr.clone();
    let db_for_sched = db.clone();
    let controls = Arc::new(Mutex::new(HashMap::new()));
    let controls_for_sched = controls.clone();
    let controls_for_web = controls.clone();
    let active_progress = Arc::new(Mutex::new(HashMap::new()));
    let prog_for_sched = active_progress.clone();
    let prog_for_web = active_progress.clone();
    let local_id_for_web2 = local_dev.id.clone();

    let state = AppState {
        db,
        system_info: sys,
        local_device_id: local_dev.id,
        pairing_code,
        lan_ip,
        active_controls: controls,
        active_progress,
        transfer_mgr,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(move |app| {
            // Auto-install to %LOCALAPPDATA%\NexaBackup and create Desktop + Start Menu icons
            setup::ensure_windows_shortcuts();

            let discovery_ctx = discovery::DiscoveryContext {
                app: app.handle().clone(),
                db: db_for_web.clone(),
                local_device_id: local_id_for_web.clone(),
                system_info: sys_for_web.clone(),
                lan_ip: ip_for_web.clone(),
                web_port: local_web::LOCAL_WEB_PORT,
            };

            // Start automatic LAN discovery (UDP beacon + ARP/HTTP peer scan)
            discovery::start_lan_discovery(discovery_ctx.clone());

            // Start high-speed resumable TCP transfer receiver on port 17422
            transfer::start_transfer_server(transfer_for_web.clone());

            // Start background scheduler (minute/hour/day-wise automatic backup & 50-day retention cleanup)
            let app_for_sched = app.handle().clone();
            std::thread::spawn(move || {
                let mut tick: u64 = 0;
                loop {
                    if tick % 240 == 0 {
                        let _ = retention::cleanup_expired_backups(
                            &db_for_sched,
                            &transfer_for_sched.receive_dir,
                        );
                    }
                    tick = tick.wrapping_add(1);
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    if let Ok(due_jobs) = db_for_sched.list_due_scheduled_jobs() {
                        for job in due_jobs {
                            let _ = trigger_backup_job(
                                app_for_sched.clone(),
                                db_for_sched.clone(),
                                controls_for_sched.clone(),
                                prog_for_sched.clone(),
                                transfer_for_sched.clone(),
                                job.id,
                            );
                        }
                    }
                }
            });

            // Start local + LAN companion server and always open in default browser
            let _ = local_web::start_local_web_server(local_web::LocalWebContext {
                app: app.handle().clone(),
                db: db_for_web.clone(),
                pairing_code: code_for_web.clone(),
                lan_ip: ip_for_web.clone(),
                discovery: discovery_ctx,
                transfer_mgr: transfer_for_web,
                active_controls: controls_for_web,
                active_progress: prog_for_web,
                local_device_id: local_id_for_web2,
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
            scan_lan_devices,
            connect_peer_qr,
            list_transfers,
            get_receive_dir,
            start_lan_transfer,
            pause_lan_transfer,
            resume_lan_transfer,
            delete_lan_transfer,
            check_for_update,
            install_app_update,
            list_backup_snapshots,
            set_snapshot_protected,
            run_retention_cleanup,
            list_jobs,
            create_job,
            delete_job,
            set_job_schedule,
            get_active_progress,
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
