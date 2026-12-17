// Cleis on Android (D-295): the system's autofill (78b, no keyboard of ours). For a sign-in
// form in an app or a web page, Android shows "Cleis" above the fields; a touch opens
// `FillActivity` (fingerprint or password), which fills the login that matches the page's
// domain or the app. No login is known here before that touch. Written for Cleis.
package app.matv.cleis;

import android.app.PendingIntent;
import android.app.assist.AssistStructure;
import android.content.Intent;
import android.os.CancellationSignal;
import android.service.autofill.AutofillService;
import android.service.autofill.Dataset;
import android.service.autofill.FillCallback;
import android.service.autofill.FillContext;
import android.service.autofill.FillRequest;
import android.service.autofill.FillResponse;
import android.service.autofill.SaveCallback;
import android.service.autofill.SaveRequest;
import android.text.InputType;
import android.view.View;
import android.view.autofill.AutofillId;
import android.widget.RemoteViews;

import java.util.List;

public class CleisAutofill extends AutofillService {
    private static final class Found {
        AutofillId user;
        AutofillId pass;
        AutofillId lastText;
        String domain;
    }

    private static boolean hinted(String[] hints, String... words) {
        if (hints == null) return false;
        for (String h : hints) {
            if (h == null) continue;
            String l = h.toLowerCase();
            for (String w : words) if (l.contains(w)) return true;
        }
        return false;
    }

    private static boolean isPassword(AssistStructure.ViewNode n) {
        int t = n.getInputType();
        int v = t & InputType.TYPE_MASK_VARIATION;
        int c = t & InputType.TYPE_MASK_CLASS;
        if (c == InputType.TYPE_CLASS_TEXT && (v == InputType.TYPE_TEXT_VARIATION_PASSWORD
                || v == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
                || v == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD)) return true;
        if (c == InputType.TYPE_CLASS_NUMBER && v == InputType.TYPE_NUMBER_VARIATION_PASSWORD) return true;
        if (hinted(n.getAutofillHints(), "password")) return true;
        if (n.getHtmlInfo() != null && n.getHtmlInfo().getAttributes() != null) {
            for (android.util.Pair<String, String> p : n.getHtmlInfo().getAttributes()) {
                if ("type".equals(p.first) && "password".equals(p.second)) return true;
            }
        }
        return false;
    }

    private static boolean isUser(AssistStructure.ViewNode n) {
        if (hinted(n.getAutofillHints(), "username", "email", "login")) return true;
        int v = n.getInputType() & InputType.TYPE_MASK_VARIATION;
        if (v == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS || v == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS) return true;
        String id = n.getIdEntry() == null ? "" : n.getIdEntry().toLowerCase();
        String hint = n.getHint() == null ? "" : n.getHint().toLowerCase();
        return id.contains("user") || id.contains("login") || id.contains("email")
                || hint.contains("user") || hint.contains("e-mail") || hint.contains("email");
    }

    private static void walk(AssistStructure.ViewNode n, Found f) {
        if (n == null) return;
        if (f.domain == null && n.getWebDomain() != null && !n.getWebDomain().isEmpty()) {
            f.domain = n.getWebDomain();
        }
        boolean field = n.getAutofillId() != null && n.getAutofillType() == View.AUTOFILL_TYPE_TEXT
                && n.getVisibility() == View.VISIBLE;
        if (field) {
            if (f.pass == null && isPassword(n)) {
                f.pass = n.getAutofillId();
                if (f.user == null) f.user = f.lastText;
            } else if (f.user == null && isUser(n)) {
                f.user = n.getAutofillId();
            } else if (!isPassword(n)) {
                f.lastText = n.getAutofillId();
            }
        }
        for (int k = 0; k < n.getChildCount(); k++) walk(n.getChildAt(k), f);
    }

    @Override
    public void onFillRequest(FillRequest request, CancellationSignal signal, FillCallback callback) {
        List<FillContext> contexts = request.getFillContexts();
        AssistStructure s = contexts.get(contexts.size() - 1).getStructure();
        String pkg = s.getActivityComponent() == null ? "" : s.getActivityComponent().getPackageName();
        if (getPackageName().equals(pkg)) {
            callback.onSuccess(null);
            return;
        }
        Found f = new Found();
        for (int k = 0; k < s.getWindowNodeCount(); k++) walk(s.getWindowNodeAt(k).getRootViewNode(), f);
        if (f.pass == null && f.user == null) {
            callback.onSuccess(null);
            return;
        }
        Intent i = new Intent(this, FillActivity.class)
                .putExtra("domain", f.domain == null ? "" : f.domain)
                .putExtra("package", pkg)
                .putExtra("user_id", f.user)
                .putExtra("pass_id", f.pass);
        PendingIntent p = PendingIntent.getActivity(this, 1, i,
                PendingIntent.FLAG_CANCEL_CURRENT | PendingIntent.FLAG_MUTABLE);
        RemoteViews look = new RemoteViews(getPackageName(), android.R.layout.simple_list_item_1);
        look.setTextViewText(android.R.id.text1, "Cleis");
        Dataset.Builder d = new Dataset.Builder(look);
        if (f.user != null) d.setValue(f.user, null, look);
        if (f.pass != null) d.setValue(f.pass, null, look);
        d.setAuthentication(p.getIntentSender());
        callback.onSuccess(new FillResponse.Builder().addDataset(d.build()).build());
    }

    @Override
    public void onSaveRequest(SaveRequest request, SaveCallback callback) {
        callback.onSuccess();
    }
}
