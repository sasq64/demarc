package com.demarc.c64;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/** Keeps the process running, and the demo's sound playing, while the app is in the background. */
public class PlaybackService extends Service {
    private static final String CHANNEL = "playback";

    private static boolean wanted;
    private static boolean starting;

    static void start(Context context) {
        wanted = true;
        starting = true;
        context.startForegroundService(new Intent(context, PlaybackService.class));
    }

    /** Android kills an app that stops a service before its startForeground(). */
    static void stop(Context context) {
        wanted = false;
        if (!starting) {
            context.stopService(new Intent(context, PlaybackService.class));
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(
                CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 0,
                new Intent(this, MiniActivity.class), PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(getString(R.string.app_name))
                .setContentText("Playing")
                .setContentIntent(open)
                .setOngoing(true)
                .build();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(1, n);
        }
        starting = false;
        if (!wanted) {
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    // Swiped out of recents: the activity may not get onDestroy, and the core would play on.
    @Override
    public void onTaskRemoved(Intent rootIntent) {
        stopSelf();
        android.os.Process.killProcess(android.os.Process.myPid());
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
