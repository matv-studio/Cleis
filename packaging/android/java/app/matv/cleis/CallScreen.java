// Cleis on Android (D-295): a Cleis name on an incoming call (78l) without copying the
// contacts into the phone's book. Android lets an app that holds the "caller ID & spam" role
// see each call from a number the phone's book does not know (CallScreeningService); the call
// always goes through, and when the number is a Cleis contact's, a notification gives the name
// (and company). The numbers come from the list the app keeps (`Store`, "calls"). Written for
// Cleis.
package app.matv.cleis;

import android.app.Notification;
import android.app.NotificationManager;
import android.net.Uri;
import android.telecom.Call;
import android.telecom.CallScreeningService;

import org.json.JSONObject;

public class CallScreen extends CallScreeningService {
    static final String CHANNEL = "calls";

    /** The last nine digits: the same number written with or without its country code. */
    static String digits(String number) {
        String d = number == null ? "" : number.replaceAll("[^0-9]", "");
        return d.length() > 9 ? d.substring(d.length() - 9) : d;
    }

    @Override
    public void onScreenCall(Call.Details details) {
        respondToCall(details, new CallResponse.Builder().build());
        if (details.getCallDirection() != Call.Details.DIRECTION_INCOMING) return;
        Uri h = details.getHandle();
        if (h == null) return;
        String key = digits(h.getSchemeSpecificPart());
        if (key.length() < 6) return;
        JSONObject calls = Store.read(this).optJSONObject("calls");
        String name = calls == null ? null : calls.optString(key, null);
        if (name == null || name.isEmpty()) return;
        Reminders.channel(this, CHANNEL, "Callers", NotificationManager.IMPORTANCE_HIGH);
        Notification hidden = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.sym_call_incoming)
                .setContentTitle("Cleis")
                .setContentText("Known caller")
                .build();
        Notification n = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.sym_call_incoming)
                .setContentTitle(name)
                .setContentText(h.getSchemeSpecificPart())
                .setCategory(Notification.CATEGORY_CALL)
                .setTimeoutAfter(60_000)
                .setAutoCancel(true)
                .setVisibility(Notification.VISIBILITY_PRIVATE)
                .setPublicVersion(hidden)
                .build();
        NotificationManager m = getSystemService(NotificationManager.class);
        if (m != null) m.notify("caller", 1, n);
    }
}
