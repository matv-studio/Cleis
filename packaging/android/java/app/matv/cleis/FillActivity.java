// Cleis on Android (D-295): opens the vault for a moment without the app, for the system's
// autofill (78b) and the 2FA widget. The fingerprint when "Open with" › Fingerprint is on
// (`Secure.bioOpen` on the key the app sealed in `vault.cleis.bio`), the vault's password
// otherwise; then the Rust library opens the vault and answers (`Native.call`: the matching
// logins, or a 2FA code). Nothing is kept: the vault is closed again at once. Written for Cleis.
package app.matv.cleis;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.os.Bundle;
import android.os.PersistableBundle;
import android.service.autofill.Dataset;
import android.text.InputType;
import android.view.autofill.AutofillId;
import android.view.autofill.AutofillManager;
import android.view.autofill.AutofillValue;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.RemoteViews;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

public class FillActivity extends Activity {
    private AlertDialog shown;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        JSONObject bio = Store.bio(this);
        if (bio != null && "ready".equals(Secure.bioState(this))) {
            Secure.bioOpen(this, "Cleis", "Use the password", bio.optString("iv"), bio.optString("wrapped"), r -> {
                if (r.startsWith("ok:")) {
                    ask(new JSONObject(), r.substring(3), bio.optString("sealed"));
                } else {
                    password();
                }
            });
        } else {
            password();
        }
    }

    private void password() {
        EditText box = new EditText(this);
        box.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        box.setHint("Password");
        FrameLayout pad = new FrameLayout(this);
        int p = (int) (20 * getResources().getDisplayMetrics().density);
        pad.setPadding(p, p / 2, p, 0);
        pad.addView(box);
        shown = new AlertDialog.Builder(this)
                .setTitle("Cleis")
                .setView(pad)
                .setPositiveButton("Unlock", (d, w) -> {
                    try {
                        ask(new JSONObject().put("password", box.getText().toString()), null, null);
                    } catch (Exception e) {
                        finish();
                    }
                })
                .setNegativeButton("Cancel", (d, w) -> finish())
                .setOnCancelListener(d -> finish())
                .show();
    }

    /** The request, answered on a thread of its own (Argon2id takes a moment). */
    private void ask(JSONObject req, String key, String sealed) {
        try {
            req.put("vault", Store.vault(this).getAbsolutePath());
            if (key != null) req.put("key", key).put("sealed", sealed);
            Intent i = getIntent();
            String code = i.getStringExtra("code");
            if (code != null) {
                req.put("op", "code").put("id", code);
            } else {
                req.put("op", "fill")
                        .put("domain", i.getStringExtra("domain") == null ? "" : i.getStringExtra("domain"))
                        .put("package", i.getStringExtra("package") == null ? "" : i.getStringExtra("package"));
            }
        } catch (Exception e) {
            finish();
            return;
        }
        Toast.makeText(this, "Opening…", Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String answer = Native.call(req.toString());
            runOnUiThread(() -> answered(answer));
        }).start();
    }

    private void answered(String answer) {
        JSONObject a;
        try {
            a = new JSONObject(answer);
        } catch (Exception e) {
            finish();
            return;
        }
        if (a.has("error")) {
            Toast.makeText(this, a.optString("error"), Toast.LENGTH_LONG).show();
            if ("wrong".equals(a.optString("why"))) {
                password();
            } else {
                finish();
            }
            return;
        }
        if (a.has("code")) {
            ClipboardManager cm = getSystemService(ClipboardManager.class);
            if (cm != null) {
                ClipData clip = ClipData.newPlainText("Cleis", a.optString("code"));
                PersistableBundle extras = new PersistableBundle();
                extras.putBoolean("android.content.extra.IS_SENSITIVE", true);
                clip.getDescription().setExtras(extras);
                cm.setPrimaryClip(clip);
            }
            shown = new AlertDialog.Builder(this)
                    .setTitle(a.optString("name"))
                    .setMessage(a.optString("code") + "\n\nCopied")
                    .setPositiveButton("Done", (d, w) -> finish())
                    .setOnCancelListener(d -> finish())
                    .show();
            return;
        }
        JSONArray items = a.optJSONArray("items");
        if (items == null || items.length() == 0) {
            Toast.makeText(this, "Nothing in Cleis for this", Toast.LENGTH_LONG).show();
            finish();
            return;
        }
        if (items.length() == 1) {
            fill(items.optJSONObject(0));
            return;
        }
        String[] names = new String[items.length()];
        for (int k = 0; k < items.length(); k++) {
            JSONObject o = items.optJSONObject(k);
            String user = o.optString("user");
            names[k] = o.optString("name") + (user.isEmpty() ? "" : " · " + user);
        }
        shown = new AlertDialog.Builder(this)
                .setTitle("Cleis")
                .setItems(names, (d, w) -> fill(items.optJSONObject(w)))
                .setOnCancelListener(d -> finish())
                .show();
    }

    /** The login handed to the field that asked (`CleisAutofill`). */
    private void fill(JSONObject o) {
        Intent i = getIntent();
        AutofillId user = i.getParcelableExtra("user_id");
        AutofillId pass = i.getParcelableExtra("pass_id");
        RemoteViews look = new RemoteViews(getPackageName(), android.R.layout.simple_list_item_1);
        look.setTextViewText(android.R.id.text1, o.optString("name"));
        Dataset.Builder b = new Dataset.Builder(look);
        boolean any = false;
        if (user != null && !o.optString("user").isEmpty()) {
            b.setValue(user, AutofillValue.forText(o.optString("user")));
            any = true;
        }
        if (pass != null && !o.optString("password").isEmpty()) {
            b.setValue(pass, AutofillValue.forText(o.optString("password")));
            any = true;
        }
        if (any) {
            Intent result = new Intent().putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, b.build());
            setResult(RESULT_OK, result);
        }
        finish();
    }

    @Override
    protected void onDestroy() {
        if (shown != null) shown.dismiss();
        super.onDestroy();
    }
}
