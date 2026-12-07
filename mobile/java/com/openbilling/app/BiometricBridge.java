package com.OpenBill.app;

import android.app.Activity;
import android.content.DialogInterface;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.hardware.fingerprint.FingerprintManager;
import android.os.Build;
import android.os.CancellationSignal;

public final class BiometricBridge extends BiometricPrompt.AuthenticationCallback
        implements DialogInterface.OnClickListener, Runnable {

    static final int SUCCESS = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;
    static final int INTERRUPTED = 3;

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
        }
        return false;
    }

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
        int code = errorCode == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED ? CANCELLED
                : errorCode == BiometricPrompt.BIOMETRIC_ERROR_CANCELED ? INTERRUPTED
                : ERROR;
        finish(code, errString == null ? "" : errString.toString());
    }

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
