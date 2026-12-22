#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod native;
mod window_size;

use std::{
    error::Error,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Cursor, Write},
    os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex},
    time::Duration,
};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use windows_sys::Win32::{
    System::{JobObjects::{CreateJobObjectW, SetInformationJobObject, AssignProcessToJobObject,
        JobObjectExtendedLimitInformation, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE},
        Threading::CREATE_NO_WINDOW},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

const PAYLOAD: &[u8] = include_bytes!("../payload.tar.gz");
const PAYLOAD_REVISION: &str = env!("MONA_PAYLOAD_SHA256");
// Fixed: the port is part of the WebView storage origin, so changing it loses saved data.
const PORT: u16 = 47504;

struct Backend {
    child: Mutex<Child>,
    _job: OwnedHandle,
}

fn log(path: &Path, message: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

fn prepare_update(runtime: &Path, data: &Path, server_pid: u32, request: &str) -> Result<Child, Box<dyn Error>> {
    let package = PathBuf::from(serde_json::from_str::<String>(request)?).canonicalize()?;
    if package.file_name().and_then(|s| s.to_str()) != Some("package.exe")
        || package.parent().and_then(Path::parent) != Some(data.join("updates").canonicalize()?.as_path()) {
        return Err("更新包不在下载目录内".into());
    }
    let mut installer = Command::new(runtime.join("runtime/node.exe"))
        .arg(runtime.join("server/tauri-update-worker.mjs"))
        .arg(package).arg(std::env::current_exe()?).arg(std::process::id().to_string())
        .arg(server_pid.to_string()).arg(data.join("running.json"))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(OpenOptions::new().create(true).append(true).open(data.join("backend.log"))?)
        .spawn()?;
    let mut reply = String::new();
    BufReader::new(installer.stdout.take().ok_or("缺少更新进程输出")?).read_line(&mut reply)?;
    if reply.trim_end() != "READY" {
        let _ = installer.wait();
        let message = serde_json::from_str::<serde_json::Value>(&reply).ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "更新进程未就绪，请查看 backend.log".to_owned());
        return Err(message.into());
    }
    Ok(installer)
}

fn start_backend(app: tauri::AppHandle, root: &Path, data: &Path) -> Result<Backend, Box<dyn Error>> {
    fs::create_dir_all(data)?;
    let runtime = root.join(PAYLOAD_REVISION);
    if !runtime.join(".ready").is_file() {
        fs::create_dir_all(&runtime)?;
        let gzip = flate2::read::GzDecoder::new(Cursor::new(PAYLOAD));
        tar::Archive::new(gzip).unpack(&runtime)?;
        fs::write(runtime.join(".ready"), PAYLOAD_REVISION)?;
    }
    let stderr = OpenOptions::new().create(true).append(true).open(data.join("backend.log"))?;
    let mut child = Command::new(runtime.join("runtime/node.exe"))
        .arg(runtime.join("start-server.mjs"))
        .current_dir(&runtime)
        .env("MONA_PORT", PORT.to_string())
        .env("MONA_DATA_DIR", data.join("credentials"))
        .env_remove("MONA_LAUNCHER_PID")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(stderr)
        .spawn()?;
    let job = unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() { child.kill()?; return Err(std::io::Error::last_os_error().into()); }
        let handle = OwnedHandle::from_raw_handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(raw, JobObjectExtendedLimitInformation,
            &info as *const _ as *const _, std::mem::size_of_val(&info) as u32) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0 {
            let error = std::io::Error::last_os_error();
            child.kill()?;
            return Err(error.into());
        }
        handle
    };
    let stdout = child.stdout.take().ok_or("Missing backend startup pipe")?;
    let mut stdin = child.stdin.take().ok_or("Missing backend control pipe")?;
    let server_pid = child.id();
    let worker_data = data.to_owned();
    let worker_runtime = runtime.clone();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut lines = BufReader::new(stdout).lines();
        if let Some(first) = lines.next() { let _ = sender.send(first); }
        // Launch from the GUI process: backend descendants are killed with its Job Object.
        let mut pending = None;
        for line in lines.map_while(Result::ok) {
            if let Some(request) = line.strip_prefix("MONA_TAURI_PREPARE ") {
                let reply = match prepare_update(&worker_runtime, &worker_data, server_pid, request) {
                    Ok(worker) => { pending = Some(worker); serde_json::json!({"ready": true}) }
                    Err(error) => serde_json::json!({"error": error.to_string()}),
                };
                if writeln!(stdin, "{}", reply).is_err() { break; }
            } else if line == "MONA_TAURI_INSTALL" {
                if let Some(mut worker) = pending.take() {
                    if let Some(mut control) = worker.stdin.take() {
                        match writeln!(control, "INSTALL") {
                            Ok(()) => { app.exit(0); break; }
                            Err(error) => { log(&worker_data.join("backend.log"), &error.to_string()); }
                        }
                    }
                }
            }
        }
    });
    let line = receiver.recv_timeout(Duration::from_secs(20))??;
    let ready: serde_json::Value = serde_json::from_str(&line)
        .map_err(|error| format!("本地服务未就绪：{error}；日志：{}", data.join("backend.log").display()))?;
    if ready["port"].as_u64() != Some(PORT as u64) {
        return Err("本地服务端口与窗口不一致".into());
    }
    fs::write(data.join("running.json"), serde_json::to_vec_pretty(&serde_json::json!({
        "applicationPid": std::process::id(), "backendPid": child.id(), "port": PORT,
        "version": env!("MONA_DISPLAY_VERSION"), "runtime": runtime,
    }))?)?;
    Ok(Backend {child: Mutex::new(child), _job: job})
}

fn open_external(url: &str) -> Result<(), String> {
    let wide: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), wide.as_ptr(),
        std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if result as isize <= 32 { Err(format!("无法打开外部链接：错误 {}", result as isize)) } else { Ok(()) }
}

fn main() {
    // The elevated helper must exit before Tauri's single-instance activation.
    native::handle_restart_request();
    let result = native::register(tauri::Builder::default())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let app_data = app.path().app_local_data_dir()?;
            let data = std::env::var_os("MONA_TAURI_TEST_DATA_DIR")
                .map(PathBuf::from).unwrap_or_else(|| app_data.join("data"));
            let backend = start_backend(app.handle().clone(), &app_data.join("runtime"), &data)?;
            app.manage(backend);
            let error_log = data.join("window.log");
            let size = window_size::WindowSize::load(&data);
            app.manage(window_size::WindowMemory::new(data.clone(), size));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(
                format!("http://127.0.0.1:{PORT}/#/").parse()?))
                // Warehouse imports use HTML file drops. Tauri's native handler disables them in WebView2.
                .disable_drag_drop_handler()
                .initialization_script("window.__MONA_TAURI__ = true;")
                .title(format!("霜月工坊 {}", env!("MONA_DISPLAY_VERSION")))
                .inner_size(size.width, size.height)
                .min_inner_size(960.0, 640.0)
                .prevent_overflow()
                .maximized(size.maximized)
                .data_directory(data.join("webview"))
                .on_new_window(move |url, _| {
                    if matches!(url.scheme(), "http" | "https") {
                        if let Err(error) = open_external(url.as_str()) {
                            log(&error_log, &error);
                        }
                    }
                    NewWindowResponse::Deny
                })
                .on_download(|_, event| {
                    if let DownloadEvent::Requested { destination, .. } = event {
                        let name = destination.file_name().unwrap_or_default().to_string_lossy();
                        match rfd::FileDialog::new().set_file_name(name.as_ref()).save_file() {
                            Some(path) => *destination = path,
                            None => return false,
                        }
                    }
                    true
                })
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| {
            if let Some(memory) = app.try_state::<window_size::WindowMemory>() {
                memory.handle(app, &event);
            }
            if let tauri::RunEvent::Exit = event {
                if let Some(bridge) = app.try_state::<native::LoadoutBridge>() {
                    if let Err(error) = bridge.shutdown() {
                        if let Ok(dir) = app.path().app_local_data_dir() {
                            log(&dir.join("window.log"), &format!("停止换装失败：{error}"));
                        }
                    }
                }
                if let Some(backend) = app.try_state::<Backend>() {
                    if let Ok(mut child) = backend.child.lock() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
            }
        }),
        Err(error) => {
            rfd::MessageDialog::new().set_title("霜月工坊启动失败")
                .set_description(error.to_string()).set_level(rfd::MessageLevel::Error).show();
        }
    }
}
