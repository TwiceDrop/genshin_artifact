package com.mona.artifact.local;

import com.getcapacitor.JSObject;
import com.getcapacitor.Logger;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;

@CapacitorPlugin(name = "AccountVault")
public class AccountVaultPlugin extends TextTransferPlugin {
    private AccountVault vault() {
        return new AccountVault(new File(getContext().getNoBackupFilesDir(), "account-vault"));
    }

    private static final class Download {
        final Reader reader;
        int offset;
        Download(Reader reader) { this.reader = reader; }
    }

    private final Map<String, Download> downloads = new HashMap<>();

    private String register(Reader reader) {
        String token = UUID.randomUUID().toString();
        downloads.put(token, new Download(reader));
        return token;
    }

    private void closeDownload(String token) {
        Download download = downloads.remove(token);
        if (download == null) return;
        try { download.reader.close(); }
        catch (IOException e) { Logger.error("AccountVault.closeDownload", e); }
    }

    @Override protected synchronized void handleOnDestroy() {
        for (String token : downloads.keySet().toArray(new String[0])) closeDownload(token);
        super.handleOnDestroy();
    }

    @PluginMethod public synchronized void readText(PluginCall call) {
        String token = call.getString("token");
        try {
            Download part = downloads.get(token);
            if (part == null || part.offset != call.getData().getInt("offset"))
                throw new IOException("Unexpected snapshot read offset");
            char[] buffer = new char[256 * 1024 + 1];
            int used = 0;
            boolean done = false;
            while (used < buffer.length - 1) {
                int count = part.reader.read(buffer, used, buffer.length - 1 - used);
                if (count < 0) { done = true; break; }
                used += count;
            }
            // Never let a bridge response end between the halves of a code point.
            if (!done && Character.isHighSurrogate(buffer[used - 1])) {
                int tail = part.reader.read();
                if (tail < 0) throw new IOException("Incomplete snapshot character");
                buffer[used++] = (char) tail;
            }
            part.offset += used;
            if (done) closeDownload(token);
            call.resolve(new JSObject().put("text", new String(buffer, 0, used)).put("done", done));
        } catch (Exception e) {
            closeDownload(token);
            call.reject("AccountVault.readText: " + e.getMessage(), e);
        }
    }

    @PluginMethod public synchronized void read(PluginCall call) {
        try {
            AccountVault store = vault();
            String head = store.head();
            JSObject result = new JSObject().put("version", head);
            result.put("hasRetained", store.hasRetained(head));
            if (!head.isEmpty()) {
                // Each surviving side can be exported. Never resume automatically from a prior copy.
                String error = "";
                if (!head.endsWith("-web")) {
                    result.put("privateDatabase", true);
                    try { result.put("databaseToken", register(store.openDatabase(head))); }
                    catch (IOException e) { error = "database: " + e; }
                }
                try { result.put("backupToken", register(store.openBackup(head))); }
                catch (IOException e) {
                    error += " backup: " + e;
                    try {
                        Reader prior = store.openPreviousBackup();
                        if (prior != null) result.put("backupToken", register(prior));
                    } catch (IOException previous) { error += " previous: " + previous; }
                }
                if (!error.isEmpty()) result.put("error", error);
            }
            call.resolve(result);
        } catch (Exception e) { call.reject("AccountVault.read: " + e.getMessage(), e); }
    }

    @PluginMethod public synchronized void readRetained(PluginCall call) {
        try {
            call.resolve(new JSObject().put("backupToken", register(vault().openRetainedBackup())));
        } catch (IOException e) { call.reject("AccountVault.readRetained: " + e.getMessage(), e); }
    }

    @PluginMethod public void commit(PluginCall call) {
        try (InputStream backup = takeText(call, "backup"); InputStream database = takeText(call, "database")) {
            if (backup == null) throw new IOException("Missing backup");
            String version = vault().commit(call.getString("expected"), backup, database,
                Boolean.TRUE.equals(call.getBoolean("recover")), Boolean.TRUE.equals(call.getBoolean("retainPrevious")));
            call.resolve(new JSObject().put("version", version));
        } catch (Exception e) { call.reject("AccountVault.commit: " + e.getMessage(), e); }
    }
}
