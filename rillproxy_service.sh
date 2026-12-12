#!/system/bin/sh

(
    until [ "$(getprop init.svc.bootanim)" = "stopped" ]; do
        sleep 10
    done

    if [ -f "/data/adb/rillproxy/scripts/start.sh" ]; then
        chmod -R 755 /data/adb/rillproxy/scripts/
        /data/adb/rillproxy/scripts/start.sh >/dev/null 2>&1
    else
        echo "File /data/adb/rillproxy/scripts/start.sh not found" > "/data/adb/rillproxy/run/rillproxy_service.log"
    fi
) &