package com.bizzeh.seriousx;

import android.content.Context;
import android.hardware.BatteryState;
import android.hardware.input.InputManager;
import android.os.CombinedVibration;
import android.os.Handler;
import android.os.Looper;
import android.os.VibrationEffect;
import android.os.VibratorManager;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** Reads the controllers and makes them rumble, for crates/android-host. */
final class Controllers implements InputManager.InputDeviceListener {
    /** How often the batteries are read, as Android tells of no change. */
    private static final long BATTERY_EVERY_MS = 60_000;

    private final InputManager input;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable readAll = this::readAll;

    /** Told for each controller, and again as its battery changes. */
    private static native void nativeController(int id, String name, boolean rumbles, int battery);

    private static native void nativeControllerGone(int id);

    private static native void nativeButton(int id, int key, boolean down);

    private static native void nativeAxes(
            int id, float x, float y, float z, float rz, float hatX, float hatY,
            float leftTrigger, float rightTrigger);

    Controllers(Context context) {
        input = context.getSystemService(InputManager.class);
    }

    void start() {
        input.registerInputDeviceListener(this, handler);
        readAll();
    }

    void stop() {
        input.unregisterInputDeviceListener(this);
        handler.removeCallbacks(readAll);
    }

    private void readAll() {
        for (int id : input.getInputDeviceIds()) {
            onInputDeviceAdded(id);
        }
        handler.postDelayed(readAll, BATTERY_EVERY_MS);
    }

    private static boolean isController(InputDevice device) {
        return device != null
                && !device.isVirtual()
                && (device.supportsSource(InputDevice.SOURCE_GAMEPAD)
                        || device.supportsSource(InputDevice.SOURCE_JOYSTICK));
    }

    @Override
    public void onInputDeviceAdded(int id) {
        InputDevice device = input.getInputDevice(id);
        if (!isController(device)) {
            return;
        }
        BatteryState battery = device.getBatteryState();
        float capacity = battery.isPresent() ? battery.getCapacity() : Float.NaN;
        nativeController(
                id,
                device.getName(),
                device.getVibratorManager().getVibratorIds().length > 0,
                Float.isNaN(capacity) ? -1 : Math.round(capacity * 100));
    }

    @Override
    public void onInputDeviceChanged(int id) {
        onInputDeviceAdded(id);
    }

    @Override
    public void onInputDeviceRemoved(int id) {
        nativeControllerGone(id);
    }

    /** Whether the key is a controller's, which this takes. */
    boolean key(KeyEvent event) {
        if (!isController(event.getDevice())) {
            return false;
        }
        int key = event.getKeyCode();
        if (!KeyEvent.isGamepadButton(key)
                && (key < KeyEvent.KEYCODE_DPAD_UP || key > KeyEvent.KEYCODE_DPAD_RIGHT)) {
            // Such as the volume, or Share.
            return false;
        }
        if (event.getRepeatCount() == 0) {
            nativeButton(event.getDeviceId(), key, event.getAction() == KeyEvent.ACTION_DOWN);
        }
        return true;
    }

    /** Whether the move is a controller's, which this takes. */
    boolean motion(MotionEvent event) {
        if (!event.isFromSource(InputDevice.SOURCE_CLASS_JOYSTICK)
                || !isController(event.getDevice())) {
            return false;
        }
        nativeAxes(
                event.getDeviceId(),
                event.getAxisValue(MotionEvent.AXIS_X),
                event.getAxisValue(MotionEvent.AXIS_Y),
                event.getAxisValue(MotionEvent.AXIS_Z),
                event.getAxisValue(MotionEvent.AXIS_RZ),
                event.getAxisValue(MotionEvent.AXIS_HAT_X),
                event.getAxisValue(MotionEvent.AXIS_HAT_Y),
                // Controllers name their triggers in one of two ways.
                Math.max(
                        event.getAxisValue(MotionEvent.AXIS_LTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_BRAKE)),
                Math.max(
                        event.getAxisValue(MotionEvent.AXIS_RTRIGGER),
                        event.getAxisValue(MotionEvent.AXIS_GAS)));
        return true;
    }

    /**
     * Rumbles the controller {@code id}: on for {@code on} milliseconds and
     * off for {@code off}, {@code times} times. Called from the client's
     * threads.
     */
    void rumble(int id, float strong, float weak, int on, int off, int times) {
        InputDevice device = input.getInputDevice(id);
        if (device == null) {
            return;
        }
        VibratorManager motors = device.getVibratorManager();
        int[] ids = motors.getVibratorIds();
        if (ids.length == 0) {
            return;
        }
        // The first is the strong motor. A single one does the work of both.
        int first = amplitude(ids.length == 1 ? Math.max(strong, weak) : strong);
        int second = ids.length == 1 ? 0 : amplitude(weak);
        if ((first == 0 && second == 0) || on <= 0 || times <= 0) {
            motors.cancel();
            return;
        }
        CombinedVibration.ParallelCombination both = CombinedVibration.startParallel();
        if (first > 0) {
            both.addVibrator(ids[0], effect(first, on, off, times));
        }
        if (second > 0) {
            both.addVibrator(ids[1], effect(second, on, off, times));
        }
        motors.vibrate(both.combine());
    }

    private static int amplitude(float strength) {
        return Math.round(Math.min(Math.max(strength, 0), 1) * 255);
    }

    private static VibrationEffect effect(int amplitude, int on, int off, int times) {
        if (times == 1 || off <= 0) {
            return VibrationEffect.createOneShot((long) on * times, amplitude);
        }
        long[] lengths = new long[times * 2];
        int[] amplitudes = new int[times * 2];
        for (int turn = 0; turn < times; turn++) {
            lengths[turn * 2] = on;
            amplitudes[turn * 2] = amplitude;
            lengths[turn * 2 + 1] = off;
        }
        return VibrationEffect.createWaveform(lengths, amplitudes, -1);
    }
}
