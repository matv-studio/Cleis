// Cleis on Android (D-295): the calendar's reminders as notifications (78c), while the app is
// closed. The app keeps the coming ones (title, time) with `Store`; this sets an alarm for each,
// again after a restart of the phone. A reminder's text is hidden on the locked screen (78h):
// "Cleis · Reminder" shows there. Written for Cleis.
package app.matv.cleis;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONObject;

public class Reminders extends BroadcastReceiver {
    static final String CHANNEL = "reminders";
    private static final String FIRE = "app.matv.cleis.REMINDER";

    @Override
    public void onReceive(Context cx, Intent i) {
        if (FIRE.equals(i.getAction())) {
            show(cx, i.getIntExtra("n", 0), i.getStringExtra("title"), i.getStringExtra("when"));
        } else {
            schedule(cx);
        }
    }

    static void channel(Context cx, String id, String name, int importance) {
        NotificationManager m = cx.getSystemService(NotificationManager.class);
        if (m != null && m.getNotificationChannel(id) == null) {
            m.createNotificationChannel(new NotificationChannel(id, name, importance));
        }
    }

    private static void show(Context cx, int n, String title, String when) {
        channel(cx, CHANNEL, "Reminders", NotificationManager.IMPORTANCE_HIGH);
        Intent open = cx.getPackageManager().getLaunchIntentForPackage(cx.getPackageName());
        PendingIntent tap = PendingIntent.getActivity(cx, 0, open, PendingIntent.FLAG_IMMUTABLE);
        Notification hidden = new Notification.Builder(cx, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                .setContentTitle("Cleis")
                .setContentText("Reminder")
                .build();
        Notification note = new Notification.Builder(cx, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
                .setContentTitle(title)
                .setContentText(when)
                .setContentIntent(tap)
                .setAutoCancel(true)
                .setVisibility(Notification.VISIBILITY_PRIVATE)
                .setPublicVersion(hidden)
                .build();
        NotificationManager m = cx.getSystemService(NotificationManager.class);
        if (m != null) m.notify("reminder", n, note);
    }

    private static PendingIntent fire(Context cx, int n, String title, String when) {
        Intent i = new Intent(cx, Reminders.class).setAction(FIRE)
                .putExtra("n", n).putExtra("title", title).putExtra("when", when);
        return PendingIntent.getBroadcast(cx, n, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /** The alarms of the kept reminders (the previous ones taken back first). */
    static void schedule(Context cx) {
        AlarmManager a = cx.getSystemService(AlarmManager.class);
        if (a == null) return;
        SharedPreferences sp = cx.getSharedPreferences("cleis-alarms", Context.MODE_PRIVATE);
        int before = sp.getInt("count", 0);
        for (int n = 0; n < before; n++) {
            a.cancel(fire(cx, n, "", ""));
        }
        JSONArray list = Store.read(cx).optJSONArray("reminders");
        int count = 0;
        long now = System.currentTimeMillis();
        boolean exact = Build.VERSION.SDK_INT < 31 || a.canScheduleExactAlarms();
        if (list != null) {
            for (int k = 0; k < list.length() && count < 200; k++) {
                JSONObject r = list.optJSONObject(k);
                if (r == null) continue;
                long at = r.optLong("at");
                if (at <= now) continue;
                PendingIntent p = fire(cx, count++, r.optString("title"), r.optString("when"));
                if (exact) {
                    a.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, p);
                } else {
                    a.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, p);
                }
            }
        }
        sp.edit().putInt("count", count).apply();
    }
}
