// Cleis on Android (D-295): what the screens without the app read, kept sealed by the device
// key (`Secure.seal`) in the app's own storage: the names of the 2FA favourites for the widget
// (no keys), the phone numbers and names of the contacts for the caller names, the coming
// reminders (title and time). Written by the app at each unlock and sync; erased by "Forget
// this phone". Written for Cleis.
package app.matv.cleis;

import android.content.Context;
import android.util.Base64;

import org.json.JSONObject;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

final class Store {
    private Store() {}

    private static File file(Context cx) {
        return new File(cx.getFilesDir(), "kept.sealed");
    }

    static void write(Context cx, JSONObject o) throws Exception {
        String plain = Base64.encodeToString(o.toString().getBytes(StandardCharsets.UTF_8), Base64.NO_WRAP);
        String sealed = Secure.seal(plain);
        if (sealed == null) throw new Exception("not sealed");
        File tmp = new File(cx.getFilesDir(), "kept.sealed.tmp");
        Files.write(tmp.toPath(), sealed.getBytes(StandardCharsets.US_ASCII));
        if (!tmp.renameTo(file(cx))) throw new Exception("not kept");
    }

    /** The lists, or an empty object. */
    static JSONObject read(Context cx) {
        try {
            File f = file(cx);
            if (!f.exists()) return new JSONObject();
            String sealed = new String(Files.readAllBytes(f.toPath()), StandardCharsets.US_ASCII);
            String plain = Secure.open(sealed);
            if (plain == null) return new JSONObject();
            return new JSONObject(new String(Base64.decode(plain, Base64.NO_WRAP), StandardCharsets.UTF_8));
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    static void erase(Context cx) {
        file(cx).delete();
    }

    /** The vault beside which the app keeps its files (`android_main`). */
    static File vault(Context cx) {
        return new File(cx.getFilesDir(), "vault.cleis");
    }

    /** The fingerprint's sealed key (`<vault>.bio`, written by the app), or null. */
    static JSONObject bio(Context cx) {
        try {
            File f = new File(cx.getFilesDir(), "vault.cleis.bio");
            if (!f.exists()) return null;
            return new JSONObject(new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8));
        } catch (Exception e) {
            return null;
        }
    }
}
