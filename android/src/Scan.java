package io.github.ferrarogage.openship;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.ImageFormat;
import android.graphics.Matrix;
import android.graphics.RectF;
import android.graphics.SurfaceTexture;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.Gravity;
import android.view.Surface;
import android.view.TextureView;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.nio.ByteBuffer;
import java.util.Arrays;

/** The camera, looking for the code that the PC shows, or for the bar codes on parts, one after the other. Pictures are only looked at, never kept. */
public class Scan extends Activity implements TextureView.SurfaceTextureListener {
    private TextureView view;
    private TextView words;
    private HandlerThread back;
    private Handler work;
    private CameraDevice camera;
    private ImageReader eye;
    private Size size;
    private int turned;
    private boolean there, done, bars;
    private String last = "";
    private long seen;
    /** Who hears about each bar code, and gives back what it is. */
    static Hears hears;

    interface Hears {
        void code(String text, android.webkit.ValueCallback<String> says);
    }

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        float dp = getResources().getDisplayMetrics().density;
        FrameLayout all = new FrameLayout(this);
        all.setBackgroundColor(Color.BLACK);
        view = new TextureView(this);
        view.setSurfaceTextureListener(this);
        all.addView(view);
        LinearLayout low = new LinearLayout(this);
        low.setOrientation(LinearLayout.VERTICAL);
        low.setBackgroundColor(0xff1c1c1c);
        int p = (int) (16 * dp);
        low.setPadding(p, p, p, p);
        words = new TextView(this);
        words.setTextColor(Color.WHITE);
        words.setTextSize(17);
        bars = getIntent().getBooleanExtra("bars", false);
        words.setText(bars ? "Point the camera at a bar code. Each one you show it counts as one more." : "Point the camera at the code. On the PC, press Pack, then Link a phone.");
        low.addView(words);
        Button shut = new Button(this);
        shut.setText(bars ? "Done" : "Cancel");
        shut.setAllCaps(false);
        shut.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                finish();
            }
        });
        LinearLayout.LayoutParams at = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, (int) (52 * dp));
        at.topMargin = p / 2;
        low.addView(shut, at);
        all.addView(low, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
        setContentView(all);
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) requestPermissions(new String[]{Manifest.permission.CAMERA}, 1);
    }

    @Override
    public void onRequestPermissionsResult(int n, String[] what, int[] how) {
        if (how.length > 0 && how[0] == PackageManager.PERMISSION_GRANTED) open();
        else words.setText(bars ? "Without the camera the code can't be read. You can type the number instead." : "Without the camera the code can't be read. You can type the address under the code instead.");
    }

    @Override
    protected void onResume() {
        super.onResume();
        back = new HandlerThread("camera");
        back.start();
        work = new Handler(back.getLooper());
        open();
    }

    @Override
    protected void onPause() {
        if (camera != null) camera.close();
        if (eye != null) eye.close();
        camera = null;
        eye = null;
        back.quitSafely();
        super.onPause();
    }

    private void open() {
        if (!there || camera != null || work == null || checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return;
        CameraManager m = (CameraManager) getSystemService(CAMERA_SERVICE);
        try {
            String id = null;
            for (String one : m.getCameraIdList()) {
                Integer way = m.getCameraCharacteristics(one).get(CameraCharacteristics.LENS_FACING);
                if (id == null || way != null && way == CameraCharacteristics.LENS_FACING_BACK) id = one;
                if (way != null && way == CameraCharacteristics.LENS_FACING_BACK) break;
            }
            if (id == null) {
                words.setText("There is no camera here. You can type the address under the code instead.");
                return;
            }
            CameraCharacteristics about = m.getCameraCharacteristics(id);
            Integer sensor = about.get(CameraCharacteristics.SENSOR_ORIENTATION);
            turned = sensor == null ? 90 : sensor;
            StreamConfigurationMap map = about.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            size = best(map == null ? new Size[0] : map.getOutputSizes(ImageFormat.YUV_420_888));
            fit();
            eye = ImageReader.newInstance(size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 2);
            eye.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                @Override
                public void onImageAvailable(ImageReader r) {
                    look(r);
                }
            }, work);
            m.openCamera(id, new CameraDevice.StateCallback() {
                @Override
                public void onOpened(CameraDevice c) {
                    if (eye == null) {
                        c.close();
                        return;
                    }
                    camera = c;
                    begin();
                }

                @Override
                public void onDisconnected(CameraDevice c) {
                    c.close();
                    camera = null;
                }

                @Override
                public void onError(CameraDevice c, int e) {
                    c.close();
                    camera = null;
                    words.setText("The camera couldn't be opened. Another app may be using it.");
                }
            }, null);
        } catch (CameraAccessException | RuntimeException e) {
            words.setText("The camera couldn't be opened. You can type the address under the code instead.");
        }
    }

    /** Big enough to read a code from an arm's length, and small enough to look at many a second. */
    private static Size best(Size[] all) {
        Size best = new Size(640, 480);
        long far = Long.MAX_VALUE;
        for (Size s : all) {
            long d = Math.abs((long) s.getWidth() * s.getHeight() - 1280L * 960);
            if (d < far) {
                far = d;
                best = s;
            }
        }
        return best;
    }

    private void begin() {
        try {
            SurfaceTexture t = view.getSurfaceTexture();
            t.setDefaultBufferSize(size.getWidth(), size.getHeight());
            Surface screen = new Surface(t);
            final CaptureRequest.Builder q = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            q.addTarget(screen);
            q.addTarget(eye.getSurface());
            q.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            camera.createCaptureSession(Arrays.asList(screen, eye.getSurface()), new CameraCaptureSession.StateCallback() {
                @Override
                public void onConfigured(CameraCaptureSession s) {
                    try {
                        if (camera != null) s.setRepeatingRequest(q.build(), null, work);
                    } catch (CameraAccessException | IllegalStateException e) {
                        // It was closed in the meantime.
                    }
                }

                @Override
                public void onConfigureFailed(CameraCaptureSession s) {
                    words.setText("The camera couldn't be started. You can type the address under the code instead.");
                }
            }, null);
        } catch (CameraAccessException | RuntimeException e) {
            words.setText("The camera couldn't be started. You can type the address under the code instead.");
        }
    }

    private void look(ImageReader r) {
        Image i;
        try {
            i = r.acquireLatestImage();
        } catch (IllegalStateException e) {
            return;
        }
        if (i == null) return;
        final String text;
        try {
            Image.Plane gray = i.getPlanes()[0];
            ByteBuffer b = gray.getBuffer();
            int row = gray.getRowStride(), high = i.getHeight();
            // The last line may be shorter than the others.
            byte[] all = new byte[row * high];
            b.get(all, 0, Math.min(b.remaining(), all.length));
            text = bars ? Code.bars(all, row, i.getWidth(), high) : Code.read(all, row, i.getWidth(), high);
        } finally {
            i.close();
        }
        if (text == null) return;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (done || isFinishing()) return;
                if (bars) {
                    part(text);
                    return;
                }
                if (Pc.clean(text) == null) {
                    words.setText("That is another code. On the PC, press Pack, then Link a phone.");
                    return;
                }
                done = true;
                setResult(RESULT_OK, new Intent().setData(Uri.parse(text)));
                finish();
            }
        });
    }

    /** One look at a part counts once: the code has to leave the picture before it counts again. */
    private void part(String text) {
        long now = android.os.SystemClock.uptimeMillis();
        boolean again = text.equals(last) && now - seen < 900;
        last = text;
        seen = now;
        if (again || hears == null) return;
        view.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS, android.view.HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING);
        hears.code(text, new android.webkit.ValueCallback<String>() {
            @Override
            public void onReceiveValue(String said) {
                try {
                    String s = said == null || "null".equals(said) ? "" : new org.json.JSONArray("[" + said + "]").getString(0);
                    if (!s.isEmpty()) words.setText(s);
                } catch (org.json.JSONException e) {
                    // The page said nothing.
                }
            }
        });
    }

    /** Fills the screen without pulling the picture out of shape, whichever way the phone is held. */
    private void fit() {
        if (size == null || view.getWidth() == 0) return;
        int now = getWindowManager().getDefaultDisplay().getRotation() * 90;
        float w = view.getWidth(), h = view.getHeight();
        boolean upright = (turned - now + 360) % 180 != 0;
        // The view first stretches the picture over itself. This takes that back, and turns it.
        float iw = upright ? size.getHeight() : size.getWidth(), ih = upright ? size.getWidth() : size.getHeight(), by = Math.max(w / iw, h / ih);
        Matrix m = new Matrix();
        RectF from = new RectF(0, 0, w, h), to = new RectF(0, 0, now % 180 == 0 ? iw * by : ih * by, now % 180 == 0 ? ih * by : iw * by);
        to.offset((w - to.width()) / 2, (h - to.height()) / 2);
        m.setRectToRect(from, to, Matrix.ScaleToFit.FILL);
        if (now != 0) m.postRotate(-now, w / 2, h / 2);
        view.setTransform(m);
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        view.post(new Runnable() {
            @Override
            public void run() {
                fit();
            }
        });
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture t, int w, int h) {
        there = true;
        open();
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture t, int w, int h) {
        fit();
    }

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture t) {
        there = false;
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture t) {
    }
}
