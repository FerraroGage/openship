package io.github.ferrarogage.openship;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.graphics.ImageFormat;
import android.graphics.Matrix;
import android.graphics.Rect;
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
import android.os.Handler;
import android.os.HandlerThread;
import android.os.SystemClock;
import android.util.Size;
import android.view.HapticFeedbackConstants;
import android.view.Surface;
import android.view.TextureView;
import android.view.View;
import java.nio.ByteBuffer;
import java.util.Arrays;

/** The camera behind the pages. It looks for the code that the PC shows, or for the bar codes on parts, and tells the page. Pictures are only looked at, never kept. */
final class Eye implements TextureView.SurfaceTextureListener {
    interface Told {
        /** It is on, or `why` says why it isn't. */
        void state(boolean lamp, boolean zooms, String why);

        void code(String text);
    }

    private final Activity on;
    private final Told told;
    final TextureView view;
    private HandlerThread back;
    private Handler work;
    private CameraDevice camera;
    private CameraCaptureSession session;
    private CaptureRequest.Builder ask;
    private ImageReader eye;
    private Size size;
    private Rect whole;
    private int turned;
    private float zoom = 1;
    private boolean there, wanted, bars, lamp, lit;
    private String last = "";
    private long seen;

    Eye(Activity on, Told told) {
        this.on = on;
        this.told = told;
        view = new TextureView(on);
        view.setVisibility(View.GONE);
        view.setSurfaceTextureListener(this);
    }

    /** With `bars` it reads the bar codes on parts, and otherwise only the square code of the PC. */
    void start(boolean bars) {
        stop();
        this.bars = bars;
        wanted = true;
        zoom = 1;
        lit = false;
        last = "";
        back = new HandlerThread("camera");
        back.start();
        work = new Handler(back.getLooper());
        view.setVisibility(View.VISIBLE);
        open();
    }

    void stop() {
        wanted = false;
        view.setVisibility(View.GONE);
        if (camera != null) camera.close();
        if (eye != null) eye.close();
        if (back != null) back.quitSafely();
        camera = null;
        session = null;
        ask = null;
        eye = null;
        back = null;
        work = null;
    }

    void light(boolean on) {
        lit = on && lamp;
        again();
    }

    void zoom(float by) {
        zoom = Math.max(1, Math.min(4, by));
        again();
    }

    /** Puts the light and the zoom into what the camera is doing. */
    private void again() {
        if (ask == null || session == null || whole == null) return;
        ask.set(CaptureRequest.FLASH_MODE, lit ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
        int w = (int) (whole.width() / zoom), h = (int) (whole.height() / zoom), x = (whole.width() - w) / 2, y = (whole.height() - h) / 2;
        ask.set(CaptureRequest.SCALER_CROP_REGION, new Rect(x, y, x + w, y + h));
        try {
            session.setRepeatingRequest(ask.build(), null, work);
        } catch (CameraAccessException | IllegalStateException e) {
            // It was closed in the meantime.
        }
    }

    private void sorry(String why) {
        told.state(false, false, why);
    }

    private void open() {
        if (!wanted || !there || camera != null || work == null || on.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return;
        CameraManager m = (CameraManager) on.getSystemService(Context.CAMERA_SERVICE);
        try {
            String id = null;
            for (String one : m.getCameraIdList()) {
                Integer way = m.getCameraCharacteristics(one).get(CameraCharacteristics.LENS_FACING);
                if (id == null || way != null && way == CameraCharacteristics.LENS_FACING_BACK) id = one;
                if (way != null && way == CameraCharacteristics.LENS_FACING_BACK) break;
            }
            if (id == null) {
                sorry("There is no camera here. You can type the number instead.");
                return;
            }
            CameraCharacteristics about = m.getCameraCharacteristics(id);
            Integer sensor = about.get(CameraCharacteristics.SENSOR_ORIENTATION);
            turned = sensor == null ? 90 : sensor;
            whole = about.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE);
            lamp = Boolean.TRUE.equals(about.get(CameraCharacteristics.FLASH_INFO_AVAILABLE));
            Float most = about.get(CameraCharacteristics.SCALER_AVAILABLE_MAX_DIGITAL_ZOOM);
            final boolean zooms = whole != null && most != null && most >= 2;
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
                    if (eye == null || !wanted) {
                        c.close();
                        return;
                    }
                    camera = c;
                    begin(zooms);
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
                    sorry("The camera couldn't be opened. Another app may be using it.");
                }
            }, null);
        } catch (CameraAccessException | RuntimeException e) {
            sorry("The camera couldn't be opened. You can type the number instead.");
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

    private void begin(final boolean zooms) {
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
                    if (camera == null) return;
                    session = s;
                    ask = q;
                    try {
                        s.setRepeatingRequest(q.build(), null, work);
                        told.state(lamp, zooms, "");
                    } catch (CameraAccessException | IllegalStateException e) {
                        // It was closed in the meantime.
                    }
                }

                @Override
                public void onConfigureFailed(CameraCaptureSession s) {
                    sorry("The camera couldn't be started. You can type the number instead.");
                }
            }, null);
        } catch (CameraAccessException | RuntimeException e) {
            sorry("The camera couldn't be started. You can type the number instead.");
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
        // One look at a part counts once: the code has to leave the picture before it counts again.
        long now = SystemClock.uptimeMillis();
        boolean again = text.equals(last) && now - seen < 900;
        last = text;
        seen = now;
        if (!again) on.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (wanted) told.code(text);
            }
        });
    }

    void buzz(boolean good) {
        view.getRootView().performHapticFeedback(good ? HapticFeedbackConstants.VIRTUAL_KEY : HapticFeedbackConstants.LONG_PRESS, HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING);
    }

    /** Fills the screen without pulling the picture out of shape, whichever way the phone is held. */
    void fit() {
        if (size == null || view.getWidth() == 0) return;
        int now = on.getWindowManager().getDefaultDisplay().getRotation() * 90;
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
