package com.mona.artifact.local;

import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.RejectedExecutionException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

// Load only when a native endpoint is called. A missing ABI must reach the
// caller as a transport error, including during device discovery.
final class KuutarKernel {
    static { System.loadLibrary("kuutar_android"); }
    static native String reserve(String id);
    static native String calculate(String id, String request, KuutarCorePlugin listener);
    static native String cancel(String id);
    static JSObject devices() {
        return new JSObject().put("cpu", true).put("gpu", new JSONArray()).put("gpu_error", JSONObject.NULL);
    }
}

@CapacitorPlugin(name = "KuutarCore")
public final class KuutarCorePlugin extends Plugin {
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final Set<String> active = ConcurrentHashMap.newKeySet();

    private static void fail(PluginCall call, String stage, String field, String reason) {
        call.reject(reason, new JSObject().put("stage", stage).put("field", field).put("reason", reason));
    }

    private static boolean rejected(PluginCall call, JSObject response) {
        JSObject error = response.getJSObject("error");
        if (error == null) return false;
        call.reject(error.getString("reason"), error);
        return true;
    }

    @PluginMethod public void devices(PluginCall call) {
        try {
            call.resolve(KuutarKernel.devices());
        } catch (LinkageError e) {
            fail(call, "ipc", "library", e.toString());
        }
    }

    @PluginMethod public void cancel(PluginCall call) {
        String id = call.getString("id");
        if (id == null) { fail(call, "ipc", "id", "missing job id"); return; }
        try {
            JSObject response = new JSObject(KuutarKernel.cancel(id));
            if (!rejected(call, response)) call.resolve(response.getJSObject("result"));
        } catch (LinkageError | Exception e) {
            fail(call, "ipc", "cancel", e.toString());
        }
    }

    @PluginMethod public void calculate(PluginCall call) {
        String id = call.getString("id");
        if (id == null) { fail(call, "ipc", "id", "missing job id"); return; }
        String backend = call.getString("backend");
        if (!"cpu".equals(backend)) { fail(call, "input", "backend", "unsupported value " + backend); return; }
        if (!call.getData().isNull("adapter")) { fail(call, "input", "cpu.adapter", "unsupported device index"); return; }
        JSONObject request = call.getData().optJSONObject("request");
        if (request == null) { fail(call, "decode", "request", "missing request object"); return; }
        try {
            if (rejected(call, new JSObject(KuutarKernel.reserve(id)))) return;
            active.add(id);
            try {
                worker.execute(() -> run(call, id, request));
            } catch (RejectedExecutionException e) {
                active.remove(id);
                JSObject release = new JSObject(KuutarKernel.calculate(id, null, this));
                if (!rejected(call, release)) fail(call, "ipc", "queue", e.toString());
            }
        } catch (LinkageError | Exception e) {
            fail(call, "ipc", "submit", e.toString());
        }
    }

    // A result may be an array (reaction choices or score_batch). Capacitor
    // resolves objects, so this endpoint keeps Rust's {result: ...} envelope.
    private void run(PluginCall call, String id, JSONObject request) {
        try {
            JSObject response = new JSObject(KuutarKernel.calculate(id, request.toString(), this));
            getBridge().execute(() -> {
                if (!rejected(call, response)) call.resolve(response);
            });
        } catch (LinkageError | Exception e) {
            getBridge().execute(() -> fail(call, "ipc", "worker", e.toString()));
        } finally {
            active.remove(id);
        }
    }

    // Called from JNI, including from Rust search threads. Send notifications
    // and the final response through Capacitor's serial plugin handler.
    @androidx.annotation.Keep
    private void progress(String event) throws JSONException {
        JSObject item = new JSObject(event);
        getBridge().execute(() -> notifyListeners("progress", item));
    }

    @Override protected void handleOnDestroy() {
        worker.shutdown();
        for (String id : active) KuutarKernel.cancel(id);
        super.handleOnDestroy();
    }
}
