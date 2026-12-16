//! Capacitor runs the calculation on a Java executor so cancellation can
//! still pass through the plugin thread. The worker enters JNI once per job.
use jni::{
    objects::{JClass, JObject, JString, JValue},
    sys::jstring,
    JNIEnv,
};
use kuutar_core::{
    execute_json_with_control,
    jobs::{ipc, Job, Registry},
    Result,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{LazyLock, Mutex},
};

static JOBS: LazyLock<Registry> = LazyLock::new(Registry::default);
// Keep ownership in Rust while an executor job waits for its turn. Java
// holds only an identifier, never a pointer or a reference to native memory.
static QUEUED: LazyLock<Mutex<HashMap<String, Job>>> = LazyLock::new(Mutex::default);

fn read(env: &mut JNIEnv<'_>, s: &JString<'_>) -> Result<String> {
    env.get_string(s)
        .map(String::from)
        .map_err(|e| ipc("string", e))
}

fn reply(mut env: JNIEnv<'_>, action: impl FnOnce(&mut JNIEnv<'_>) -> Result<Value>) -> jstring {
    let payload = match catch_unwind(AssertUnwindSafe(|| action(&mut env))) {
        Ok(Ok(result)) => json!({"result":result}),
        Ok(Err(failure)) => json!({"error":failure}),
        Err(cause) => {
            let reason = cause
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| cause.downcast_ref::<&str>().copied())
                .unwrap_or("native panic");
            json!({"error":ipc("worker",reason)})
        }
    };
    match env.new_string(payload.to_string()) {
        Ok(text) => text.into_raw(),
        Err(error) => {
            if matches!(env.exception_check(), Ok(false)) {
                let _ = env.throw_new("java/lang/IllegalStateException", error.to_string());
            }
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_mona_artifact_local_KuutarKernel_reserve(
    env: JNIEnv<'_>,
    _: JClass<'_>,
    id: JString<'_>,
) -> jstring {
    reply(env, |env| {
        let id = read(env, &id)?;
        let job = JOBS.begin(id.clone())?;
        QUEUED.lock().map_err(|e| ipc("queue", e))?.insert(id, job);
        Ok(Value::Null)
    })
}

#[no_mangle]
pub extern "system" fn Java_com_mona_artifact_local_KuutarKernel_cancel(
    env: JNIEnv<'_>,
    _: JClass<'_>,
    id: JString<'_>,
) -> jstring {
    reply(env, |env| JOBS.cancel(&read(env, &id)?))
}

#[no_mangle]
pub extern "system" fn Java_com_mona_artifact_local_KuutarKernel_calculate(
    env: JNIEnv<'_>,
    _: JClass<'_>,
    id: JString<'_>,
    body: JString<'_>,
    listener: JObject<'_>,
) -> jstring {
    reply(env, |env| {
        let id = read(env, &id)?;
        let job = QUEUED
            .lock()
            .map_err(|e| ipc("queue", e))?
            .remove(&id)
            .ok_or_else(|| ipc("queue", format!("unregistered job {id}")))?;
        // A failed executor submission must also release the reservation.
        if body.is_null() {
            return Ok(Value::Null);
        }
        let request = read(env, &body)?;
        let vm = env.get_java_vm().map_err(|e| ipc("vm", e))?;
        let listener = env
            .new_global_ref(listener)
            .map_err(|e| ipc("listener", e))?;
        job.run(
            |event| {
                // Multi-threaded searches report from Rust worker threads. JNI
                // local references cannot be shared or retained across calls.
                let mut env = vm.attach_current_thread().map_err(|e| ipc("attach", e))?;
                let result: jni::errors::Result<()> = env.with_local_frame(4, |env| {
                    let text = env.new_string(event.to_string())?;
                    env.call_method(
                        &listener,
                        "progress",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&text)],
                    )?;
                    Ok(())
                });
                if let Err(e) = result {
                    if env.exception_check().map_err(|e| ipc("exception", e))? {
                        env.exception_describe().map_err(|e| ipc("progress", e))?;
                        env.exception_clear().map_err(|e| ipc("progress", e))?;
                    }
                    return Err(ipc("progress", e));
                }
                Ok(())
            },
            |control| execute_json_with_control(&request, control),
        )
    })
}
