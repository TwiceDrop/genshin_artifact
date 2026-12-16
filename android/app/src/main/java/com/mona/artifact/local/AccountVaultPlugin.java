package com.mona.artifact.local;

import com.getcapacitor.JSObject;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import com.getcapacitor.annotation.CapacitorPlugin;
import java.io.File;
import java.io.IOException;

@CapacitorPlugin(name = "AccountVault")
public class AccountVaultPlugin extends Plugin {
    private AccountVault vault() {
        return new AccountVault(new File(getContext().getNoBackupFilesDir(), "account-vault"));
    }

    @PluginMethod public void read(PluginCall call) {
        try {
            AccountVault store = vault();
            String head = store.head();
            JSObject result = new JSObject().put("version", head);
            if (!head.isEmpty()) {
                // Each surviving side can be exported. Never resume automatically from a prior copy.
                String error = "";
                if (!head.endsWith("-web")) {
                    result.put("privateDatabase", true);
                    try { result.put("database", store.database(head)); }
                    catch (IOException e) { error = "database: " + e; }
                }
                try { result.put("backup", store.backup(head)); }
                catch (IOException e) {
                    error += " backup: " + e;
                    try {
                        String prior = store.previousBackup();
                        if (prior != null) result.put("backup", prior);
                    } catch (IOException previous) { error += " previous: " + previous; }
                }
                if (!error.isEmpty()) result.put("error", error);
            }
            call.resolve(result);
        } catch (Exception e) { call.reject("AccountVault.read: " + e.getMessage(), e); }
    }

    @PluginMethod public void commit(PluginCall call) {
        try {
            String backup = call.getString("backup");
            if (backup == null || backup.isEmpty()) throw new IOException("Missing backup");
            String version = vault().commit(call.getString("expected"), backup, call.getString("database"),
                Boolean.TRUE.equals(call.getBoolean("recover")));
            call.resolve(new JSObject().put("version", version));
        } catch (Exception e) { call.reject("AccountVault.commit: " + e.getMessage(), e); }
    }
}
