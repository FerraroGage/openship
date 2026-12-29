package io.github.ferrarogage.openship;

import android.annotation.SuppressLint;
import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioRecord;
import android.media.AudioTrack;
import android.media.MediaRecorder;
import android.media.audiofx.AcousticEchoCanceler;
import android.net.wifi.WifiManager;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URL;

/**
 * The phone as the PC's microphone and speaker. Every tenth of a second it sends what it heard, and the answer is what
 * has to come out of it. Only the linked PC gets the sound, nothing is kept, and it ends when the app is left.
 */
final class Talk extends Thread {
    interface Told {
        /** How loud it is, 0 to 1. */
        void level(float loud);

        /** It ended by itself. The words are for the person, or empty. */
        void ended(String why);
    }

    private static final int IN = 16000, OUT = 24000, PART = IN / 10 * 2;
    private final Context at;
    private final String url, who;
    private final Told told;
    private volatile boolean off;

    /** `root` is where the PC's pages are, with its key. */
    Talk(Context at, String root, String who, Told told) {
        super("talk");
        this.at = at.getApplicationContext();
        this.url = root + "app/voice";
        this.who = who;
        this.told = told;
    }

    void end() {
        off = true;
        interrupt();
    }

    @Override
    public void run() {
        android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_AUDIO);
        String why = "";
        AudioRecord mic = null;
        AudioTrack speaker = null;
        AcousticEchoCanceler echo = null;
        WifiManager.WifiLock wifi = null;
        try {
            wifi = awake();
            mic = microphone();
            if (AcousticEchoCanceler.isAvailable()) {
                echo = AcousticEchoCanceler.create(mic.getAudioSessionId());
                if (echo != null) echo.setEnabled(true);
            }
            speaker = speaker();
            mic.startRecording();
            if (mic.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) throw new IOException("Another app is using the microphone.");
            speaker.play();
            why = go(mic, speaker);
        } catch (Exception e) {
            why = e instanceof IOException && e.getMessage() != null ? e.getMessage() : "The microphone couldn't be opened.";
        } finally {
            if (echo != null) echo.release();
            if (mic != null) mic.release();
            if (speaker != null) speaker.release();
            if (wifi != null && wifi.isHeld()) wifi.release();
        }
        if (!off) told.ended(why);
    }

    /** Until it is over. Gives back why. */
    private String go(AudioRecord mic, AudioTrack speaker) throws IOException {
        // What couldn't be sent waits here, up to five seconds of it.
        ByteArrayOutputStream wait = new ByteArrayOutputStream();
        byte[] b = new byte[IN * 2];
        long good = System.currentTimeMillis();
        int refused = 0;
        while (!off) {
            int n = mic.read(b, 0, PART);
            if (n < 0) return "The microphone stopped working.";
            wait.write(b, 0, n);
            int more = mic.read(b, n, b.length - n, AudioRecord.READ_NON_BLOCKING);
            if (more > 0) wait.write(b, n, more);
            told.level(loud(b, n));
            if (wait.size() > IN * 2 * 5) wait.reset();
            try {
                byte[] play = send(wait.toByteArray());
                if (play == null) {
                    // The voice on the PC may just be starting again.
                    if (++refused > 8) return "The voice was turned off on the PC.";
                    continue;
                }
                refused = 0;
                good = System.currentTimeMillis();
                wait.reset();
                speaker.write(play, 0, play.length, AudioTrack.WRITE_NON_BLOCKING);
            } catch (IOException e) {
                if (System.currentTimeMillis() - good > 8000) return "The PC can't be reached. Check the Wi-Fi.";
            }
        }
        return "";
    }

    private byte[] send(byte[] heard) throws IOException {
        HttpURLConnection h = (HttpURLConnection) new URL(url).openConnection(Proxy.NO_PROXY);
        h.setConnectTimeout(2000);
        h.setReadTimeout(2000);
        h.setInstanceFollowRedirects(false);
        h.setDoOutput(true);
        h.setRequestProperty("Content-Type", "application/octet-stream");
        h.setRequestProperty("X-Phone", who);
        h.setFixedLengthStreamingMode(heard.length);
        OutputStream out = h.getOutputStream();
        out.write(heard);
        out.close();
        int code = h.getResponseCode();
        InputStream in = code == 200 ? h.getInputStream() : h.getErrorStream();
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        if (in != null) {
            // Read to its end, so that the same line is used for the next one.
            byte[] b = new byte[8192];
            for (int n; (n = in.read(b)) > 0; ) all.write(b, 0, n);
            in.close();
        }
        if (code != 200 && code != 410 && code != 404) throw new IOException("answer " + code);
        return code == 200 ? all.toByteArray() : null;
    }

    private static float loud(byte[] b, int n) {
        int top = 0;
        for (int k = 0; k + 1 < n; k += 2) top = Math.max(top, Math.abs((b[k] & 255) | b[k + 1] << 8));
        return top / 32768f;
    }

    /** The one for calls takes its own voice out again, as far as the phone can do that. */
    @SuppressLint("MissingPermission")
    private static AudioRecord microphone() throws IOException {
        int room = Math.max(IN * 2 * 3, AudioRecord.getMinBufferSize(IN, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT));
        for (int from : new int[]{MediaRecorder.AudioSource.VOICE_COMMUNICATION, MediaRecorder.AudioSource.VOICE_RECOGNITION, MediaRecorder.AudioSource.MIC}) {
            AudioRecord r = new AudioRecord(from, IN, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, room);
            if (r.getState() == AudioRecord.STATE_INITIALIZED) return r;
            r.release();
        }
        throw new IOException("The microphone couldn't be opened.");
    }

    private static AudioTrack speaker() {
        return new AudioTrack.Builder()
                .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
                .setAudioFormat(new AudioFormat.Builder().setSampleRate(OUT).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
                .setBufferSizeInBytes(OUT * 2 * 3).setTransferMode(AudioTrack.MODE_STREAM).setSessionId(AudioManager.AUDIO_SESSION_ID_GENERATE).build();
    }

    /** Without this some phones let the Wi-Fi nap between two parts. */
    private WifiManager.WifiLock awake() {
        try {
            WifiManager w = (WifiManager) at.getSystemService(Context.WIFI_SERVICE);
            WifiManager.WifiLock l = w.createWifiLock(android.os.Build.VERSION.SDK_INT >= 29 ? WifiManager.WIFI_MODE_FULL_LOW_LATENCY : WifiManager.WIFI_MODE_FULL_HIGH_PERF, "openship:talk");
            l.setReferenceCounted(false);
            l.acquire();
            return l;
        } catch (RuntimeException e) {
            return null;
        }
    }
}
