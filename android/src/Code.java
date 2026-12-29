package io.github.ferrarogage.openship;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.LuminanceSource;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.GlobalHistogramBinarizer;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.Collections;
import java.util.Map;

/** Finds the PC's code in a picture. */
final class Code {
    private static final Map<DecodeHintType, Object> HARD = Collections.<DecodeHintType, Object>singletonMap(DecodeHintType.TRY_HARDER, Boolean.TRUE);

    private Code() {
    }

    /** What the code in this gray picture says, or null. `row` is how many bytes one line takes. */
    static String read(byte[] gray, int row, int wide, int high) {
        LuminanceSource s = new PlanarYUVLuminanceSource(gray, row, high, 0, 0, wide, high, false);
        // A dark screen shows its code light on dark.
        for (LuminanceSource one : new LuminanceSource[]{s, s.invert()}) {
            for (int k = 0; k < 2; k++) {
                try {
                    return new QRCodeReader().decode(new BinaryBitmap(k == 0 ? new HybridBinarizer(one) : new GlobalHistogramBinarizer(one)), HARD).getText();
                } catch (ReaderException e) {
                    // Not in this one.
                }
            }
        }
        return null;
    }
}
