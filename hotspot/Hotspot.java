import java.lang.reflect.Proxy;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicInteger;

/** Android framework bridge for Wi-Fi tethering. Runs once via app_process. */
public final class Hotspot {
    private static final int WIFI = 0;
    private static final int DISABLED = 11;
    private static final int ENABLED = 13;

    private static Object service(Object context, String type) throws Exception {
        return Class.forName("android.content.Context").getMethod("getSystemService", String.class)
                .invoke(context, type);
    }

    private static int state(Object wifi) throws Exception {
        return (int) wifi.getClass().getMethod("getWifiApState").invoke(wifi);
    }

    private static void start(Object manager, AtomicInteger failure) throws Exception {
        Class<?> request = Class.forName("android.net.TetheringManager$TetheringRequest");
        Class<?> builder = Class.forName(request.getName() + "$Builder");
        Object config = builder.getMethod("build").invoke(builder.getConstructor(int.class).newInstance(WIFI));
        Class<?> cb = Class.forName("android.net.TetheringManager$StartTetheringCallback");
        Object callback = Proxy.newProxyInstance(cb.getClassLoader(), new Class<?>[]{cb},
                (proxy, method, args) -> {
                    if (method.getName().equals("onTetheringFailed")) failure.set((int) args[0]);
                    return null;
                });
        manager.getClass().getMethod("startTethering", request, Executor.class, cb)
                .invoke(manager, config, (Executor) Runnable::run, callback);
    }

    private static String execute(String action) throws Exception {
        Class.forName("android.os.Looper").getMethod("prepareMainLooper").invoke(null);
        Class<?> thread = Class.forName("android.app.ActivityThread");
        Object context = thread.getMethod("getSystemContext").invoke(thread.getMethod("systemMain").invoke(null));
        Object wifi = service(context, "wifi");
        int initial = state(wifi);
        if (action.equals("status")) {
            if (initial == ENABLED) return "on";
            if (initial == DISABLED || initial == 14) return "off";
            return "changing";
        }
        boolean enable = action.equals("on");
        if (!enable && !action.equals("off")) throw new IllegalArgumentException();
        int target = enable ? ENABLED : DISABLED;
        if (initial == target) return action;
        Object manager = service(context, "tethering");
        AtomicInteger failure = new AtomicInteger(-1);
        if (enable) start(manager, failure);
        else manager.getClass().getMethod("stopTethering", int.class).invoke(manager, WIFI);
        for (int i = 0; i < 60; i++) {
            Thread.sleep(250);
            if (state(wifi) == target) return action;
            if (failure.get() >= 0) throw new IllegalStateException("Tethering " + failure.get());
        }
        throw new IllegalStateException("Timeout");
    }

    public static void main(String[] args) {
        try {
            System.out.println(execute(args[0]));
            System.exit(0);
        } catch (Throwable e) {
            System.err.println("Hotspot: " + e.getClass().getSimpleName());
            System.exit(1);
        }
    }
}
