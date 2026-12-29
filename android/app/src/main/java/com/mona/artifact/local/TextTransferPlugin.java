package com.mona.artifact.local;

import com.getcapacitor.JSObject;
import com.getcapacitor.Logger;
import com.getcapacitor.Plugin;
import com.getcapacitor.PluginCall;
import com.getcapacitor.PluginMethod;
import java.io.*;
import java.nio.channels.Channels;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Both account commits and document exports consume UTF-8 streams. No path
 * crosses the WebView boundary, and an interrupted upload cannot be published. */
public abstract class TextTransferPlugin extends Plugin {
    private static final class Upload {
        final RandomAccessFile file;
        final int length;
        int offset;

        Upload(File cache, int length) throws IOException {
            this.length = length;
            File tmp = File.createTempFile("mona-upload-", ".tmp", cache);
            file = new RandomAccessFile(tmp, "rw");
            // Android keeps the open descriptor valid. A killed process leaves
            // no incomplete copy, even when the JS cleanup never runs.
            if (!tmp.delete()) {
                file.close();
                throw new IOException("Cannot unlink private upload");
            }
        }
    }

    private final Map<String, Upload> uploads = new HashMap<>();

    @PluginMethod public synchronized void beginText(PluginCall call) {
        try {
            String token = UUID.randomUUID().toString();
            uploads.put(token, new Upload(getContext().getCacheDir(), call.getData().getInt("length")));
            call.resolve(new JSObject().put("token", token));
        } catch (Exception e) { call.reject("beginText: " + e.getMessage(), e); }
    }

    @PluginMethod public synchronized void appendText(PluginCall call) {
        try {
            Upload part = uploads.get(call.getString("token"));
            String text = call.getString("text");
            if (part == null || part.offset != call.getData().getInt("offset") ||
                    text == null || text.length() > part.length - part.offset)
                throw new IOException("Unexpected text transfer offset or length");
            part.file.write(text.getBytes(UTF_8));
            part.offset += text.length();
            call.resolve();
        } catch (Exception e) { call.reject("appendText: " + e.getMessage(), e); }
    }

    @PluginMethod public synchronized void discardText(PluginCall call) {
        try {
            Upload part = uploads.remove(call.getString("token"));
            if (part != null) part.file.close();
            call.resolve();
        } catch (IOException e) { call.reject("discardText: " + e.getMessage(), e); }
    }

    protected synchronized InputStream takeText(PluginCall call, String field) throws IOException {
        String token = call.getString(field + "Token");
        if (token == null) {
            String text = call.getString(field);
            return text == null ? null : new ByteArrayInputStream(text.getBytes(UTF_8));
        }
        Upload part = uploads.get(token);
        if (part == null || part.offset != part.length)
            throw new IOException("Incomplete text transfer: " + field);
        part.file.seek(0);
        InputStream stream = Channels.newInputStream(part.file.getChannel());
        uploads.remove(token);
        return stream;
    }

    @Override protected synchronized void handleOnDestroy() {
        for (Upload part : uploads.values()) {
            try { part.file.close(); }
            catch (IOException e) { Logger.error("Cannot close private upload", e); }
        }
        uploads.clear();
        super.handleOnDestroy();
    }
}
