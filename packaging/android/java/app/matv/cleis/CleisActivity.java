// Cleis on Android (D-295): the app's activity. Still a NativeActivity (the app is drawn by
// the Rust library, `android_main`); this class adds what only Java can do, called from Rust
// by name (`cleis_android::android::bridge::call`: text arguments, text answer, null for
// nothing). Answers that come later (a prompt, a picker) wait in `take…` until Rust asks.
// Written for Cleis.
package app.matv.cleis;

import android.Manifest;
import android.app.AlarmManager;
import android.app.NativeActivity;
import android.app.role.RoleManager;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.provider.ContactsContract;
import android.provider.MediaStore;
import android.provider.Settings;
import android.view.autofill.AutofillManager;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

public class CleisActivity extends NativeActivity {
    private static final int PICK = 41;
    private static final int ROLE = 42;
    private static final int ASK = 43;

    private volatile String bio;
    private volatile String picked;
    private volatile String role;

    // ---- Fingerprint (78a) ----

    public String bioState() {
        return Secure.bioState(this);
    }

    public String bioSeal(String title, String cancel, String plain) {
        bio = null;
        runOnUiThread(() -> Secure.bioSeal(this, title, cancel, plain, r -> bio = r));
        return "";
    }

    public String bioOpen(String title, String cancel, String iv, String sealed) {
        bio = null;
        runOnUiThread(() -> Secure.bioOpen(this, title, cancel, iv, sealed, r -> bio = r));
        return "";
    }

    public String bioTake() {
        String r = bio;
        bio = null;
        return r;
    }

    public String bioForget() {
        Secure.forget(Secure.BIO);
        return "";
    }

    // ---- The device key ----

    public String ksSeal(String plain) {
        return Secure.seal(plain);
    }

    public String ksOpen(String sealed) {
        return Secure.open(sealed);
    }

    // ---- Pictures for a page (78i, Media) ----

    public String pickImages() {
        picked = null;
        Intent i;
        if (Build.VERSION.SDK_INT >= 33) {
            i = new Intent(MediaStore.ACTION_PICK_IMAGES);
            i.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, 20);
        } else {
            i = new Intent(Intent.ACTION_GET_CONTENT);
            i.setType("image/*");
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        }
        runOnUiThread(() -> startActivityForResult(i, PICK));
        return "";
    }

    /** The pictures chosen, copied into the app's cache: one path a line ("" for none). */
    public String takePicked() {
        String r = picked;
        picked = null;
        return r;
    }

    private String copyIn(Uri uri, int n) {
        try {
            String name = "picked-" + System.currentTimeMillis() + "-" + n;
            try (Cursor c = getContentResolver().query(uri, new String[] {MediaStore.MediaColumns.DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst() && c.getString(0) != null) {
                    name = n + "-" + c.getString(0).replaceAll("[^A-Za-z0-9._ -]", "_");
                }
            }
            File dir = new File(getCacheDir(), "picked");
            dir.mkdirs();
            File out = new File(dir, name);
            try (InputStream in = getContentResolver().openInputStream(uri);
                 OutputStream o = new FileOutputStream(out)) {
                byte[] buf = new byte[65536];
                int k;
                while (in != null && (k = in.read(buf)) > 0) {
                    o.write(buf, 0, k);
                }
            }
            return out.getAbsolutePath();
        } catch (Exception e) {
            return null;
        }
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code == PICK) {
            StringBuilder sb = new StringBuilder();
            if (result == RESULT_OK && data != null) {
                int n = 0;
                if (data.getClipData() != null) {
                    for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                        String p = copyIn(data.getClipData().getItemAt(i).getUri(), n++);
                        if (p != null) sb.append(p).append('\n');
                    }
                } else if (data.getData() != null) {
                    String p = copyIn(data.getData(), n);
                    if (p != null) sb.append(p).append('\n');
                }
            }
            picked = sb.toString();
        } else if (code == ROLE) {
            role = result == RESULT_OK ? "on" : "off";
        }
    }

    // ---- Permissions ----

    /** "yes", or the system's question shown and "asked". */
    public String permission(String name) {
        if (checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED) {
            return "yes";
        }
        runOnUiThread(() -> requestPermissions(new String[] {name}, ASK));
        return "asked";
    }

    public String permitted(String name) {
        return checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED ? "yes" : "no";
    }

    // ---- The phone's address book (78l, import) ----

    /** The phone's contacts as JSON (name, phones, e-mails, company), or null without leave. */
    public String phoneContacts() {
        if (checkSelfPermission(Manifest.permission.READ_CONTACTS) != PackageManager.PERMISSION_GRANTED) {
            return null;
        }
        try {
            ContentResolver r = getContentResolver();
            JSONObject byId = new JSONObject();
            String[] cols = {ContactsContract.Data.CONTACT_ID, ContactsContract.Data.MIMETYPE,
                    ContactsContract.Data.DATA1, ContactsContract.Data.DATA4};
            try (Cursor c = r.query(ContactsContract.Data.CONTENT_URI, cols, null, null, null)) {
                while (c != null && c.moveToNext()) {
                    String id = c.getString(0), mime = c.getString(1), d1 = c.getString(2);
                    if (d1 == null || d1.isEmpty()) continue;
                    JSONObject o = byId.optJSONObject(id);
                    if (o == null) {
                        o = new JSONObject().put("phones", new JSONArray()).put("emails", new JSONArray());
                        byId.put(id, o);
                    }
                    switch (mime) {
                        case ContactsContract.CommonDataKinds.StructuredName.CONTENT_ITEM_TYPE:
                            o.put("name", d1);
                            break;
                        case ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE:
                            o.getJSONArray("phones").put(d1);
                            break;
                        case ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE:
                            o.getJSONArray("emails").put(d1);
                            break;
                        case ContactsContract.CommonDataKinds.Organization.CONTENT_ITEM_TYPE:
                            o.put("company", d1);
                            String title = c.getString(3);
                            if (title != null) o.put("title", title);
                            break;
                        default:
                            break;
                    }
                }
            }
            JSONArray out = new JSONArray();
            for (java.util.Iterator<String> it = byId.keys(); it.hasNext(); ) {
                JSONObject o = byId.getJSONObject(it.next());
                if (o.has("name")) out.put(o);
            }
            return out.toString();
        } catch (Exception e) {
            return null;
        }
    }

    // ---- What the screens without the app read (widget, caller names, reminders) ----

    /** Keeps the lists (JSON: "codes", "calls", "reminders") sealed on this phone. */
    public String keep(String json) {
        try {
            Store.write(this, new JSONObject(json));
            Reminders.schedule(this);
            CodesWidget.refresh(this);
            return "ok";
        } catch (Exception e) {
            return null;
        }
    }

    public String forgetKept() {
        Store.erase(this);
        Reminders.schedule(this);
        CodesWidget.refresh(this);
        return "";
    }

    public String widgetShown() {
        AppWidgetManager m = AppWidgetManager.getInstance(this);
        int[] ids = m.getAppWidgetIds(new ComponentName(this, CodesWidget.class));
        return ids != null && ids.length > 0 ? "yes" : "no";
    }

    // ---- Autofill and caller names: the system's settings ----

    public String autofillOn() {
        AutofillManager m = getSystemService(AutofillManager.class);
        return m != null && m.hasEnabledAutofillServices() ? "yes" : "no";
    }

    public String openAutofill() {
        Intent i = new Intent(Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE);
        i.setData(Uri.parse("package:" + getPackageName()));
        runOnUiThread(() -> {
            try {
                startActivity(i);
            } catch (Exception e) {
                startActivity(new Intent(Settings.ACTION_SETTINGS));
            }
        });
        return "";
    }

    public String callerOn() {
        if (Build.VERSION.SDK_INT < 29) return "absent";
        RoleManager m = getSystemService(RoleManager.class);
        if (m == null || !m.isRoleAvailable(RoleManager.ROLE_CALL_SCREENING)) return "absent";
        return m.isRoleHeld(RoleManager.ROLE_CALL_SCREENING) ? "yes" : "no";
    }

    public String askCaller() {
        if (Build.VERSION.SDK_INT < 29) return null;
        RoleManager m = getSystemService(RoleManager.class);
        if (m == null) return null;
        role = null;
        Intent i = m.createRequestRoleIntent(RoleManager.ROLE_CALL_SCREENING);
        runOnUiThread(() -> startActivityForResult(i, ROLE));
        return "";
    }

    public String takeRole() {
        String r = role;
        role = null;
        return r;
    }

    public String exactAlarms() {
        if (Build.VERSION.SDK_INT < 31) return "yes";
        AlarmManager a = getSystemService(AlarmManager.class);
        return a != null && a.canScheduleExactAlarms() ? "yes" : "no";
    }
}
