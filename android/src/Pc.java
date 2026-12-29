package io.github.ferrarogage.openship;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The address of the PC. Only one inside the own network counts, because the link there isn't encrypted. */
final class Pc {
    private static final Pattern LINK = Pattern.compile("(?:(?:http|openship)://)?(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3}):(\\d{1,5})/([0-9a-f]{32})(?:/(?:app(?:/)?)?)?(?:[?#].*)?");

    private Pc() {
    }

    /** What was typed, pasted or opened as the address of the whole app there, or null when it isn't one. */
    static String clean(String typed) {
        if (typed == null) return null;
        Matcher m = LINK.matcher(typed.trim());
        if (!m.matches()) return null;
        int[] n = new int[4];
        for (int i = 0; i < 4; i++) if ((n[i] = Integer.parseInt(m.group(i + 1))) > 255) return null;
        boolean inside = n[0] == 10 || n[0] == 172 && n[1] >= 16 && n[1] <= 31 || n[0] == 192 && n[1] == 168 || n[0] == 169 && n[1] == 254;
        int port = Integer.parseInt(m.group(5));
        if (!inside || port < 1 || port > 65535) return null;
        return "http://" + n[0] + "." + n[1] + "." + n[2] + "." + n[3] + ":" + port + "/" + m.group(6) + "/app/";
    }

    /** Everything under this comes from that PC and was asked for with its key. */
    static String root(String app) {
        return app.substring(0, app.length() - 4);
    }

    /** What a person calls it: only the numbers. */
    static String name(String app) {
        return app.substring(7, app.indexOf(':', 7));
    }
}
