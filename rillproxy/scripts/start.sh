#!/system/bin/sh
scripts_dir=${0%/*}
base=/data/adb/rillproxy
moddir=/data/adb/modules/rillproxy
export PATH="/data/adb/magisk:/data/adb/ksu/bin:/data/adb/ap/bin:$PATH:/system/bin"
mkdir -p "$base/run" || exit 1
/system/bin/sh -n "$base/settings.ini" 2>"$base/run/settings_err.log" || exit 1

# A repeated boot hook should replace only our own watchers.
for pid in $(busybox pidof inotifyd); do
  if tr '\0' '\n' < "/proc/$pid/cmdline" | grep -Fxq \
    -e "$scripts_dir/rillproxy.inotify" -e "$scripts_dir/ctr.inotify" -e "$scripts_dir/net.inotify"; then
    kill "$pid"
  fi
done

if [ ! -e "$base/manual" ]; then
  inotifyd "$scripts_dir/rillproxy.inotify" "$moddir" >/dev/null 2>&1 &
  if [ ! -e "$moddir/disable" ]; then
    i=0
    while [ "$i" -lt 60 ]; do
      i=$((i+1))
      [ -s /data/system/packages.list ] && break
      sleep 1
    done
    "$scripts_dir/rillproxy.control" boot > "$base/run/boot.log" 2>&1
  fi
fi

net_dir=/data/misc/net
i=0
while [ "$i" -lt 30 ]; do
  i=$((i+1))
  [ -f "$net_dir/rt_tables" ] && break
  sleep 1
done
if [ -d "$net_dir" ]; then
  inotifyd "$scripts_dir/net.inotify" "$net_dir" >/dev/null 2>&1 &
fi
if [ -f "$net_dir/rt_tables" ] && [ ! -e "$base/manual" ]; then
  inotifyd "$scripts_dir/ctr.inotify" "$net_dir/rt_tables" >/dev/null 2>&1 &
fi
