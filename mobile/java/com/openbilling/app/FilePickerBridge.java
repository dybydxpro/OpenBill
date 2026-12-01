package com.openbilling.app;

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

/**
 * Opens the system file picker and the system "Save as" screen for the Rust app.
 *
 * A picker reports through onActivityResult, which NativeActivity ignores. So
 * this headless Fragment is added to the activity: it starts the picker and
 * gets the result. Like BiometricBridge it is compiled to a .dex by
 * mobile/build.rs, loaded with InMemoryDexClassLoader, and reports back
 * through the native onResult method (registered from Rust).
 *
 * Files are copied on a background thread, because a file from a cloud
 * provider may have to be downloaded first.
 */
@SuppressWarnings("deprecation") // android.app.Fragment: the kind a plain Activity supports.
public final class FilePickerBridge extends Fragment {

    static final int OK = 0;
    static final int CANCELLED = 1;
    static final int ERROR = 2;

    private static final String TAG = "openbilling.file-picker";
    private static final int REQUEST = 1;
    /** Where Activity saves its fragments (Activity.FRAGMENTS_TAG). */
    private static final String FRAGMENTS_STATE = "android:fragments";

    /**
     * Implemented in Rust (mobile/src/android/picker.rs). Called once per
     * dialog. OK: the path of the copy (open) or the saved file's name (save).
     * ERROR: a message.
     */
    private static native void onResult(int code, String value);

    private static boolean stateGuardInstalled;

    private ContentResolver resolver;
    private Intent intent;
    /** Open: folder that receives the copy of the chosen file. */
    private File copyDir;
    /** Save: the file's content and suggested name. */
    private byte[] bytes;
    private String fileName;
    private boolean finished;

    public FilePickerBridge() {}

    /** Lets the user choose a file of one of {@code mimeTypes}. Safe to call from any thread. */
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

    /** Lets the user choose where to save {@code data}. Safe to call from any thread. */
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

    /** "image/png" + "image/jpeg" -> "image/*", so photo apps are offered too. */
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

    /**
     * Keeps this fragment out of the activity's saved state. The system can't
     * recreate this class (it isn't in the APK), so if Android stopped the app
     * while a picker was open, restoring the fragment would crash on restart.
     */
    private static void installStateGuard(Activity activity) {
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
        }, "openbilling-file").start();
    }

    /** Copies the chosen file into the cache and returns the copy's path. */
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

    /** Writes the file to the place the user chose and returns its name. */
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
            // Don't leave an empty file behind.
            try {
                DocumentsContract.deleteDocument(resolver, uri);
            } catch (Throwable ignored) {
                // Not every provider can delete; the error below matters more.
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
            // Some providers can't answer; the fallback is fine.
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
            // Already gone.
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
