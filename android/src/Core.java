package io.github.ferrarogage.openship;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.File;
import java.security.KeyStore;
import java.security.SecureRandom;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * The shop on this phone itself, without a PC. It is the same program as on the PC, as a library (android/core and
 * src-tauri/src/alone.rs). It shows its pages on an address that only this phone can reach, and Main opens them.
 */
final class Core {
    private static String at;

    private Core() {
    }

    /** What it gives back is the address, or the reason after an exclamation mark. */
    private static native String start(String dir, byte[] key, String version);

    /** The folder with everything in it. What the app makes for its owner lies in "out". */
    static File dir(Context c) {
        return new File(c.getFilesDir(), "shop");
    }

    /** Is there a shop here already? */
    static boolean has(Context c) {
        return new File(dir(c), "inventory.db").exists();
    }

    /** Opens the shop and gives back its address. It takes a moment, so not on the main thread. */
    static synchronized String open(Context c) throws Exception {
        if (at != null) return at;
        try {
            System.loadLibrary("openship");
        } catch (UnsatisfiedLinkError e) {
            throw new Exception("This phone's processor is too old to run the shop by itself. It still works linked to a PC.");
        }
        File d = dir(c);
        d.mkdirs();
        String said = start(d.getPath(), key(c), Updates.name(c));
        if (said == null || said.startsWith("!")) throw new Exception(said == null ? "The shop on this phone couldn't be opened." : said.substring(1));
        return at = said;
    }

    /** What the keys of the stores are encrypted with. Android's own key store guards it, so it never lies open on the phone. */
    private static byte[] key(Context c) throws Exception {
        SharedPreferences kept = c.getSharedPreferences("core", 0);
        String had = kept.getString("key", null);
        if (had != null) {
            try {
                byte[] b = Base64.decode(had, Base64.NO_WRAP);
                Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
                x.init(Cipher.DECRYPT_MODE, guard(), new GCMParameterSpec(128, b, 0, 12));
                return x.doFinal(b, 12, b.length - 12);
            } catch (Exception e) {
                // Android has lost its key, so nobody can read those of the stores any more. They are asked for again.
                new File(dir(c), "keys").delete();
            }
        }
        byte[] key = new byte[32];
        new SecureRandom().nextBytes(key);
        Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
        x.init(Cipher.ENCRYPT_MODE, guard());
        byte[] iv = x.getIV(), shut = x.doFinal(key), all = Arrays.copyOf(iv, iv.length + shut.length);
        System.arraycopy(shut, 0, all, iv.length, shut.length);
        kept.edit().putString("key", Base64.encodeToString(all, Base64.NO_WRAP)).commit();
        return key;
    }

    private static SecretKey guard() throws Exception {
        KeyStore s = KeyStore.getInstance("AndroidKeyStore");
        s.load(null);
        SecretKey k = (SecretKey) s.getKey("shop", null);
        if (k != null) return k;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        g.init(new KeyGenParameterSpec.Builder("shop", KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build());
        return g.generateKey();
    }
}
