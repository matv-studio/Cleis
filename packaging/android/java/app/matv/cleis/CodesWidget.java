// Cleis on Android (D-295): the 2FA widget (78b). It lists the favourites that have a 2FA key
// (names only, from `Store`, "codes"); no code is shown until the phone's owner proves it is
// them: a touch opens the fingerprint (or the password) in `FillActivity`, which shows the
// current code and copies it. Written for Cleis.
package app.matv.cleis;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.view.View;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONObject;

public class CodesWidget extends AppWidgetProvider {
    private static final int[] ROWS = {R.id.code_row0, R.id.code_row1, R.id.code_row2, R.id.code_row3};

    @Override
    public void onUpdate(Context cx, AppWidgetManager m, int[] ids) {
        for (int id : ids) m.updateAppWidget(id, views(cx));
    }

    static void refresh(Context cx) {
        AppWidgetManager m = AppWidgetManager.getInstance(cx);
        int[] ids = m.getAppWidgetIds(new ComponentName(cx, CodesWidget.class));
        if (ids == null) return;
        for (int id : ids) m.updateAppWidget(id, views(cx));
    }

    private static RemoteViews views(Context cx) {
        RemoteViews v = new RemoteViews(cx.getPackageName(), R.layout.codes_widget);
        JSONArray codes = Store.read(cx).optJSONArray("codes");
        int shown = 0;
        for (int k = 0; k < ROWS.length; k++) {
            JSONObject c = codes == null ? null : codes.optJSONObject(k);
            if (c == null) {
                v.setViewVisibility(ROWS[k], View.GONE);
                continue;
            }
            shown++;
            v.setViewVisibility(ROWS[k], View.VISIBLE);
            v.setTextViewText(ROWS[k], c.optString("name"));
            Intent i = new Intent(cx, FillActivity.class)
                    .putExtra("code", c.optString("id"))
                    .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
            v.setOnClickPendingIntent(ROWS[k], PendingIntent.getActivity(cx, k, i,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        v.setViewVisibility(R.id.code_none, shown == 0 ? View.VISIBLE : View.GONE);
        return v;
    }
}
