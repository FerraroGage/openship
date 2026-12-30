package io.github.ferrarogage.openship;

import android.app.Activity;
import android.content.ContentValues;
import android.content.Context;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Environment;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.provider.MediaStore;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Prints and saves what the shop on this phone has made. */
final class Paper {
    private Paper() {
    }

    /** One of those files, or null when it isn't one. */
    static File file(Context c, String name) {
        File f = new File(new File(Core.dir(c), "out"), name);
        return name.isEmpty() || name.contains("/") || name.startsWith(".") || !f.isFile() ? null : f;
    }

    static String kind(String name) {
        String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(java.util.Locale.ROOT), k = MimeTypeMap.getSingleton().getMimeTypeFromExtension(end);
        return k != null ? k : "application/octet-stream";
    }

    static void copy(InputStream from, OutputStream to) throws IOException {
        byte[] b = new byte[64 * 1024];
        for (int n; (n = from.read(b)) > 0; ) to.write(b, 0, n);
    }

    /** Android's own window for printing, on paper of the size that the first page has. */
    static void print(Activity a, final File f) throws IOException {
        int wide, high;
        final int pages;
        try (ParcelFileDescriptor p = ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY); PdfRenderer r = new PdfRenderer(p)) {
            pages = r.getPageCount();
            try (PdfRenderer.Page one = r.openPage(0)) {
                wide = one.getWidth();
                high = one.getHeight();
            }
        }
        boolean label = wide == 288 && high == 432;
        PrintAttributes.MediaSize size = label ? new PrintAttributes.MediaSize("openship-4x6", "4 × 6 in", 4000, 6000) : wide == 612 && high == 792 ? PrintAttributes.MediaSize.NA_LETTER
                : new PrintAttributes.MediaSize("openship-" + wide + "x" + high, Math.round(wide / 7.2) / 10.0 + " × " + Math.round(high / 7.2) / 10.0 + " in", wide * 1000 / 72, high * 1000 / 72);
        PrintAttributes how = new PrintAttributes.Builder().setMediaSize(size).setMinMargins(PrintAttributes.Margins.NO_MARGINS).setColorMode(PrintAttributes.COLOR_MODE_MONOCHROME).build();
        ((PrintManager) a.getSystemService(Context.PRINT_SERVICE)).print("OpenShip " + f.getName(), new PrintDocumentAdapter() {
            @Override
            public void onLayout(PrintAttributes was, PrintAttributes now, CancellationSignal stop, LayoutResultCallback told, Bundle more) {
                if (stop.isCanceled()) told.onLayoutCancelled();
                else told.onLayoutFinished(new PrintDocumentInfo.Builder(f.getName()).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(pages).build(), !now.equals(was));
            }

            @Override
            public void onWrite(PageRange[] which, ParcelFileDescriptor to, CancellationSignal stop, WriteResultCallback told) {
                try (InputStream from = new FileInputStream(f); OutputStream out = new FileOutputStream(to.getFileDescriptor())) {
                    copy(from, out);
                    told.onWriteFinished(new PageRange[]{PageRange.ALL_PAGES});
                } catch (IOException e) {
                    told.onWriteFailed(null);
                }
            }
        }, how);
    }

    /** Into the phone's Downloads folder. Only from Android 10 on, where no permission is needed for that. */
    static void keep(Context c, File f) throws IOException {
        ContentValues v = new ContentValues();
        v.put(MediaStore.MediaColumns.DISPLAY_NAME, f.getName());
        v.put(MediaStore.MediaColumns.MIME_TYPE, kind(f.getName()));
        v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS);
        Uri to = c.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
        if (to == null) throw new IOException("no place");
        put(c, f, to);
    }

    static void put(Context c, File f, Uri to) throws IOException {
        try (InputStream from = new FileInputStream(f); OutputStream out = c.getContentResolver().openOutputStream(to)) {
            copy(from, out);
        }
    }
}
