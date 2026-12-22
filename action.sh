#!/system/bin/sh

control=/data/adb/rillproxy/scripts/rillproxy.control
if [ ! -x "$control" ]; then
  echo "RillProxy controller is unavailable: $control"
  exit 1
fi

echo "RillProxy action: toggling service"
if su -c "$control toggle"; then
  echo "RillProxy action completed"
else
  code=$?
  echo "RillProxy action failed (exit $code)"
  exit "$code"
fi

echo "--- current status ---"
su -c "$control profile" 2>&1 || echo "Unable to read RillProxy status"
