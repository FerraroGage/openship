package io.github.ferrarogage.openship;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Build;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONObject;

/** Finds new versions on GitHub, checks them and hands them to Android to install. */
final class Updates {
    private static final Pattern TAG = Pattern.compile("v(\\d{1,3})\\.(\\d{1,2})\\.(\\d{1,2})");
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

    /** The name of the version that runs, such as 0.5.0. It is the same as on the PC. */
    static String name(Context c) {
        try {
            return c.getPackageManager().getPackageInfo(c.getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "";
        }
    }

    /** 0.5.0 counts as 500. build.sh does the same sum. */
    private static int counts(Matcher m) {
        return Integer.parseInt(m.group(1)) * 10000 + Integer.parseInt(m.group(2)) * 100 + Integer.parseInt(m.group(3));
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
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        get(c.getString(R.string.api) + "/repos/" + c.getString(R.string.repo) + "/releases?per_page=30", "application/vnd.github+json", text, 8 << 20);
        JSONArray all = new JSONArray(text.toString("UTF-8"));
        int best = version(c);
        String name = "";
        JSONObject file = null;
        for (int i = 0; i < all.length(); i++) {
            JSONObject r = all.getJSONObject(i);
            Matcher m = TAG.matcher(r.optString("tag_name"));
            if (r.optBoolean("draft") || r.optBoolean("prerelease") || !m.matches() || counts(m) <= best) continue;
            JSONArray files = r.getJSONArray("assets");
            for (int k = 0; k < files.length(); k++) {
                if (!files.getJSONObject(k).getString("name").equals("OpenShip.apk")) continue;
                best = counts(m);
                name = r.getString("tag_name").substring(1);
                file = files.getJSONObject(k);
            }
        }
        if (file == null) return "This is the newest version.";
        File to = new File(c.getCacheDir(), "new.apk");
        FileOutputStream out = new FileOutputStream(to);
        try {
            get(file.getString("url"), "application/octet-stream", out, MOST);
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
        number = name;
        ready = to;
        return "Version " + name + " is ready. It goes in when you leave the app.";
    }

    private static void get(String address, String kind, OutputStream out, int most) throws IOException {
        URL u = new URL(address);
        for (int hop = 0; hop < 5; hop++) {
            HttpURLConnection h = (HttpURLConnection) u.openConnection();
            h.setInstanceFollowRedirects(false);
            h.setConnectTimeout(15000);
            h.setReadTimeout(30000);
            h.setRequestProperty("Accept", kind);
            h.setRequestProperty("User-Agent", "OpenShip");
            try {
                int code = h.getResponseCode();
                if (code >= 300 && code < 400) {
                    URL next = new URL(u, h.getHeaderField("Location"));
                    if (!next.getProtocol().equals(u.getProtocol())) throw new IOException("bad address");
                    u = next;
                    continue;
                }
                if (code == 403 || code == 429) throw new Told("GitHub wants a short break. It looks again by itself.");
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
}
