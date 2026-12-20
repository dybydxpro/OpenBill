package com.OpenBill.app;

import android.app.Activity;
import android.app.Application;
import android.app.Fragment;
import android.app.FragmentManager;
import android.app.FragmentTransaction;
import android.content.ActivityNotFoundException;
import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

@SuppressWarnings("deprecation")
public final class FilePickerBridge extends Fragment {

    static final int OK = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;

    private static final String TAG = "OpenBill.file-picker";
    private static final int REQUEST = 1;
    private static final String FRAGMENTS_STATE = "android:fragments";

    private static native void onResult(int code, String value);

    private static boolean stateGuardInstalled;

    private ContentResolver resolver;
    private Intent intent;
    private File copyDir;
    private byte[] bytes;
    private String fileName;
    private boolean finished;

    public FilePickerBridge() {}

    public static void open(Activity activity, String[] mimeTypes) {
        Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(commonType(mimeTypes));
        if (mimeTypes.length > 1) {
            intent.putExtra(Intent.EXTRA_MIME_TYPES, mimeTypes);
        }
        FilePickerBridge picker = new FilePickerBridge();
        picker.intent = intent;
        picker.copyDir = new File(activity.getCacheDir(), "picked");
        show(activity, picker);
    }

    public static void save(Activity activity, String fileName, String mimeType, byte[] data) {
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType(mimeType);
        intent.putExtra(Intent.EXTRA_TITLE, fileName);
        FilePickerBridge picker = new FilePickerBridge();
        picker.intent = intent;
        picker.bytes = data;
        picker.fileName = fileName;
        show(activity, picker);
    }

    private static String commonType(String[] mimeTypes) {
        if (mimeTypes.length == 1) {
            return mimeTypes[0];
        }
        String group = null;
        for (String type : mimeTypes) {
            String g = type.substring(0, Math.max(type.indexOf('/'), 0));
            if (group == null) {
                group = g;
            } else if (!group.equals(g)) {
                return "*/*";
            }
        }
        return group == null || group.isEmpty() ? "*/*" : group + "/*";
    }

    private static void show(final Activity activity, final FilePickerBridge picker) {
        picker.resolver = activity.getContentResolver();
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    installStateGuard(activity);
                    FragmentManager fm = activity.getFragmentManager();
                    FragmentTransaction tx = fm.beginTransaction();
                    Fragment previous = fm.findFragmentByTag(TAG);
                    if (previous != null) {
                        tx.remove(previous);
                    }
                    tx.add(picker, TAG).commitNowAllowingStateLoss();
                    picker.startActivityForResult(picker.intent, REQUEST);
                } catch (ActivityNotFoundException e) {
                    picker.detach();
                    picker.finish(ERROR, "This phone has no app for choosing files.");
                } catch (Throwable t) {
                    picker.detach();
                    picker.finish(ERROR, message(t));
                }
            }
        });
    }

    static void installStateGuard(Activity activity) {
        if (stateGuardInstalled) {
            return;
        }
        stateGuardInstalled = true;
        activity.getApplication().registerActivityLifecycleCallbacks(
                new Application.ActivityLifecycleCallbacks() {
                    @Override
                    public void onActivitySaveInstanceState(Activity a, Bundle outState) {
                        outState.remove(FRAGMENTS_STATE);
                    }

                    @Override
                    public void onActivityCreated(Activity a, Bundle savedInstanceState) {}

                    @Override
                    public void onActivityStarted(Activity a) {}

                    @Override
                    public void onActivityResumed(Activity a) {}

                    @Override
                    public void onActivityPaused(Activity a) {}

                    @Override
                    public void onActivityStopped(Activity a) {}

                    @Override
                    public void onActivityDestroyed(Activity a) {}
                });
    }

    @Override
    public void onActivityResult(int requestCode, int resultCode, Intent result) {
        if (requestCode != REQUEST) {
            return;
        }
        detach();
        final Uri uri = result == null ? null : result.getData();
        if (resultCode != Activity.RESULT_OK || uri == null) {
            finish(CANCELLED, "");
            return;
        }
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    finish(OK, bytes == null ? copyIn(uri) : writeOut(uri));
                } catch (Throwable t) {
                    finish(ERROR, message(t));
                }
            }
        }, "OpenBill-file").start();
    }

    private String copyIn(Uri uri) throws IOException {
        File[] old = copyDir.listFiles();
        if (old != null) {
            for (File f : old) {
                f.delete();
            }
        }
        if (!copyDir.isDirectory() && !copyDir.mkdirs()) {
            throw new IOException("Couldn't prepare the app's cache folder.");
        }
        String name = displayName(uri, "picked-file").replace('/', '_').replace('\\', '_');
        File copy = new File(copyDir, name.startsWith(".") ? "_" + name : name);
        InputStream in = resolver.openInputStream(uri);
        if (in == null) {
            throw new IOException("The file couldn't be opened.");
        }
        try (InputStream src = in; OutputStream dst = new FileOutputStream(copy)) {
            byte[] buffer = new byte[64 * 1024];
            int n;
            while ((n = src.read(buffer)) != -1) {
                dst.write(buffer, 0, n);
            }
        }
        return copy.getAbsolutePath();
    }

    private String writeOut(Uri uri) throws IOException {
        try {
            OutputStream out = resolver.openOutputStream(uri, "w");
            if (out == null) {
                throw new IOException("The file couldn't be written.");
            }
            try (OutputStream dst = out) {
                dst.write(bytes);
            }
        } catch (IOException | RuntimeException e) {
            try {
                DocumentsContract.deleteDocument(resolver, uri);
            } catch (Throwable ignored) {
            }
            throw e;
        }
        return displayName(uri, fileName);
    }

    private String displayName(Uri uri, String fallback) {
        String[] columns = {OpenableColumns.DISPLAY_NAME};
        try (Cursor c = resolver.query(uri, columns, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) {
                String name = c.getString(0);
                if (!name.isEmpty()) {
                    return name;
                }
            }
        } catch (Throwable ignored) {
        }
        return fallback;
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
        if (finished) {
            return;
        }
        finished = true;
        bytes = null;
        onResult(code, value);
    }

    private static String message(Throwable t) {
        return t.getMessage() == null ? t.toString() : t.getMessage();
    }
}
