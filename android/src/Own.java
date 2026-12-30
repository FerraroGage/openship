package io.github.ferrarogage.openship;

import android.content.Context;
import android.content.Intent;
import android.media.AudioAttributes;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import java.util.ArrayList;
import java.util.Locale;

/**
 * The phone's own voice and ears, for a shop that has no PC. Reading aloud and listening are the phone's own
 * services here. With a PC linked, Talk does this, and the PC listens. Everything runs on the main thread.
 */
final class Own implements RecognitionListener {
    interface Told {
        /** What was heard, the likeliest first. Empty when it was nothing. */
        void heard(ArrayList<String> words);

        void level(float loud);

        /** What it had to read out is over. */
        void said();

        /** It can't go on, and why. */
        void stuck(String why);
    }

    private final Context at;
    private final Told told;
    private final Handler main = new Handler(Looper.getMainLooper());
    private SpeechRecognizer ears;
    private TextToSpeech mouth;
    private boolean ready;
    private String waiting;
    private float speed = 1;
    private int odd;
    /** Which speech service is in use: 0 for the one on the phone itself, 1 for the usual one, preferably without the internet, 2 for the usual one in any way it likes. */
    private int way;
    /** Whether it has worked yet. Until then, one that fails makes room for the next. */
    private boolean proven;
    /** Which sentence is being read out, so that the end of an earlier one doesn't count. */
    private volatile int now;

    Own(Context at, Told told) {
        this.at = at;
        this.told = told;
    }

    void say(String text, float speed) {
        hush();
        this.speed = speed;
        if (mouth == null) {
            waiting = text;
            mouth = new TextToSpeech(at, new TextToSpeech.OnInitListener() {
                @Override
                public void onInit(int how) {
                    if (mouth == null) return;
                    if (how != TextToSpeech.SUCCESS) {
                        // Without a voice the words are still on the screen.
                        mouth = null;
                        told.said();
                        return;
                    }
                    ready = true;
                    mouth.setLanguage(Locale.US);
                    mouth.setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build());
                    mouth.setOnUtteranceProgressListener(new UtteranceProgressListener() {
                        @Override
                        public void onStart(String id) {
                        }

                        @Override
                        public void onDone(String id) {
                            over(id);
                        }

                        @Override
                        public void onError(String id) {
                            over(id);
                        }
                    });
                    if (waiting != null) say(waiting, Own.this.speed);
                }
            });
            return;
        }
        if (!ready) {
            waiting = text;
            return;
        }
        mouth.setSpeechRate(speed);
        if (mouth.speak(text, TextToSpeech.QUEUE_FLUSH, null, "" + now) != TextToSpeech.SUCCESS) told.said();
    }

    private void over(final String id) {
        main.post(new Runnable() {
            @Override
            public void run() {
                if (id.equals("" + now)) told.said();
            }
        });
    }

    /** Listens for one sentence. */
    void hear() {
        if (ears == null) {
            // One that works on the phone itself comes first, so that nothing has to leave it.
            if (way == 0 && Build.VERSION.SDK_INT >= 31 && SpeechRecognizer.isOnDeviceRecognitionAvailable(at)) ears = SpeechRecognizer.createOnDeviceSpeechRecognizer(at);
            else if (SpeechRecognizer.isRecognitionAvailable(at)) {
                way = Math.max(way, 1);
                ears = SpeechRecognizer.createSpeechRecognizer(at);
            } else {
                told.stuck("This phone has no speech service to listen with. You can press the buttons, or link your PC, which listens by itself.");
                return;
            }
            ears.setRecognitionListener(this);
        }
        ears.startListening(new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE, "en-US").putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 5).putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, way < 2)
                .putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, at.getPackageName()));
    }

    /** Stops listening and talking, for now. */
    void hush() {
        now++;
        waiting = null;
        if (ears != null) ears.cancel();
        if (mouth != null && ready) mouth.stop();
    }

    void close() {
        if (ears != null) ears.destroy();
        if (mouth != null) mouth.shutdown();
        ears = null;
        mouth = null;
        ready = false;
    }

    @Override
    public void onResults(Bundle b) {
        odd = 0;
        proven = true;
        ArrayList<String> all = b.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
        told.heard(all == null ? new ArrayList<String>() : all);
    }

    @Override
    public void onError(int e) {
        if (e == SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS) {
            told.stuck("Without the microphone the phone can't hear you.");
            return;
        }
        // Nobody spoke, or it wasn't clear. That happens all the time.
        boolean usual = e == SpeechRecognizer.ERROR_NO_MATCH || e == SpeechRecognizer.ERROR_SPEECH_TIMEOUT;
        if (usual) proven = true;
        else android.util.Log.i("OpenShip", "The speech service says " + e + ", way " + way);
        if (!usual && !proven && way < 2 && ++odd > 1) {
            // Such as one on the phone that lacks English.
            odd = 0;
            way++;
            ears.destroy();
            ears = null;
        } else if (!usual && ++odd > 4) {
            odd = 0;
            told.stuck(e == SpeechRecognizer.ERROR_NETWORK || e == SpeechRecognizer.ERROR_NETWORK_TIMEOUT ? "This phone's speech service needs the internet." : "This phone's speech service isn't answering. Try again in a moment.");
            return;
        }
        main.postDelayed(new Runnable() {
            @Override
            public void run() {
                told.heard(new ArrayList<String>());
            }
        }, usual ? 50 : 700);
    }

    @Override
    public void onRmsChanged(float db) {
        told.level(Math.max(0, Math.min(1, (db + 2) / 24)));
    }

    @Override
    public void onReadyForSpeech(Bundle b) {
    }

    @Override
    public void onBeginningOfSpeech() {
    }

    @Override
    public void onBufferReceived(byte[] b) {
    }

    @Override
    public void onEndOfSpeech() {
    }

    @Override
    public void onPartialResults(Bundle b) {
    }

    @Override
    public void onEvent(int kind, Bundle b) {
    }
}
