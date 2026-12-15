package com.mona.artifact.local;

import android.os.Bundle;
import android.os.Debug;
import android.os.SystemClock;
import androidx.test.core.app.ActivityScenario;
import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.BufferedReader;
import java.io.FileReader;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;
import static org.junit.Assert.*;

// Included only in the isolated native WebView test project.
@RunWith(AndroidJUnit4.class)
public class NativeProbeTest {
    private static String read(ActivityScenario<MainActivity> activity) throws Exception {
        CountDownLatch ready = new CountDownLatch(1);
        AtomicReference<String> text = new AtomicReference<>();
        activity.onActivity(a -> a.getBridge().getWebView().evaluateJavascript(
            "window.nativeProbe || null", value -> { text.set(value); ready.countDown(); }));
        assertTrue("JavaScript callback", ready.await(10, TimeUnit.SECONDS));
        return text.get();
    }

    @Test public void nativeTransport() throws Exception {
        long launched = System.currentTimeMillis();
        long start = SystemClock.elapsedRealtime();
        try (ActivityScenario<MainActivity> activity = ActivityScenario.launch(MainActivity.class)) {
            long created = SystemClock.elapsedRealtime();
            while (SystemClock.elapsedRealtime() - start < 90000) {
                String text = read(activity);
                if (!"null".equals(text)) {
                    JSONObject result = new JSONObject(text);
                    if (result.optBoolean("ok")) {
                        result.put("ready_ms", result.getLong("ready_epoch_ms") - launched);
                        result.remove("ready_epoch_ms");
                    }
                    result.put("activity_ms", created - start);
                    result.put("elapsed_ms", SystemClock.elapsedRealtime() - start);
                    result.put("pss_kb", Debug.getPss());
                    try (BufferedReader lines = new BufferedReader(new FileReader("/proc/self/status"))) {
                        String line;
                        while ((line = lines.readLine()) != null) {
                            if (line.startsWith("VmHWM:")) result.put("peak_rss", line.substring(6).trim());
                        }
                    }
                    Bundle detail = new Bundle();
                    detail.putString("nativeProbe", result.toString());
                    InstrumentationRegistry.getInstrumentation().sendStatus(2, detail);
                    assertTrue(text, result.getBoolean("ok"));
                    return;
                }
                Thread.sleep(100);
            }
            fail("WebView did not return a native probe result");
        }
    }
}
