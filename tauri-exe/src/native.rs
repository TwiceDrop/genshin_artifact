//! Desktop IPC. The host owns job lifetimes and the reusable graphics context.
//! Character, inventory, scoring and search logic remain in the native crates.
use kuutar_core::{
    jobs::{ipc, Registry},
    Failure, Result,
};
use kuutar_gpu::Gpu;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tauri::{ipc::Channel, Builder, Runtime, State};

#[cfg(test)]
mod tests;
mod loadout;
pub(crate) use loadout::{handle_restart_request, Bridge as LoadoutBridge};

#[derive(Default)]
struct Native {
    jobs: Registry,
    device: Arc<Mutex<Option<Gpu>>>,
}

#[tauri::command]
async fn kuutar_devices() -> Result<Value> {
    tauri::async_runtime::spawn_blocking(|| match kuutar_gpu::adapters() {
        Ok(list) => json!({"cpu":true,"gpu":list,"gpu_error":null}),
        Err(e) => json!({"cpu":true,"gpu":[],"gpu_error":e}),
    })
    .await
    .map_err(|e| ipc("devices", e))
}

#[tauri::command]
fn kuutar_cancel(id: String, state: State<'_, Native>) -> Result<Value> {
    state.jobs.cancel(&id)
}

#[tauri::command]
async fn kuutar_calculate(
    id: String,
    request: Value,
    backend: String,
    adapter: Option<u32>,
    progress: Channel<Value>,
    state: State<'_, Native>,
) -> Result<Value> {
    let job = state.jobs.begin(id)?;
    let device = state.device.clone();
    tauri::async_runtime::spawn_blocking(move || {
        job.run(
            |event| progress.send(event).map_err(|e| ipc("progress", e)),
            |control| match (backend.as_str(), adapter) {
                ("cpu", None) => {
                    kuutar_core::execute_json_with_control(&request.to_string(), control)
                }
                ("gpu", Some(index)) => {
                    // One immediate context at a time. The cancellation command
                    // only locks the job map and never waits on the graphics lock.
                    let mut cached = device.lock().map_err(|e| ipc("device", e))?;
                    if cached.as_ref().is_none_or(|d| d.adapter().index != index) {
                        *cached = Some(Gpu::open(index)?);
                    }
                    cached
                        .as_mut()
                        .expect("GPU opened")
                        .execute_with_control(request, control)
                }
                ("cpu", Some(_)) => Err(Failure::unsupported("cpu.adapter", "device index")),
                ("gpu", None) => Err(Failure::new(
                    "input",
                    "gpu.adapter",
                    "GPU requires a device index",
                )),
                _ => Err(Failure::unsupported("backend", backend)),
            },
        )
    })
    .await
    .map_err(|e| ipc("worker", e))?
}

pub fn register<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .manage(Native::default())
        .manage(loadout::Bridge::default())
        .invoke_handler(tauri::generate_handler![
            kuutar_devices,
            kuutar_calculate,
            kuutar_cancel,
            loadout::kuutar_loadout
        ])
}
