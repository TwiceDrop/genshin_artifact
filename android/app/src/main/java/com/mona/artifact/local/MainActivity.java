package com.mona.artifact.local;

import androidx.activity.OnBackPressedCallback;
import com.getcapacitor.BridgeActivity;

public class MainActivity extends BridgeActivity {
    @Override public void onCreate(android.os.Bundle savedInstanceState) {
        registerPlugin(MonaLocalPlugin.class);
        registerPlugin(AccountVaultPlugin.class);
        registerPlugin(KuutarCorePlugin.class);
        super.onCreate(savedInstanceState);
        if (bridge == null) return;
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        getWindow().setStatusBarColor(android.graphics.Color.TRANSPARENT);
        getWindow().setNavigationBarColor(android.graphics.Color.TRANSPARENT);
        if (android.os.Build.VERSION.SDK_INT >= 28) {
            android.view.WindowManager.LayoutParams attributes = getWindow().getAttributes();
            attributes.layoutInDisplayCutoutMode = android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(attributes);
        }
        // Resize the native viewport, not WebView's internal padding: CSS fixed
        // elements and teleported dialogs must share the same safe rectangle.
        android.view.View container = (android.view.View) bridge.getWebView().getParent();
        container.setBackgroundColor(android.graphics.Color.WHITE);
        SafeViewport.install(container);
        getOnBackPressedDispatcher().addCallback(this, new OnBackPressedCallback(true) {
            @Override public void handleOnBackPressed() {
                // dispatchEvent returns false when an open overlay consumes Back.
                bridge.getWebView().evaluateJavascript(
                    "window.dispatchEvent(new Event('mona-android-back', {cancelable:true}))",
                    result -> {
                        if ("false".equals(result) || isFinishing() || isDestroyed()) return;
                        setEnabled(false);
                        try {
                            getOnBackPressedDispatcher().onBackPressed();
                        } finally {
                            setEnabled(true);
                        }
                    });
            }
        });
    }
}
