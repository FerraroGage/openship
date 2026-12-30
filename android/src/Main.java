package io.github.ferrarogage.openship;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import java.io.ByteArrayInputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import org.json.JSONObject;

/** Shows OpenShip from the PC, and lends it the microphone and the speaker. Without a PC there is a made-up shop to look around in. */
public class Main extends Activity {
    private static final String OWN = "file:///android_asset/";
    /** The stores' own icons, for the made-up shop. */
    private static final java.util.List<String> ICONS = java.util.Arrays.asList("https://www.shopify.com/apple-touch-icon.png", "https://www.ebay.com/apple-touch-icon.png", "https://www.walmart.com/apple-touch-icon.png", "https://www.amazon.com/favicon.ico", "https://www.wix.com/favicon.ico", "https://www.godaddy.com/favicon.ico", "https://woocommerce.com/favicon.ico", "https://www.squarespace.com/favicon.ico");
    static volatile boolean open;
    private WebView web;
    /** Where the PC's pages are while they are on the screen, or null while the app shows its own. */
    private volatile String root;
    /** How it stands with the PC: "", trying, lost or off. */
    private volatile String link = "";
    private volatile boolean asking;
    private Talk talk;
    /** The phone's own voice and ears, only for the made-up shop. */
    private Own voice;
    /** The camera behind the pages, while a page asks for it. */
    private Eye eye;
    /** What the camera is for: 0 nothing, 1 the PC's code, 2 bar codes. */
    private int sees;
    private static final int MIC = 1, CAMERA = 3;
    /** The new version that was already told about, so that it is said once. */
    private String told = "";
    private final android.os.Handler clock = new android.os.Handler(android.os.Looper.getMainLooper());
    private final Runnable hourly = new Runnable() {
        @Override
        public void run() {
            Updates.look(getApplicationContext());
            clock.postDelayed(this, 60 * 60 * 1000L);
        }
    };

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setUserAgentString(s.getUserAgentString() + " OpenShipApp/" + Updates.name(this));
        web.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                String to = r.getUrl().toString();
                if (mine(to)) return false;
                if (to.startsWith("https://github.com/") && root == null) {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, r.getUrl()));
                    } catch (ActivityNotFoundException e) {
                        Updates.says("There is no browser to open GitHub in.");
                    }
                }
                return true;
            }

            /** Another page, or the same one again, knows nothing of the microphone. */
            @Override
            public void onPageStarted(WebView v, String url, android.graphics.Bitmap icon) {
                Main.this.hush();
                look(0);
            }

            /** Nothing but the linked PC is ever asked for anything, whatever a page says. Only the made-up shop may get the stores' icons. */
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
                String to = r.getUrl().toString();
                if (mine(to) || to.startsWith("data:") || root == null && ICONS.contains(to)) return null;
                return new WebResourceResponse("text/plain", "utf-8", 403, "No", null, new ByteArrayInputStream(new byte[0]));
            }

            @Override
            public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
                if (r.isForMainFrame() && root != null) stopped("lost");
            }

            @Override
            public void onReceivedHttpError(WebView v, WebResourceRequest r, WebResourceResponse a) {
                if (r.isForMainFrame() && root != null) stopped(a.getStatusCode() == 404 ? "off" : "lost");
            }
        });
        web.addJavascriptInterface(new Phone(), "Phone");
        eye = new Eye(this, new Eye.Told() {
            @Override
            public void state(boolean lamp, boolean zooms, String why) {
                seen(lamp, zooms, why);
            }

            @Override
            public void code(String text) {
                Main.this.code(text);
            }
        });
        FrameLayout all = new FrameLayout(this);
        all.addView(eye.view);
        all.addView(web);
        setContentView(all);
        Updates.changed = new Runnable() {
            @Override
            public void run() {
                tell();
                news();
            }
        };
        if (saved() == null) web.loadUrl(OWN + "connect.html");
        else look(true);
        if (b == null) from(getIntent());
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        from(i);
    }

    private boolean mine(String to) {
        String r = root;
        return to.startsWith(OWN) || r != null && to.startsWith(r);
    }

    private String saved() {
        return Pc.clean(getSharedPreferences("app", 0).getString("pc", null));
    }

    private void keep(String pc) {
        if (pc == null) getSharedPreferences("app", 0).edit().remove("pc").apply();
        else getSharedPreferences("app", 0).edit().putString("pc", pc).apply();
    }

    /** A link from the PC's code. Anyone can make such a link, so a new one is asked about first. */
    private void from(Intent i) {
        Uri u = i == null ? null : i.getData();
        if (u == null) return;
        final String pc = Pc.clean(u.toString());
        if (pc == null) {
            new AlertDialog.Builder(this).setMessage("That isn't an address from OpenShip on your own network.").setPositiveButton("OK", null).show();
        } else if (pc.equals(saved())) {
            if (root == null) look(true);
        } else {
            new AlertDialog.Builder(this).setTitle("Connect to " + Pc.name(pc) + "?").setMessage("The app then shows OpenShip from that computer. Only do this with your own.")
                    .setNegativeButton("Cancel", null).setPositiveButton("Connect", new DialogInterface.OnClickListener() {
                        @Override
                        public void onClick(DialogInterface d, int which) {
                            keep(pc);
                            look(true);
                        }
                    }).show();
        }
    }

    /** Asks the PC whether it is there, and shows its screens once it says so. */
    private void look(boolean show) {
        final String pc = saved();
        if (pc == null || asking) return;
        asking = true;
        link = "trying";
        if (show) own("connect.html");
        else tell();
        new Thread(new Runnable() {
            @Override
            public void run() {
                String how = "lost";
                try {
                    HttpURLConnection h = (HttpURLConnection) new URL(Pc.root(pc) + "state").openConnection(java.net.Proxy.NO_PROXY);
                    h.setInstanceFollowRedirects(false);
                    h.setConnectTimeout(5000);
                    h.setReadTimeout(5000);
                    try {
                        int code = h.getResponseCode();
                        how = code == 200 ? "" : code == 404 ? "off" : "lost";
                    } finally {
                        h.disconnect();
                    }
                } catch (Exception e) {
                    // It stays lost.
                }
                final String now = how;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        asking = false;
                        if (isDestroyed()) return;
                        if (!pc.equals(saved())) {
                            // Another one was picked in the meantime, or none.
                            link = "";
                            if (saved() == null) tell();
                            else look(true);
                            return;
                        }
                        link = now;
                        if (now.isEmpty()) {
                            root = Pc.root(pc);
                            web.loadUrl(pc);
                        } else tell();
                    }
                });
            }
        }).start();
    }

    /** Says once that a new version is there. It waits until the app is left, or goes in right away if asked to. */
    private void news() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                java.io.File f = Updates.ready;
                if (f == null || !open || isFinishing() || told.equals(Updates.number)) return;
                told = Updates.number;
                new AlertDialog.Builder(Main.this).setTitle("A new version is ready")
                        .setMessage("Finish what you're doing first. " + (android.os.Build.VERSION.SDK_INT >= 31 ? "It goes in when you leave the app." : "Then press Update now on the page Link my PC."))
                        .setNegativeButton("Later", null).setPositiveButton("Update now", new DialogInterface.OnClickListener() {
                            @Override
                            public void onClick(DialogInterface d, int which) {
                                Updates.install(getApplicationContext());
                            }
                        }).show();
            }
        });
    }

    /** One of the app's own pages. */
    private void own(String page) {
        hush();
        root = null;
        web.loadUrl(OWN + page);
    }

    private void stopped(String how) {
        link = how;
        own("connect.html");
    }

    private void tell() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (root == null && !isDestroyed()) web.evaluateJavascript("window.fromPhone&&fromPhone(" + state() + ")", null);
            }
        });
    }

    @Override
    protected void onStart() {
        super.onStart();
        open = true;
        if (sees != 0) look(sees);
        clock.post(hourly);
    }

    /** Leaving the app is a good moment to put a new version in. */
    @Override
    protected void onStop() {
        super.onStop();
        // Nobody is listened to behind their back.
        if (talk != null) ended_("");
        if (voice != null) {
            hush();
            shop("off", true, "why", "");
        }
        open = false;
        eye.stop();
        clock.removeCallbacks(hourly);
        if (!isChangingConfigurations() && android.os.Build.VERSION.SDK_INT >= 31) Updates.install(getApplicationContext());
    }

    @Override
    protected void onDestroy() {
        Updates.changed = null;
        eye.stop();
        web.destroy();
        super.onDestroy();
    }

    /** The screens go one step back by themselves. From the first one, the app closes. */
    @Override
    public void onBackPressed() {
        web.evaluateJavascript("typeof stepBack==='function'&&stepBack()", new ValueCallback<String>() {
            @Override
            public void onReceiveValue(String went) {
                if ("true".equals(went) || isDestroyed()) return;
                String at = web.getUrl(), r = root;
                // The simple packing page has no steps of its own. The whole app is behind it.
                if (r != null && at != null && !at.startsWith(r + "app/")) web.loadUrl(r + "app/");
                else Main.super.onBackPressed();
            }
        });
    }

    // Talking through the phone

    @Override
    public void onRequestPermissionsResult(int n, String[] what, int[] how) {
        if (n == CAMERA) {
            if (how.length > 0 && how[0] == PackageManager.PERMISSION_GRANTED) look(sees);
            else seen(false, false, "Without the camera nothing can be scanned. Allow it in the phone's settings, under Apps, or type the number.");
            return;
        }
        if (n != MIC) return;
        if (how.length > 0 && how[0] == PackageManager.PERMISSION_GRANTED) mic(true, "");
        else mic(false, shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO) ? "Without the microphone the phone can't hear you. Press the button again to allow it." : "Allow the microphone for OpenShip in the phone's settings, under Apps.");
    }

    private void mic(boolean may, String why) {
        try {
            page(new JSONObject().put("mic", may).put("why", why).put("name", android.os.Build.MODEL));
        } catch (org.json.JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Tells the made-up shop something about the voice. */
    private void shop(Object... what) {
        if (root != null) return;
        try {
            JSONObject o = new JSONObject();
            for (int i = 0; i < what.length; i += 2) o.put((String) what[i], what[i + 1]);
            page(o);
        } catch (org.json.JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    private Own voice() {
        if (voice != null) return voice;
        getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
        return voice = new Own(this, new Own.Told() {
            @Override
            public void heard(java.util.ArrayList<String> words) {
                shop("heard", new org.json.JSONArray(words));
            }

            @Override
            public void level(float loud) {
                shop("level", loud);
            }

            @Override
            public void said() {
                shop("said", true);
            }

            @Override
            public void stuck(String why) {
                hush();
                shop("off", true, "why", why);
            }
        });
    }

    /** Tells the page about the microphone: the PC's, or the made-up shop. */
    private void page(final JSONObject what) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (isDestroyed()) return;
                if (root != null) web.evaluateJavascript("window.phoneTalk&&phoneTalk(" + what + ")", null);
                else web.evaluateJavascript("window.ownTalk&&ownTalk(" + what + ")", null);
            }
        });
    }

    private void hush() {
        if (talk != null) talk.end();
        talk = null;
        if (voice != null) voice.close();
        voice = null;
        getWindow().clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    private void talk(String who) {
        hush();
        if (root == null || !open || checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return;
        getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
        talk = new Talk(this, root, who, new Talk.Told() {
            @Override
            public void level(float loud) {
                try {
                    page(new JSONObject().put("level", loud));
                } catch (org.json.JSONException e) {
                    // The bar stays where it is.
                }
            }

            @Override
            public void ended(final String why) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        ended_(why);
                    }
                });
            }
        });
        talk.start();
    }

    private void ended_(String why) {
        hush();
        try {
            page(new JSONObject().put("off", true).put("why", why));
        } catch (org.json.JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    // The camera

    /** Turns the camera on for the page that shows, or off. The page above it makes itself see-through. */
    private void look(int what) {
        sees = what;
        web.setBackgroundColor(what == 0 ? Color.WHITE : Color.TRANSPARENT);
        if (what == 0) {
            eye.stop();
            getWindow().clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) requestPermissions(new String[]{Manifest.permission.CAMERA}, CAMERA);
        else if (open) {
            getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            eye.start(what == 2);
        }
    }

    private void seen(final boolean lamp, final boolean zooms, final String why) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (isDestroyed()) return;
                try {
                    web.evaluateJavascript("window.phoneEye&&phoneEye(" + new JSONObject().put("lamp", lamp).put("zooms", zooms).put("why", why) + ")", null);
                } catch (org.json.JSONException e) {
                    throw new IllegalStateException(e);
                }
            }
        });
    }

    /** Something was read. A bar code goes to the page. The PC's code was pointed at on purpose, but it could still be somebody else's, so that is asked about. */
    private void code(String text) {
        if (isDestroyed()) return;
        if (sees == 2) {
            web.evaluateJavascript("window.phoneCode&&phoneCode(" + JSONObject.quote(text) + ")", null);
            return;
        }
        if (sees != 1) return;
        if (Pc.clean(text) == null) {
            web.evaluateJavascript("window.phoneCode&&phoneCode('')", null);
            return;
        }
        eye.buzz(true);
        look(0);
        web.evaluateJavascript("window.phoneCode&&phoneCode('ok')", null);
        from(new Intent().setData(Uri.parse(text)));
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration c) {
        super.onConfigurationChanged(c);
        web.post(new Runnable() {
            @Override
            public void run() {
                eye.fit();
            }
        });
    }

    private String state() {
        String pc = saved();
        try {
            return new JSONObject().put("version", Updates.name(this)).put("says", Updates.says).put("ready", Updates.ready != null).put("link", link).put("pc", pc == null ? "" : Pc.name(pc)).toString();
        } catch (Exception e) {
            return "{}";
        }
    }

    /** What the pages may ask of the phone. The PC's pages may only leave, use the microphone for that PC, and read bar codes. The rest is for the app's own. */
    final class Phone {
        @JavascriptInterface
        public String state() {
            return root == null ? Main.this.state() : "{}";
        }

        /** Away from the PC's screens, to the page where it can be changed. */
        @JavascriptInterface
        public void home() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    link = "";
                    own("connect.html");
                }
            });
        }

        /** False when that isn't an address of OpenShip on this network. */
        @JavascriptInterface
        public boolean connect(String typed) {
            String pc = Pc.clean(typed);
            if (root != null || pc == null) return false;
            keep(pc);
            again();
            return true;
        }

        @JavascriptInterface
        public void again() {
            if (root == null) runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (root == null) look(false);
                }
            });
        }

        @JavascriptInterface
        public void forget() {
            if (root != null) return;
            keep(null);
            link = "";
            tell();
        }

        @JavascriptInterface
        public void update() {
            if (root != null) return;
            if (Updates.ready != null) Updates.install(getApplicationContext());
            else Updates.look(getApplicationContext());
        }

        /** Turns the camera on behind the page: for the PC's code on the app's own page to connect, and for bar codes everywhere else. */
        @JavascriptInterface
        public void eyeOn() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    look(root == null && String.valueOf(web.getUrl()).startsWith(OWN + "connect.html") ? 1 : 2);
                }
            });
        }

        @JavascriptInterface
        public void eyeOff() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    look(0);
                }
            });
        }

        @JavascriptInterface
        public void eyeLight(final boolean on) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    eye.light(on);
                }
            });
        }

        @JavascriptInterface
        public void eyeZoom(final float by) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    eye.zoom(by);
                }
            });
        }

        @JavascriptInterface
        public void buzz(final boolean good) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    eye.buzz(good);
                }
            });
        }

        /** What pages from before 0.16 ask for. */
        @JavascriptInterface
        public void code() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    new AlertDialog.Builder(Main.this).setMessage("Update OpenShip on the PC first, then scan again.").setPositiveButton("OK", null).show();
                }
            });
        }

        /** Asks for the microphone, if that wasn't done yet. The answer goes to phoneTalk. */
        @JavascriptInterface
        public void mic() {
            if (root != null) runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) Main.this.mic(true, "");
                    else requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, MIC);
                }
            });
        }

        @JavascriptInterface
        public void talk(final String who) {
            if (root != null && who.matches("[0-9a-f]{16}")) runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    Main.this.talk(who);
                }
            });
        }

        // The made-up shop's voice

        /** Asks for the microphone, if that wasn't done yet. The answer goes to ownTalk. */
        @JavascriptInterface
        public void ownMic() {
            if (root == null) runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) Main.this.mic(true, "");
                    else requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, MIC);
                }
            });
        }

        @JavascriptInterface
        public void ownSay(final String text) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (root == null && open) voice().say(text);
                }
            });
        }

        @JavascriptInterface
        public void ownHear() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (root == null && open && checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) voice().hear();
                }
            });
        }

        @JavascriptInterface
        public void ownHush() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (voice != null) voice.hush();
                }
            });
        }

        @JavascriptInterface
        public void hush() {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    Main.this.hush();
                }
            });
        }
    }
}
