package io.github.ferrarogage.openship;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONArray;
import org.json.JSONObject;

/** Finds new versions on GitHub, checks them and hands them to Android to install. */
final class Updates {
    private static final Pattern TAG = Pattern.compile("android-(\\d{1,6})");
    private static final int MOST = 60 << 20;
    static volatile String says = "";
    static volatile File ready;
    /** Which version is ready. */
    static volatile String number = "";
    private static volatile boolean busy;
    static Runnable changed;

    static void says(String s) {
        says = s;
        Runnable r = changed;
        if (r != null) r.run();
    }

    static int version(Context c) {
        try {
            return (int) c.getPackageManager().getPackageInfo(c.getPackageName(), 0).getLongVersionCode();
        } catch (Exception e) {
            return 0;
        }
    }

    static void look(final Context c) {
        if (busy || ready != null) return;
        busy = true;
        says("Looking for a new version.");
        new Thread(new Runnable() {
            @Override
            public void run() {
                String s;
                try {
                    s = find(c);
                } catch (Exception e) {
                    s = e instanceof Told ? e.getMessage() : "Couldn't reach GitHub. Check your connection.";
                }
                busy = false;
                says(s);
            }
        }).start();
    }

    private static final class Told extends IOException {
        Told(String s) {
            super(s);
        }
    }

    private static String find(Context c) throws Exception {
        String key = key(c);
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        get(c.getString(R.string.api) + "/repos/" + c.getString(R.string.repo) + "/releases?per_page=30", key, "application/vnd.github+json", text, 8 << 20);
        JSONArray all = new JSONArray(text.toString("UTF-8"));
        int best = version(c);
        JSONObject file = null;
        for (int i = 0; i < all.length(); i++) {
            JSONObject r = all.getJSONObject(i);
            Matcher m = TAG.matcher(r.optString("tag_name"));
            if (r.optBoolean("draft") || !m.matches() || Integer.parseInt(m.group(1)) <= best) continue;
            JSONArray files = r.getJSONArray("assets");
            for (int k = 0; k < files.length(); k++) {
                if (!files.getJSONObject(k).getString("name").endsWith(".apk")) continue;
                best = Integer.parseInt(m.group(1));
                file = files.getJSONObject(k);
            }
        }
        if (file == null) return "This is the newest version.";
        File to = new File(c.getCacheDir(), "new.apk");
        FileOutputStream out = new FileOutputStream(to);
        try {
            get(file.getString("url"), key, "application/octet-stream", out, MOST);
        } finally {
            out.close();
        }
        MessageDigest sum = MessageDigest.getInstance("SHA-256");
        FileInputStream in = new FileInputStream(to);
        try {
            byte[] b = new byte[65536];
            for (int n; (n = in.read(b)) > 0; ) sum.update(b, 0, n);
        } finally {
            in.close();
        }
        StringBuilder hex = new StringBuilder("sha256:");
        for (byte b : sum.digest()) hex.append(String.format("%02x", b));
        if (!hex.toString().equals(file.optString("digest"))) {
            to.delete();
            throw new Told("The new version didn't download right. Try again.");
        }
        number = "" + best;
        ready = to;
        return "Version " + best + " is ready. It goes in when you leave the app.";
    }

    /** The key only goes to GitHub itself, never to the address that GitHub sends downloads from. */
    private static void get(String address, String key, String kind, OutputStream out, int most) throws IOException {
        URL u = new URL(address);
        for (int hop = 0; hop < 5; hop++) {
            HttpURLConnection h = (HttpURLConnection) u.openConnection();
            h.setInstanceFollowRedirects(false);
            h.setConnectTimeout(15000);
            h.setReadTimeout(30000);
            h.setRequestProperty("Accept", kind);
            h.setRequestProperty("User-Agent", "OpenShip");
            if (key != null && u.toString().startsWith(address)) h.setRequestProperty("Authorization", "Bearer " + key);
            try {
                int code = h.getResponseCode();
                if (code >= 300 && code < 400) {
                    URL next = new URL(u, h.getHeaderField("Location"));
                    if (!next.getProtocol().equals(u.getProtocol())) throw new IOException("bad address");
                    u = next;
                    continue;
                }
                if (code == 401) throw new Told("GitHub didn't accept the key. Make a new one.");
                if (code == 403 || code == 404) throw new Told(key == null ? "Add a GitHub key below to get updates." : "The key can't see the project. Check what it has access to.");
                if (code != 200) throw new IOException("answer " + code);
                InputStream in = h.getInputStream();
                byte[] b = new byte[65536];
                int all = 0;
                for (int n; (n = in.read(b)) > 0; ) {
                    if ((all += n) > most) throw new IOException("too big");
                    out.write(b, 0, n);
                }
                return;
            } finally {
                h.disconnect();
            }
        }
        throw new IOException("sent around too often");
    }

    static void install(Context c) {
        File f = ready;
        if (f == null) return;
        try {
            PackageInstaller all = c.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            p.setAppPackageName(c.getPackageName());
            if (Build.VERSION.SDK_INT >= 31) p.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
            int id = all.createSession(p);
            PackageInstaller.Session s = all.openSession(id);
            try {
                OutputStream out = s.openWrite("app", 0, f.length());
                FileInputStream in = new FileInputStream(f);
                try {
                    byte[] b = new byte[65536];
                    for (int n; (n = in.read(b)) > 0; ) out.write(b, 0, n);
                    s.fsync(out);
                } finally {
                    in.close();
                    out.close();
                }
                int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
                s.commit(PendingIntent.getBroadcast(c, id, new Intent(c, Installed.class), flags).getIntentSender());
            } finally {
                s.close();
            }
        } catch (Exception e) {
            says("The new version didn't go in. Press Update now to try again.");
        }
    }

    // The GitHub key, locked with a key that never leaves the phone's own key store.

    private static SecretKey lock() throws Exception {
        KeyStore k = KeyStore.getInstance("AndroidKeyStore");
        k.load(null);
        if (!k.containsAlias("github")) {
            KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            g.init(new KeyGenParameterSpec.Builder("github", KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
            g.generateKey();
        }
        return (SecretKey) k.getKey("github", null);
    }

    static void keep(Context c, String key) {
        try {
            Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
            x.init(Cipher.ENCRYPT_MODE, lock());
            byte[] iv = x.getIV(), body = x.doFinal(key.trim().getBytes("UTF-8")), all = Arrays.copyOf(iv, iv.length + body.length);
            System.arraycopy(body, 0, all, iv.length, body.length);
            c.getSharedPreferences("app", 0).edit().putString("github", Base64.encodeToString(all, Base64.NO_WRAP)).apply();
        } catch (Exception e) {
            says("The phone couldn't save the key.");
        }
    }

    static String key(Context c) {
        String s = c.getSharedPreferences("app", 0).getString("github", null);
        if (s == null) return null;
        try {
            byte[] all = Base64.decode(s, Base64.NO_WRAP);
            Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
            x.init(Cipher.DECRYPT_MODE, lock(), new GCMParameterSpec(128, all, 0, 12));
            return new String(x.doFinal(all, 12, all.length - 12), "UTF-8");
        } catch (Exception e) {
            return null;
        }
    }
}
