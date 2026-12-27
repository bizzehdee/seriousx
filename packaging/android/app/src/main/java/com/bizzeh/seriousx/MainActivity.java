package com.bizzeh.seriousx;

import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.text.InputType;
import android.util.Log;
import android.view.Display;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;

import androidx.appcompat.app.AlertDialog;

import com.google.androidgamesdk.GameActivity;

import java.io.File;

/**
 * The app's only activity (#267). The client is the native library: this
 * class gives it what only Java reaches, through crates/android-host. The
 * methods that are not used here are called from there.
 */
public final class MainActivity extends GameActivity {
    static {
        System.loadLibrary("seriousx_android");
    }

    /** Whether this process has had an activity. */
    private static boolean used;

    private Controllers controllers;
    private WifiManager.WifiLock wifiLock;
    /** Whether a dialog tells why the client ended. */
    private boolean telling;
    private AlertDialog typing;

    static native void nativeStarted(
            MainActivity activity, String languages, String files, String videos, String pictures);

    static native void nativeDestroyed();

    static native void nativeKeepClear(int sides, int top, int bottom);

    static native void nativeLetGo();

    static native void nativeTyped(String text);

    @Override
    protected void onCreate(Bundle state) {
        if (used) {
            // Android may open the app again before it destroys the activity
            // before this one. That one's client still runs, and a second
            // would never start (#268). As the manifest says that no state is
            // needed, Android makes this activity again in a new process.
            Runtime.getRuntime().halt(0);
        }
        used = true;
        // The client starts within super.onCreate, and asks for these.
        nativeStarted(
                this,
                getResources().getConfiguration().getLocales().toLanguageTags(),
                getFilesDir().getAbsolutePath(),
                mediaFolder("Movies"),
                mediaFolder("Pictures"));
        super.onCreate(state);

        WindowManager.LayoutParams layout = getWindow().getAttributes();
        layout.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setAttributes(layout);
        getWindow().setDecorFitsSystemWindows(false);
        // The video uses the whole screen. The menus keep out of the strip
        // beside the camera, and out of one as wide at the other side, so
        // that they stay in the middle.
        View content = findViewById(android.R.id.content);
        content.setOnApplyWindowInsetsListener((view, insets) -> {
            android.graphics.Insets hole = insets.getInsets(WindowInsets.Type.displayCutout());
            nativeKeepClear(Math.max(hole.left, hole.right), hole.top, hole.bottom);
            return insets;
        });
        hideBars();

        // Sticks are not held back until the next frame of the screen.
        getWindow().getDecorView()
                .requestUnbufferedDispatch(InputDevice.SOURCE_CLASS_JOYSTICK);
        controllers = new Controllers(this);
        controllers.start();

        WifiManager wifi = getApplicationContext().getSystemService(WifiManager.class);
        if (wifi != null) {
            wifiLock = wifi.createWifiLock(
                    WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "SeriousX:session");
            wifiLock.setReferenceCounted(false);
        }
    }

    /** The app's folder in the phone's shared media, which gallery apps show. */
    private String mediaFolder(String name) {
        File[] shared = getExternalMediaDirs();
        if (shared.length == 0 || shared[0] == null) {
            return "";
        }
        File folder = new File(shared[0], name);
        return folder.isDirectory() || folder.mkdirs() ? folder.getAbsolutePath() : "";
    }

    private void hideBars() {
        WindowInsetsController bars = getWindow().getInsetsController();
        if (bars != null) {
            bars.setSystemBarsBehavior(
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            bars.hide(WindowInsets.Type.systemBars());
        }
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            hideBars();
        } else {
            // The releases go to another window.
            nativeLetGo();
        }
    }

    @Override
    protected void onDestroy() {
        controllers.stop();
        nativeDestroyed();
        // The client's event loop runs once in a process, so opening the app
        // again has to start another one. Its settings are saved as they
        // change, and its session ended when the app left the screen.
        Runtime.getRuntime().halt(0);
        super.onDestroy();
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            // Back does what Escape does.
            return super.dispatchKeyEvent(new KeyEvent(
                    event.getDownTime(), event.getEventTime(), event.getAction(),
                    KeyEvent.KEYCODE_ESCAPE, event.getRepeatCount()));
        }
        return controllers.key(event) || super.dispatchKeyEvent(event);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return controllers.motion(event) || super.dispatchGenericMotionEvent(event);
    }

    void rumble(int id, float strong, float weak, int on, int off, int times) {
        controllers.rumble(id, strong, weak, on, off, times);
    }

    void copyText(String text) {
        runOnUiThread(() -> {
            ClipboardManager clipboard = getSystemService(ClipboardManager.class);
            clipboard.setPrimaryClip(ClipData.newPlainText("SeriousX", text));
        });
    }

    void openLink(String address) {
        Uri link = Uri.parse(address);
        if (!"https".equals(link.getScheme())) {
            return;
        }
        view(new Intent(Intent.ACTION_VIEW, link).addCategory(Intent.CATEGORY_BROWSABLE));
    }

    /** Opens a file of the shared media, whose address there Android gives. */
    void openFile(String path) {
        MediaScannerConnection.scanFile(this, new String[] {path}, null, (file, address) -> {
            if (address != null) {
                view(new Intent(Intent.ACTION_VIEW, address)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
            }
        });
    }

    private void view(Intent intent) {
        runOnUiThread(() -> {
            try {
                startActivity(intent);
            } catch (ActivityNotFoundException missing) {
                Log.w("SeriousX", "no app opens it");
            }
        });
    }

    /**
     * Asks for the fast rate of a screen that has one, or takes the wish
     * back. Android holds games to 60 refreshes per second otherwise, and a
     * stream of 60 frames, which is not in step with them, then loses some
     * (#275).
     */
    private void refreshFast(boolean on) {
        Surface surface = mSurfaceView == null ? null : mSurfaceView.getHolder().getSurface();
        if (surface == null || !surface.isValid()) {
            return;
        }
        float rate = on ? fastRate(getDisplay()) : 0;
        try {
            surface.setFrameRate(rate, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
            Log.i("SeriousX", "asked for a screen rate of " + rate + " (0: Android's choice)");
        } catch (IllegalStateException | IllegalArgumentException error) {
            Log.w("SeriousX", "the screen's rate could not be asked for", error);
        }
    }

    /**
     * The highest rate of the screen, at its present size, that shows each
     * frame of 60 per second equally often; 0 when that is no more than 60.
     */
    private static float fastRate(Display display) {
        if (display == null) {
            return 0;
        }
        Display.Mode now = display.getMode();
        float best = 0;
        for (Display.Mode mode : display.getSupportedModes()) {
            int rate = Math.round(mode.getRefreshRate());
            boolean sameSize = mode.getPhysicalWidth() == now.getPhysicalWidth()
                    && mode.getPhysicalHeight() == now.getPhysicalHeight();
            if (sameSize && rate > 60 && rate % 60 == 0 && rate > best) {
                best = mode.getRefreshRate();
            }
        }
        return best;
    }

    /**
     * During a session the screen stays on and refreshes fast, and the Wi-Fi
     * does not save power.
     */
    void keepScreenOn(boolean on) {
        runOnUiThread(() -> {
            if (on) {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            } else {
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            }
            refreshFast(on);
            if (wifiLock != null && wifiLock.isHeld() != on) {
                if (on) {
                    wifiLock.acquire();
                } else {
                    wifiLock.release();
                }
            }
        });
    }

    void askText() {
        runOnUiThread(() -> {
            if (typing != null && typing.isShowing()) {
                return;
            }
            EditText field = new EditText(this);
            field.setSingleLine();
            // The keyboard does not learn what is typed.
            field.setInputType(
                    InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
            field.setImeOptions(EditorInfo.IME_ACTION_DONE
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                    | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
            typing = new AlertDialog.Builder(this)
                    .setView(field)
                    .setPositiveButton(android.R.string.ok,
                            (dialog, which) -> nativeTyped(field.getText().toString()))
                    .setNegativeButton(android.R.string.cancel, null)
                    .create();
            field.setOnEditorActionListener((view, action, event) -> {
                nativeTyped(field.getText().toString());
                typing.dismiss();
                return true;
            });
            typing.getWindow().setSoftInputMode(
                    WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
            typing.show();
            field.requestFocus();
        });
    }

    void showError(String text) {
        runOnUiThread(() -> {
            telling = true;
            new AlertDialog.Builder(this)
                    .setTitle("SeriousX")
                    .setMessage(text)
                    .setPositiveButton(android.R.string.ok, null)
                    .setOnDismissListener(dialog -> finishAndRemoveTask())
                    .show();
        });
    }

    void closeApp() {
        runOnUiThread(() -> {
            if (!telling) {
                finishAndRemoveTask();
            }
        });
    }
}
