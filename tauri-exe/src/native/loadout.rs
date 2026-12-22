//! Only deploy our embedded script, never a script or executable path supplied over IPC.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, Runtime, State};

mod discover;
mod restart;
pub(crate) use restart::handle_restart_request;
#[cfg(test)]
mod tests;
const SCRIPT: &str = "KuutarArtifactLoadout";
const FILES: &[(&str, &[u8])] = &[
    ("main.js", include_bytes!("../../loadout/main.js")),
    ("debug.js", include_bytes!("../../loadout/debug.js")),
    ("run.js", include_bytes!("../../loadout/run.js")),
    ("game.js", include_bytes!("../../loadout/game.js")),
    ("ocr.js", include_bytes!("../../loadout/ocr.js")),
    ("plan.js", include_bytes!("../../loadout/plan.js")),
    (
        "manifest.json",
        include_bytes!("../../loadout/manifest.json"),
    ),
];

#[derive(Default)]
pub(crate) struct Bridge(Mutex<Option<Batch>>);

impl Bridge {
    pub(crate) fn shutdown(&self) -> io::Result<()> {
        let mut active = self.0.lock().map_err(|e| io::Error::other(e.to_string()))?;
        if let Some(batch) = active.take() {
            batch.finish()?;
        }
        Ok(())
    }
}

struct Batch {
    id: String,
    last_progress_at: Instant,
    progress_offset: usize,
    directory: PathBuf,
    task: PathBuf,
    definition: Vec<u8>,
}

fn deploy(directory: &Path) -> io::Result<()> {
    let marker = directory.join(".kuutar-files.json");
    let previous = if directory.exists() {
        if directory.symlink_metadata()?.file_type().is_symlink()
            || !marker.is_file()
            || marker.symlink_metadata()?.file_type().is_symlink()
        {
            return Err(io::Error::other(format!(
                "已有非霜月工坊脚本目录：{}",
                directory.display()
            )));
        }
        for name in [
            "plan.json",
            "active.txt",
            "progress.log",
            "result.json",
            "debug.log",
            "debug-failure.png",
        ] {
            if directory.join(name).is_symlink() {
                return Err(io::Error::other(format!("换装文件指向其他位置：{name}")));
            }
        }
        let hashes: Value = serde_json::from_slice(&fs::read(&marker)?)?;
        for &(name, _) in FILES {
            let file = directory.join(name);
            if file.symlink_metadata()?.file_type().is_symlink()
                || hashes[name] != format!("{:x}", Sha256::digest(fs::read(&file)?))
            {
                return Err(io::Error::other(format!(
                    "脚本已被修改，已停止同步：{}",
                    file.display()
                )));
            }
        }
        hashes
    } else {
        fs::create_dir_all(directory)?;
        json!({})
    };
    let mut hashes = json!({});
    for &(name, contents) in FILES {
        hashes[name] = json!(format!("{:x}", Sha256::digest(contents)));
        if previous[name] != hashes[name] {
            fs::write(directory.join(name), contents)?;
        }
    }
    if hashes != previous {
        fs::write(marker, serde_json::to_vec(&hashes)?)?;
    }
    Ok(())
}

impl Batch {
    fn begin(
        home: &Path,
        plan: Value,
        running: Option<u32>,
        confirm: impl FnOnce() -> bool,
        stop: impl FnOnce(u32) -> io::Result<bool>,
    ) -> io::Result<Option<Self>> {
        if let Some(pid) = running {
            if !confirm() || !stop(pid)? {
                return Ok(None);
            }
        }
        Self::prepare(home, plan).map(Some)
    }

    fn prepare(home: &Path, mut plan: Value) -> io::Result<Self> {
        let directory = home.join("User/JsScript").join(SCRIPT);
        let groups = home.join("User/ScriptGroup");
        let id = format!(
            "kuutar_{:x}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let task = groups.join(format!("{id}.json"));
        // The distributed 0.68.0 scheduler selects groups by Name and scripts by FolderName.
        let definition = serde_json::to_vec(&json!({
            "Name":id, "Projects":[{
                "Name":"霜月工坊 · 圣遗物一键换装", "FolderName":SCRIPT,
                "Type":"Javascript", "Status":"Enabled", "Schedule":"Daily", "RunNum":1,
                "JsScriptSettingsObject":{"batchId":id}
            }]
        }))?;
        deploy(&directory)?;
        fs::create_dir_all(groups)?;
        plan["batchId"] = json!(id);
        fs::write(directory.join("active.txt"), "stopped")?;
        fs::write(directory.join("plan.json"), serde_json::to_vec(&plan)?)?;
        fs::write(directory.join("progress.log"), "")?;
        fs::File::create_new(&task)?.write_all(&definition)?;
        fs::write(directory.join("active.txt"), &id)?;
        Ok(Self {
            id,
            last_progress_at: Instant::now(),
            progress_offset: 0,
            directory,
            task,
            definition,
        })
    }

    fn arguments(&self) -> String {
        format!("--startGroups {}", self.id)
    }

    fn progress(&mut self) -> io::Result<Value> {
        // The writer appends one complete line at a time. Ignore an in-flight trailing fragment.
        let bytes = fs::read(self.directory.join("progress.log"))?;
        let mut lines = bytes.split(|&b| b == b'\n');
        let mut end = bytes.len() - lines.next_back().unwrap().len();
        for line in lines.rev() {
            let result: Value = serde_json::from_slice(line)?;
            if result["batchId"] == self.id {
                // The same stage can be published repeatedly while scanning a long list.
                if end > self.progress_offset {
                    self.progress_offset = end;
                    self.last_progress_at = Instant::now();
                }
                if result["status"] == "running"
                    && self.last_progress_at.elapsed() >= Duration::from_secs(60)
                {
                    let mut failed = result;
                    failed["status"] = json!("failed");
                    failed["error"] = json!("BetterGI 已连续 60 秒未更新换装进度，本次任务已停止。请检查 BetterGI 日志。");
                    return Ok(failed);
                }
                return Ok(result);
            }
            end -= line.len() + 1;
        }
        if self.last_progress_at.elapsed() >= Duration::from_secs(60) {
            return Ok(json!({
                "batchId":self.id, "status":"failed", "stage":"等待 BetterGI",
                "error":"BetterGI 未在 60 秒内启动换装，已取消本次任务。请检查 BetterGI 的调度器和日志。"
            }));
        }
        Ok(json!({"batchId":self.id,"status":"queued"}))
    }

    fn finish(&self) -> io::Result<()> {
        fs::write(self.directory.join("active.txt"), "stopped")?;
        if self.task.try_exists()? && fs::read(&self.task)? == self.definition {
            fs::remove_file(&self.task)?;
        }
        Ok(())
    }
}

#[tauri::command]
pub(super) async fn kuutar_loadout<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    state: State<'_, Bridge>,
    action: String,
    batch: Option<String>,
    expected_exe: Option<String>,
    plan: Option<Value>,
) -> Result<Value, String> {
    let file = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("bettergi-path.txt");
    let mut active = state.0.lock().map_err(|e| e.to_string())?;
    let run = || -> io::Result<Value> {
        match action.as_str() {
            "status" | "stop" => {
                let current = active
                    .as_mut()
                    .ok_or_else(|| io::Error::other("没有进行中的换装"))?;
                if batch.as_ref() != Some(&current.id) {
                    return Err(io::Error::other("换装批次不一致"));
                }
                if action == "stop" {
                    current.finish()?;
                    let response = json!({"batchId":current.id,"status":"cancelled"});
                    *active = None;
                    return Ok(response);
                }
                let result = current.progress()?;
                let done = matches!(result["status"].as_str(), Some("success" | "failed"));
                if done {
                    current.finish()?;
                    *active = None;
                }
                Ok(result)
            }
            "locate" | "choose" | "start" => {
                if active.is_some() {
                    return Err(io::Error::other("已有换装任务正在执行"));
                }
                let Some(exe) = discover::locate(&file, action == "choose")? else {
                    return Ok(Value::Null);
                };
                if action != "start" {
                    return Ok(json!(exe));
                }
                if exe.to_str() != expected_exe.as_deref() {
                    return Err(io::Error::other("BetterGI 路径已变更"));
                }
                let data = plan
                    .filter(Value::is_object)
                    .ok_or_else(|| io::Error::other("缺少换装计划"))?;
                let owner = window.hwnd().map_err(io::Error::other)?.0;
                let Some(mut job) = Batch::begin(
                    exe.parent().unwrap(),
                    data,
                    discover::selected_process(&exe)?,
                    || restart::confirm(owner),
                    |pid| restart::stop_elevated(owner, pid, &exe),
                )?
                else {
                    return Ok(json!({"status":"cancelled"}));
                };
                if let Err(e) = discover::launch(&exe, &job.arguments()) {
                    job.finish()?;
                    return Err(e);
                }
                job.last_progress_at = Instant::now();
                let reply = json!({"batchId":job.id,"status":"queued"});
                *active = Some(job);
                Ok(reply)
            }
            _ => Err(io::Error::other("未知的换装操作")),
        }
    };
    run().map_err(|error| format!("BetterGI [{action}] {error}"))
}
