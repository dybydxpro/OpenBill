package com.OpenBill.app;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.accounts.AccountManagerCallback;
import android.accounts.AuthenticatorDescription;
import android.accounts.OperationCanceledException;
import android.app.Activity;
import android.app.Fragment;
import android.app.FragmentManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Bundle;

import java.io.IOException;

@SuppressWarnings("deprecation")
public final class GoogleDriveBridge extends Fragment {

    static final int OK = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;

    private static final String TAG = "OpenBill.google-drive";
    private static final int REQUEST = 1;
    private static final String GOOGLE = "com.google";
    private static final String DRIVE_FILE = "oauth2:https://www.googleapis.com/auth/drive.file";
    private static final String PREFS = "google-drive";
    private static final String ACCOUNT = "account";
    private static final String RECONNECT =
            "Google Drive access has expired or was removed. Connect Google Drive again.";

    private static native void onResult(long id, int code, String value);

    private static String lastToken;

    private long id;
    private boolean finished;

    public GoogleDriveBridge() {}

    public static void authorize(final Activity activity, final long id, final boolean interactive) {
        activity.runOnUiThread(() -> {
            try {
                if (!hasGoogleAccounts(activity)) {
                    onResult(id, ERROR, "Google Drive needs a Google account, and this phone "
                            + "doesn't support Google accounts (no Google Play services).");
                    return;
                }
                Account account = savedAccount(activity);
                if (account != null) {
                    requestToken(activity, account, id, interactive, false);
                } else if (interactive) {
                    chooseAccount(activity, id);
                } else {
                    onResult(id, ERROR, RECONNECT);
                }
            } catch (Throwable t) {
                onResult(id, ERROR, message(t));
            }
        });
    }

    public static void forget(final Activity activity) {
        final String token;
        synchronized (GoogleDriveBridge.class) {
            token = lastToken;
            lastToken = null;
        }
        activity.runOnUiThread(() -> {
            try {
                prefs(activity).edit().remove(ACCOUNT).apply();
                if (token != null) {
                    AccountManager.get(activity).invalidateAuthToken(GOOGLE, token);
                }
            } catch (Throwable ignored) {
            }
        });
    }

    private static void requestToken(final Activity activity, final Account account,
            final long id, final boolean interactive, final boolean fresh) {
        final AccountManager manager = AccountManager.get(activity);
        AccountManagerCallback<Bundle> callback = future -> {
            try {
                Bundle result = future.getResult();
                String token = result.getString(AccountManager.KEY_AUTHTOKEN);
                if (token == null) {
                    onResult(id, ERROR, result.containsKey(AccountManager.KEY_INTENT)
                            ? RECONNECT
                            : "Google gave no access.");
                } else if (!fresh) {
                    manager.invalidateAuthToken(GOOGLE, token);
                    requestToken(activity, account, id, interactive, true);
                } else {
                    remember(token);
                    onResult(id, OK, token);
                }
            } catch (OperationCanceledException e) {
                onResult(id, CANCELLED, "");
            } catch (Throwable t) {
                onResult(id, ERROR, message(t));
            }
        };
        if (interactive) {
            manager.getAuthToken(account, DRIVE_FILE, null, activity, callback, null);
        } else {
            manager.getAuthToken(account, DRIVE_FILE, null, false, callback, null);
        }
    }

    private static void chooseAccount(Activity activity, long id) {
        GoogleDriveBridge bridge = new GoogleDriveBridge();
        bridge.id = id;
        try {
            Intent chooser = AccountManager.newChooseAccountIntent(
                    null, null, new String[] {GOOGLE}, null, null, null, null);
            FilePickerBridge.installStateGuard(activity);
            activity.getFragmentManager()
                    .beginTransaction()
                    .add(bridge, TAG + id)
                    .commitNowAllowingStateLoss();
            bridge.startActivityForResult(chooser, REQUEST);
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
        String name = data == null ? null : data.getStringExtra(AccountManager.KEY_ACCOUNT_NAME);
        if (resultCode != Activity.RESULT_OK || name == null || activity == null) {
            finish(CANCELLED, "");
            return;
        }
        if (!handOver()) {
            return;
        }
        try {
            prefs(activity).edit().putString(ACCOUNT, name).apply();
            requestToken(activity, new Account(name, GOOGLE), id, true, false);
        } catch (Throwable t) {
            onResult(id, ERROR, message(t));
        }
    }

    private static Account savedAccount(Context context) {
        String name = prefs(context).getString(ACCOUNT, null);
        if (name == null) {
            return null;
        }
        for (Account account : AccountManager.get(context).getAccountsByType(GOOGLE)) {
            if (name.equals(account.name)) {
                return account;
            }
        }
        return null;
    }

    private static boolean hasGoogleAccounts(Context context) {
        for (AuthenticatorDescription type : AccountManager.get(context).getAuthenticatorTypes()) {
            if (GOOGLE.equals(type.type)) {
                return true;
            }
        }
        return false;
    }

    private static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    private static synchronized void remember(String token) {
        lastToken = token;
    }

    private void detach() {
        try {
            FragmentManager fm = getFragmentManager();
            if (fm != null) {
                fm.beginTransaction().remove(this).commitAllowingStateLoss();
            }
        } catch (Throwable ignored) {
        }
    }

    private synchronized void finish(int code, String value) {
        if (handOver()) {
            onResult(id, code, value);
        }
    }

    private synchronized boolean handOver() {
        if (finished) {
            return false;
        }
        finished = true;
        return true;
    }

    private static String message(Throwable t) {
        if (t instanceof IOException) {
            return "Couldn't reach Google. Check the internet connection and try again.";
        }
        String m = t.getMessage() == null ? t.toString() : t.getMessage();
        if (m.contains("UNREGISTERED_ON_API_CONSOLE") || m.contains("INVALID_AUDIENCE")) {
            return "This build of OpenBill isn't registered with Google for Drive access.";
        }
        if (m.contains("NetworkError")) {
            return "Couldn't reach Google. Check the internet connection and try again.";
        }
        return m;
    }
}
