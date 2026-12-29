package io.github.ferrarogage.openship;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.DialogInterface;
import android.content.Intent;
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
import java.io.ByteArrayInputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import org.json.JSONObject;

/** Shows OpenShip from the PC. Until one is linked it shows the made-up shop that is packed into the app. */
public class Main extends Activity {
    private static final String OWN = "file:///android_asset/";
    /** The stores' own icons, for the made-up shop. */
    private static final java.util.List<String> ICONS = java.util.Arrays.asList("https://www.shopify.com/apple-touch-icon.png", "https://www.ebay.com/apple-touch-icon.png", "https://www.walmart.com/apple-touch-icon.png", "https://www.amazon.com/favicon.ico");
    static volatile boolean open;
    private WebView web;
    /** Where the PC's pages are while they are on the screen, or null while the app shows its own. */
    private volatile String root;
    /** How it stands with the PC: "", trying, lost or off. */
    private volatile String link = "";
    private volatile boolean asking;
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
        s.setUserAgentString(s.getUserAgentString() + " OpenShipApp/" + Updates.version(this));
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
        setContentView(web);
        Updates.changed = new Runnable() {
            @Override
            public void run() {
                tell();
                news();
            }
        };
        if (saved() == null) web.loadUrl(OWN + "index.html");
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
                        .setMessage("Finish what you're doing first. " + (android.os.Build.VERSION.SDK_INT >= 31 ? "It goes in when you leave the app." : "Then press Update now on the page Connect to my PC."))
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
        clock.post(hourly);
    }

    /** Leaving the app is a good moment to put a new version in. */
    @Override
    protected void onStop() {
        super.onStop();
        open = false;
        clock.removeCallbacks(hourly);
        if (!isChangingConfigurations() && android.os.Build.VERSION.SDK_INT >= 31) Updates.install(getApplicationContext());
    }

    @Override
    protected void onDestroy() {
        Updates.changed = null;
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

    private String state() {
        String pc = saved();
        try {
            return new JSONObject().put("version", Updates.version(this)).put("says", Updates.says).put("ready", Updates.ready != null).put("key", Updates.key(this) != null).put("link", link).put("pc", pc == null ? "" : Pc.name(pc)).toString();
        } catch (Exception e) {
            return "{}";
        }
    }

    /** What the pages may ask of the phone. The PC's pages may only leave; the rest is for the app's own. */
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

        @JavascriptInterface
        public void key(String k) {
            if (root != null) return;
            Updates.keep(getApplicationContext(), k);
            Updates.look(getApplicationContext());
        }
    }
}
