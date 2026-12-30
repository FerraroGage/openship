package io.github.ferrarogage.openship;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.LuminanceSource;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.GlobalHistogramBinarizer;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.oned.MultiFormatOneDReader;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.Arrays;
import java.util.Collections;
import java.util.EnumMap;
import java.util.Map;

/** Finds the PC's code, or the bar code on a part, in a picture. */
final class Code {
    private static final Map<DecodeHintType, Object> HARD = Collections.<DecodeHintType, Object>singletonMap(DecodeHintType.TRY_HARDER, Boolean.TRUE);

    private static final Map<DecodeHintType, Object> BARS = new EnumMap<DecodeHintType, Object>(DecodeHintType.class);

    static {
        BARS.put(DecodeHintType.POSSIBLE_FORMATS, Arrays.asList(BarcodeFormat.UPC_A, BarcodeFormat.UPC_E, BarcodeFormat.EAN_13, BarcodeFormat.EAN_8, BarcodeFormat.CODE_128, BarcodeFormat.CODE_39));
        BARS.put(DecodeHintType.TRY_HARDER, Boolean.TRUE);
    }

    private Code() {
    }

    /** The bar code in this picture, whichever way it lies, or the square code on one of the app's own labels. */
    static String bars(byte[] gray, int row, int wide, int high) {
        String one = line(gray, row, wide, high);
        if (one != null) return one;
        byte[] turned = new byte[wide * high];
        for (int y = 0; y < high; y++) for (int x = 0; x < wide; x++) turned[x * high + y] = gray[y * row + x];
        one = line(turned, high, high, wide);
        return one != null ? one : read(gray, row, wide, high);
    }

    private static String line(byte[] gray, int row, int wide, int high) {
        try {
            return new MultiFormatOneDReader(BARS).decode(new BinaryBitmap(new HybridBinarizer(new PlanarYUVLuminanceSource(gray, row, high, 0, 0, wide, high, false))), BARS).getText();
        } catch (ReaderException e) {
            return null;
        }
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
