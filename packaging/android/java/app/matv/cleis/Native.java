// Cleis on Android (D-295): calls into the Rust library from the screens that run without the
// app (autofill, widget): one function, JSON in and out (`cleis-mobile/src/native_calls.rs`).
// Written for Cleis.
package app.matv.cleis;

final class Native {
    static {
        System.loadLibrary("cleis_mobile");
    }

    private Native() {}

    /** A request (`{"op": …}`) answered by the Rust library. */
    static native String call(String request);
}
