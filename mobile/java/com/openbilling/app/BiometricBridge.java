package com.openbilling.app;

import android.app.Activity;
import android.content.DialogInterface;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.hardware.fingerprint.FingerprintManager;
import android.os.Build;
import android.os.CancellationSignal;

/**
 * Shows the system biometric prompt for the Rust app.
 *
 * The app is a NativeActivity with no Java code of its own, so this class is
 * compiled to a .dex by mobile/build.rs, loaded at runtime with
 * InMemoryDexClassLoader, and reports back through the native onResult
 * method (registered from Rust).
 *
 * Only strong biometrics (fingerprint, secure face unlock) are allowed. The
 * PIN in the app stays the fallback, so device credentials are not offered.
 */
public final class BiometricBridge extends BiometricPrompt.AuthenticationCallback
        implements DialogInterface.OnClickListener, Runnable {

    static final int SUCCESS = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;
    /** The system closed the prompt (app not in front yet, screen off, ...). */
    static final int INTERRUPTED = 3;

    /** Implemented in Rust (mobile/src/android.rs). Called once per prompt. */
    private static native void onResult(int code, String message);

    private final Activity activity;
    private final String title;
    private final String subtitle;
    private final String cancel;
    private boolean finished;

    private BiometricBridge(Activity activity, String title, String subtitle, String cancel) {
        this.activity = activity;
        this.title = title;
        this.subtitle = subtitle;
        this.cancel = cancel;
    }

    /** True when biometrics are enrolled and usable right now. */
    @SuppressWarnings("deprecation")
    public static boolean isAvailable(Activity activity) {
        try {
            if (Build.VERSION.SDK_INT >= 30) {
                BiometricManager bm = activity.getSystemService(BiometricManager.class);
                return bm != null
                        && bm.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                                == BiometricManager.BIOMETRIC_SUCCESS;
            }
            if (Build.VERSION.SDK_INT == 29) {
                BiometricManager bm = activity.getSystemService(BiometricManager.class);
                return bm != null && bm.canAuthenticate() == BiometricManager.BIOMETRIC_SUCCESS;
            }
            if (Build.VERSION.SDK_INT == 28) {
                FingerprintManager fm = activity.getSystemService(FingerprintManager.class);
                return fm != null && fm.isHardwareDetected() && fm.hasEnrolledFingerprints();
            }
        } catch (Throwable ignored) {
            // Missing permission or a vendor quirk: treat as unavailable.
        }
        return false; // BiometricPrompt needs Android 9 (API 28).
    }

    /** Shows the prompt. Safe to call from any thread. */
    public static void authenticate(Activity activity, String title, String subtitle, String cancel) {
        activity.runOnUiThread(new BiometricBridge(activity, title, subtitle, cancel));
    }

    @Override
    public void run() {
        try {
            BiometricPrompt.Builder builder = new BiometricPrompt.Builder(activity)
                    .setTitle(title)
                    .setNegativeButton(cancel, activity.getMainExecutor(), this);
            if (subtitle != null && !subtitle.isEmpty()) {
                builder.setSubtitle(subtitle);
            }
            if (Build.VERSION.SDK_INT >= 29) {
                builder.setConfirmationRequired(false);
            }
            if (Build.VERSION.SDK_INT >= 30) {
                builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG);
            }
            builder.build().authenticate(new CancellationSignal(), activity.getMainExecutor(), this);
        } catch (Throwable t) {
            finish(ERROR, t.getMessage() == null ? t.toString() : t.getMessage());
        }
    }

    @Override
    public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
        finish(SUCCESS, "");
    }

    @Override
    public void onAuthenticationError(int errorCode, CharSequence errString) {
        // The "Use PIN" button is reported through onClick, not here.
        // BIOMETRIC_ERROR_CANCELED is the system, not the user: it happens when
        // the prompt opens before the activity is in front, so Rust retries.
        int code = errorCode == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED ? CANCELLED
                : errorCode == BiometricPrompt.BIOMETRIC_ERROR_CANCELED ? INTERRUPTED
                : ERROR;
        finish(code, errString == null ? "" : errString.toString());
    }

    // onAuthenticationFailed (a finger that doesn't match) is not final: the
    // system prompt says so and lets the user try again.

    /** The "Use PIN" / "Cancel" button. */
    @Override
    public void onClick(DialogInterface dialog, int which) {
        finish(CANCELLED, "");
    }

    private void finish(int code, String message) {
        if (finished) {
            return;
        }
        finished = true;
        onResult(code, message);
    }
}
