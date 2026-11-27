package dev.crutv;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/**
 * Serviço em primeiro plano para subir a prioridade do processo sem ele, algumas TVs fecham o launcher quando falta memória e o "voltar" cai em outro app
 */
public class KeepAlive extends Service {
    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(
                new NotificationChannel("crutv", "Cru TV", NotificationManager.IMPORTANCE_MIN));
        Notification n = new Notification.Builder(this, "crutv")
                .setSmallIcon(getApplicationInfo().icon)
                .setContentTitle("Cru TV")
                .build();
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(1, n);
        }
        return START_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
