package io.github.ferrarogage.openship;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The address of the PC. Only one inside the own network counts, because the link there isn't encrypted. */
final class Pc {
    private static final Pattern LINK = Pattern.compile("(?:(?:http|openship)://)?(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3}):(\\d{1,5})/([0-9a-f]{32})(?:/(?:app(?:/)?)?)?(?:[?#].*)?");

    private static final Pattern SHORT = Pattern.compile("(?:http://)?(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})(?::(\\d{1,5}))?/?");

    private Pc() {
    }

    /** The address inside the own network, or null. */
    private static String inside(Matcher m, int port) {
        int[] n = new int[4];
        for (int i = 0; i < 4; i++) if ((n[i] = Integer.parseInt(m.group(i + 1))) > 255) return null;
        boolean inside = n[0] == 10 || n[0] == 172 && n[1] >= 16 && n[1] <= 31 || n[0] == 192 && n[1] == 168 || n[0] == 169 && n[1] == 254;
        return !inside || port < 1 || port > 65535 ? null : n[0] + "." + n[1] + "." + n[2] + "." + n[3] + ":" + port;
    }

    /** The short address, such as 192.168.1.20:8717, where somebody without the key can ask to be let in. Null when it isn't one. */
    static String place(String typed) {
        if (typed == null) return null;
        Matcher m = SHORT.matcher(typed.trim());
        return m.matches() ? inside(m, m.group(5) == null ? 8717 : Integer.parseInt(m.group(5))) : null;
    }

    /** What was typed, pasted or opened as the address of the whole app there, or null when it isn't one. */
    static String clean(String typed) {
        if (typed == null) return null;
        Matcher m = LINK.matcher(typed.trim());
        if (!m.matches()) return null;
        String at = inside(m, Integer.parseInt(m.group(5)));
        return at == null ? null : "http://" + at + "/" + m.group(6) + "/app/";
    }

    /** The key in it. */
    static String key(String app) {
        return app.substring(app.indexOf('/', 7) + 1, app.length() - 5);
    }

    /** The address and the number, without the key. */
    static String short_(String app) {
        return app.substring(7, app.indexOf('/', 7));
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
