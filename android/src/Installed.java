package io.github.ferrarogage.openship;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/** Android's answer to an update: done, not done, or it wants to ask the person first. */
public class Installed extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (s == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent ask = i.getParcelableExtra(Intent.EXTRA_INTENT);
            if (ask != null && Main.open) c.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            else Updates.says("The new version is ready. Press Update now.");
        } else if (s != PackageInstaller.STATUS_SUCCESS) {
            Updates.says(s == PackageInstaller.STATUS_FAILURE_ABORTED ? "You skipped the new version. Press Update now when you want it." : "The new version didn't go in. Press Update now to try again.");
        }
    }
}
