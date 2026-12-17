// Cleis on Android (D-295): the system's keystore and fingerprint prompt, for the app and the
// screens that open without it (autofill, widget). Written for Cleis.
//
// Two keys live in the Android keystore, never leaving it:
//   "cleis-device": AES-256-GCM, no prompt; seals what must stay on this phone (the PIN's
//                   secret, the lists the autofill and caller names read).
//   "cleis-bio":    AES-256-GCM, each use behind the fingerprint (or face) prompt, forgotten by
//                   the system when a new fingerprint is added; seals the key that opens the
//                   vault ("Open with" › Fingerprint).
// Everything crosses to Rust as Base64 text.
package app.matv.cleis;

import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyPermanentlyInvalidatedException;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import java.security.KeyStore;
import java.util.Arrays;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

final class Secure {
    static final String DEVICE = "cleis-device";
    static final String BIO = "cleis-bio";

    private Secure() {}

    static String b64(byte[] b) {
        return Base64.encodeToString(b, Base64.NO_WRAP);
    }

    static byte[] unb64(String s) {
        return Base64.decode(s, Base64.NO_WRAP);
    }

    private static KeyStore store() throws Exception {
        KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
        ks.load(null);
        return ks;
    }

    /** The key under `alias`, made when missing (or always when `fresh`). */
    static SecretKey key(String alias, boolean fresh) throws Exception {
        KeyStore ks = store();
        if (fresh && ks.containsAlias(alias)) {
            ks.deleteEntry(alias);
        }
        if (ks.containsAlias(alias)) {
            return (SecretKey) ks.getKey(alias, null);
        }
        KeyGenParameterSpec.Builder spec = new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256);
        if (BIO.equals(alias)) {
            spec.setUserAuthenticationRequired(true).setInvalidatedByBiometricEnrollment(true);
            if (Build.VERSION.SDK_INT >= 30) {
                spec.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG);
            }
        }
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        g.init(spec.build());
        return g.generateKey();
    }

    static void forget(String alias) {
        try {
            KeyStore ks = store();
            if (ks.containsAlias(alias)) {
                ks.deleteEntry(alias);
            }
        } catch (Exception e) {
            // Nothing to forget.
        }
    }

    /** Sealed by the device key: the 12-byte nonce, then the sealed bytes, in Base64. */
    static String seal(String plainB64) {
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE, key(DEVICE, false));
            byte[] iv = c.getIV();
            byte[] ct = c.doFinal(unb64(plainB64));
            byte[] out = Arrays.copyOf(iv, iv.length + ct.length);
            System.arraycopy(ct, 0, out, iv.length, ct.length);
            return b64(out);
        } catch (Exception e) {
            return null;
        }
    }

    /** What `seal` sealed, in Base64 (null when it does not open). */
    static String open(String sealedB64) {
        try {
            byte[] all = unb64(sealedB64);
            if (all.length < 13) {
                return null;
            }
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE, key(DEVICE, false),
                    new GCMParameterSpec(128, Arrays.copyOfRange(all, 0, 12)));
            return b64(c.doFinal(Arrays.copyOfRange(all, 12, all.length)));
        } catch (Exception e) {
            return null;
        }
    }

    /** "ready", "none" (nothing enrolled), "absent" (no sensor or too old). */
    static String bioState(Context cx) {
        if (Build.VERSION.SDK_INT >= 30) {
            BiometricManager m = cx.getSystemService(BiometricManager.class);
            if (m == null) {
                return "absent";
            }
            int r = m.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG);
            if (r == BiometricManager.BIOMETRIC_SUCCESS) {
                return "ready";
            }
            return r == BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED ? "none" : "absent";
        }
        if (Build.VERSION.SDK_INT >= 29) {
            BiometricManager m = cx.getSystemService(BiometricManager.class);
            if (m == null) {
                return "absent";
            }
            int r = m.canAuthenticate();
            if (r == BiometricManager.BIOMETRIC_SUCCESS) {
                return "ready";
            }
            return r == BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED ? "none" : "absent";
        }
        PackageManager pm = cx.getPackageManager();
        if (!pm.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)) {
            return "absent";
        }
        @SuppressWarnings("deprecation")
        android.hardware.fingerprint.FingerprintManager fm =
                cx.getSystemService(android.hardware.fingerprint.FingerprintManager.class);
        @SuppressWarnings("deprecation")
        boolean enrolled = fm != null && fm.hasEnrolledFingerprints();
        return enrolled ? "ready" : "none";
    }

    interface Done {
        void answer(String result);
    }

    private interface Step {
        String run(Cipher c) throws Exception;
    }

    /**
     * The prompt, then `step` on the unlocked cipher. Answers "ok:…", "cancel:" (the person
     * cancelled), "gone:" (the key was forgotten: a fingerprint added) or "err:<message>".
     * Called on the main thread.
     */
    private static void prompt(Activity a, String title, String cancel, Cipher c, Step step, Done done) {
        BiometricPrompt p = new BiometricPrompt.Builder(a)
                .setTitle(title)
                .setNegativeButton(cancel, a.getMainExecutor(), (d, w) -> done.answer("cancel:"))
                .build();
        p.authenticate(new BiometricPrompt.CryptoObject(c), new CancellationSignal(), a.getMainExecutor(),
                new BiometricPrompt.AuthenticationCallback() {
                    @Override
                    public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) {
                        try {
                            done.answer("ok:" + step.run(r.getCryptoObject().getCipher()));
                        } catch (Exception e) {
                            done.answer("err:" + e.getMessage());
                        }
                    }

                    @Override
                    public void onAuthenticationError(int code, CharSequence msg) {
                        boolean cancelled = code == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED
                                || code == BiometricPrompt.BIOMETRIC_ERROR_CANCELED
                                || code == BiometricPrompt.BIOMETRIC_ERROR_NEGATIVE_BUTTON;
                        done.answer(cancelled ? "cancel:" : "err:" + msg);
                    }
                });
    }

    /** Seals `plainB64` behind the fingerprint (a new key): "ok:<nonce>:<sealed>". */
    static void bioSeal(Activity a, String title, String cancel, String plainB64, Done done) {
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.ENCRYPT_MODE, key(BIO, true));
            prompt(a, title, cancel, c, ci -> {
                byte[] ct = ci.doFinal(unb64(plainB64));
                return b64(ci.getIV()) + ":" + b64(ct);
            }, done);
        } catch (Exception e) {
            done.answer("err:" + e.getMessage());
        }
    }

    /** Opens what `bioSeal` sealed: "ok:<plain>". */
    static void bioOpen(Activity a, String title, String cancel, String ivB64, String sealedB64, Done done) {
        try {
            Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
            c.init(Cipher.DECRYPT_MODE, key(BIO, false), new GCMParameterSpec(128, unb64(ivB64)));
            prompt(a, title, cancel, c, ci -> b64(ci.doFinal(unb64(sealedB64))), done);
        } catch (KeyPermanentlyInvalidatedException e) {
            forget(BIO);
            done.answer("gone:");
        } catch (Exception e) {
            done.answer("err:" + e.getMessage());
        }
    }
}
