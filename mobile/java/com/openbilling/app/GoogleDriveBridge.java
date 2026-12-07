package com.OpenBill.app;

import android.app.Activity;
import android.app.Fragment;
import android.app.FragmentManager;
import android.app.PendingIntent;
import android.content.Intent;

import com.google.android.gms.auth.api.identity.AuthorizationClient;
import com.google.android.gms.auth.api.identity.AuthorizationRequest;
import com.google.android.gms.auth.api.identity.AuthorizationResult;
import com.google.android.gms.auth.api.identity.ClearTokenRequest;
import com.google.android.gms.auth.api.identity.Identity;
import com.google.android.gms.common.api.ApiException;
import com.google.android.gms.common.api.CommonStatusCodes;
import com.google.android.gms.common.api.Scope;

import java.util.Collections;

/**
 * Gets Google Drive access tokens for the Rust app from Google Play services.
 *
 * Only the "files this app created" permission (drive.file) is requested, so
 * the app sees nothing else in the user's Drive. Play services keeps the grant
 * and renews tokens; the app stores no Google password or refresh token.
 *
 * When Google needs the user to choose an account or confirm, it hands back a
 * screen to show. Its result arrives through onActivityResult, which
 * NativeActivity ignores, so (as in FilePickerBridge) a headless Fragment
 * shows it and gets the result.
 */
@SuppressWarnings("deprecation") // android.app.Fragment: the kind a plain Activity supports.
public final class GoogleDriveBridge extends Fragment {

    static final int OK = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;

    private static final String TAG = "OpenBill.google-drive";
    private static final int REQUEST = 1;
    private static final String DRIVE_FILE = "https://www.googleapis.com/auth/drive.file";
    private static final String RECONNECT =
            "Google Drive access has expired or was removed. Connect Google Drive again.";

    /**
     * Implemented in Rust (mobile/src/android/google.rs). Called once per
     * request {@code id}. OK: the access token. ERROR: a message.
     */
    private static native void onResult(long id, int code, String value);

    /** The token handed out last, so forget() can clear it. */
    private static String lastToken;

    private long id;
    private boolean finished;

    public GoogleDriveBridge() {}

    /**
     * Asks Play services for a Drive token. With {@code interactive}, the
     * account chooser and consent screen may be shown; without, a request
     * that needs them fails. Safe to call from any thread.
     */
    public static void authorize(final Activity activity, final long id, final boolean interactive) {
        activity.runOnUiThread(() -> {
            try {
                AuthorizationRequest request = AuthorizationRequest.builder()
                        .setRequestedScopes(Collections.singletonList(new Scope(DRIVE_FILE)))
                        .build();
                Identity.getAuthorizationClient(activity)
                        .authorize(request)
                        .addOnSuccessListener(result -> {
                            if (!result.hasResolution()) {
                                deliver(id, result);
                            } else if (interactive) {
                                resolve(activity, id, result.getPendingIntent());
                            } else {
                                onResult(id, ERROR, RECONNECT);
                            }
                        })
                        .addOnFailureListener(e -> fail(id, e));
            } catch (Throwable t) {
                fail(id, t);
            }
        });
    }

    /**
     * Drops the cached token after the app's access was revoked, so the next
     * request gets a new grant instead of a dead token. Safe to call from any
     * thread.
     */
    public static void forget(final Activity activity) {
        final String token;
        synchronized (GoogleDriveBridge.class) {
            token = lastToken;
            lastToken = null;
        }
        if (token == null) {
            return;
        }
        activity.runOnUiThread(() -> {
            try {
                Identity.getAuthorizationClient(activity)
                        .clearToken(ClearTokenRequest.builder().setToken(token).build());
            } catch (Throwable ignored) {
                // Best effort: the token expires within the hour anyway.
            }
        });
    }

    /** Shows Google's account chooser / consent screen. */
    private static void resolve(Activity activity, long id, PendingIntent screen) {
        GoogleDriveBridge bridge = new GoogleDriveBridge();
        bridge.id = id;
        try {
            FilePickerBridge.installStateGuard(activity);
            activity.getFragmentManager()
                    .beginTransaction()
                    .add(bridge, TAG + id)
                    .commitNowAllowingStateLoss();
            bridge.startIntentSenderForResult(
                    screen.getIntentSender(), REQUEST, null, 0, 0, 0, null);
        } catch (Throwable t) {
            bridge.detach();
            bridge.finish(ERROR, message(t));
        }
    }

    @Override
    public void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode != REQUEST) {
            return;
        }
        Activity activity = getActivity();
        detach();
        if (resultCode != Activity.RESULT_OK || data == null || activity == null) {
            finish(CANCELLED, "");
            return;
        }
        try {
            AuthorizationClient client = Identity.getAuthorizationClient(activity);
            String token = client.getAuthorizationResultFromIntent(data).getAccessToken();
            remember(token);
            finish(token == null ? ERROR : OK, token == null ? "Google gave no access." : token);
        } catch (Throwable t) {
            if (cancelled(t)) {
                finish(CANCELLED, "");
            } else {
                finish(ERROR, message(t));
            }
        }
    }

    private static void deliver(long id, AuthorizationResult result) {
        String token = result.getAccessToken();
        if (token == null) {
            onResult(id, ERROR, "Google gave no access.");
            return;
        }
        remember(token);
        onResult(id, OK, token);
    }

    private static synchronized void remember(String token) {
        if (token != null) {
            lastToken = token;
        }
    }

    private static void fail(long id, Throwable t) {
        if (cancelled(t)) {
            onResult(id, CANCELLED, "");
        } else {
            onResult(id, ERROR, message(t));
        }
    }

    private void detach() {
        try {
            FragmentManager fm = getFragmentManager();
            if (fm != null) {
                fm.beginTransaction().remove(this).commitAllowingStateLoss();
            }
        } catch (Throwable ignored) {
            // Already gone.
        }
    }

    private synchronized void finish(int code, String value) {
        if (finished) {
            return;
        }
        finished = true;
        onResult(id, code, value);
    }

    private static boolean cancelled(Throwable t) {
        return t instanceof ApiException
                && ((ApiException) t).getStatusCode() == CommonStatusCodes.CANCELED;
    }

    private static String message(Throwable t) {
        if (t instanceof ApiException) {
            switch (((ApiException) t).getStatusCode()) {
                case CommonStatusCodes.NETWORK_ERROR:
                case CommonStatusCodes.TIMEOUT:
                    return "Couldn't reach Google. Check the internet connection and try again.";
                case CommonStatusCodes.DEVELOPER_ERROR:
                    return "This build of OpenBill isn't registered with Google for Drive access.";
                case CommonStatusCodes.SIGN_IN_REQUIRED:
                    return RECONNECT;
                case CommonStatusCodes.SERVICE_VERSION_UPDATE_REQUIRED:
                case CommonStatusCodes.SERVICE_DISABLED:
                case CommonStatusCodes.API_NOT_CONNECTED:
                    return "Google Drive needs Google Play services, which is missing, disabled or out of date on this phone.";
                default:
                    break;
            }
        }
        return t.getMessage() == null ? t.toString() : t.getMessage();
    }
}
