package io.github.ferrarogage.openship;

import android.content.Context;
import android.net.wifi.WifiManager;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.SocketTimeoutException;
import java.net.URL;
import java.security.SecureRandom;
import java.util.LinkedHashMap;
import java.util.Map;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;
import org.json.JSONException;
import org.json.JSONObject;

/** Hears PCs with OpenShip on the same Wi-Fi, which say every other second where they are (doors.rs), and asks one to be let in. */
final class Find {
    /** A PC that was heard. The mark tells whoever has its key that it is the one they know. */
    static final class Heard {
        final String at, name, mark;
        final long when = android.os.SystemClock.elapsedRealtime();

        Heard(String at, String name, String mark) {
            this.at = at;
            this.name = name;
            this.mark = mark;
        }
    }

    interface Told {
        /** The PCs that are there now. */
        void near(Heard[] all);
    }

    private static final int PORT = 8718;
    private final Context c;
    private final Told told;
    private volatile DatagramSocket ear;

    Find(Context c, Told told) {
        this.c = c;
        this.told = told;
    }

    synchronized void on() {
        if (ear != null) return;
        final DatagramSocket s;
        try {
            s = new DatagramSocket(null);
            s.setReuseAddress(true);
            s.bind(new InetSocketAddress(PORT));
            s.setSoTimeout(2000);
        } catch (IOException e) {
            // Without it there is still the code.
            return;
        }
        ear = s;
        new Thread(new Runnable() {
            @Override
            public void run() {
                listen(s);
            }
        }).start();
    }

    synchronized void off() {
        DatagramSocket s = ear;
        ear = null;
        if (s != null) s.close();
    }

    private void listen(DatagramSocket s) {
        // Many phones keep what is said to everybody away from apps that don't hold this.
        WifiManager.MulticastLock lock = null;
        try {
            lock = ((WifiManager) c.getSystemService(Context.WIFI_SERVICE)).createMulticastLock("openship:find");
            lock.setReferenceCounted(false);
            lock.acquire();
        } catch (RuntimeException e) {
            lock = null;
        }
        Map<String, Heard> all = new LinkedHashMap<>();
        byte[] b = new byte[1000];
        try {
            while (ear == s) {
                int had = all.size();
                String was = had == 0 ? "" : all.keySet().toString();
                try {
                    DatagramPacket p = new DatagramPacket(b, b.length);
                    s.receive(p);
                    Heard h = read(new String(b, 0, p.getLength(), "UTF-8"), p.getAddress().getHostAddress());
                    if (h != null && (all.containsKey(h.at) || all.size() < 8)) all.put(h.at, h);
                } catch (SocketTimeoutException e) {
                    // Nobody said anything.
                }
                long now = android.os.SystemClock.elapsedRealtime();
                for (java.util.Iterator<Heard> i = all.values().iterator(); i.hasNext(); ) if (now - i.next().when > 9000) i.remove();
                if (!was.equals(all.isEmpty() ? "" : all.keySet().toString())) told.near(all.values().toArray(new Heard[0]));
            }
        } catch (IOException e) {
            // It was turned off.
        } finally {
            if (lock != null) lock.release();
        }
    }

    /** Only a PC that speaks for itself counts, not one that gives somebody else's address. */
    static Heard read(String text, String from) {
        try {
            JSONObject o = new JSONObject(text);
            String at = Pc.place(o.optString("at"));
            if (o.optInt("openship") != 1 || at == null || !at.startsWith(from + ":")) return null;
            String name = o.optString("name").replaceAll("[^\\p{L}\\p{N} ._()'-]", "").trim();
            return new Heard(at, name.isEmpty() ? "PC" : name.length() > 40 ? name.substring(0, 40) : name, o.optString("mark"));
        } catch (JSONException e) {
            return null;
        }
    }

    /** The number and the text of an answer. */
    static final class Answer {
        final int code;
        final String text;

        Answer(int code, String text) {
            this.code = code;
            this.text = text;
        }

        JSONObject json() {
            try {
                return new JSONObject(text);
            } catch (JSONException e) {
                return new JSONObject();
            }
        }
    }

    static Answer ask(String url, String body) throws IOException {
        HttpURLConnection h = (HttpURLConnection) new URL(url).openConnection(Proxy.NO_PROXY);
        h.setInstanceFollowRedirects(false);
        h.setConnectTimeout(5000);
        h.setReadTimeout(5000);
        try {
            if (body != null) {
                h.setDoOutput(true);
                h.setRequestProperty("Content-Type", "application/json");
                h.getOutputStream().write(body.getBytes("UTF-8"));
            }
            int code = h.getResponseCode();
            InputStream in = code < 400 ? h.getInputStream() : h.getErrorStream();
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] b = new byte[2000];
            for (int n; in != null && all.size() < 20000 && (n = in.read(b)) > 0; ) all.write(b, 0, n);
            return new Answer(code, all.toString("UTF-8"));
        } finally {
            h.disconnect();
        }
    }

    private static String hex(byte[] b) {
        StringBuilder s = new StringBuilder();
        for (byte x : b) s.append(String.format("%02x", x & 255));
        return s.toString();
    }

    static String proof(String key, String what) {
        try {
            Mac m = Mac.getInstance("HmacSHA256");
            m.init(new SecretKeySpec(key.getBytes("UTF-8"), "HmacSHA256"));
            return hex(m.doFinal(what.getBytes("UTF-8")));
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    /** Is the PC at that address the one with this key? The key itself isn't said until that is sure. */
    static boolean same(String at, String key) {
        byte[] b = new byte[16];
        new SecureRandom().nextBytes(b);
        String n = hex(b);
        try {
            Answer a = ask("http://" + at + "/hello/" + n, null);
            return a.code == 200 && proof(key, n + " " + at).equals(a.json().optString("proof"));
        } catch (IOException e) {
            return false;
        }
    }
}
