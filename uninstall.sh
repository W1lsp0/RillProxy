#!/system/bin/sh

rillproxy_data_dir="/data/adb/rillproxy"
if [ -x "$rillproxy_data_dir/scripts/rillproxy.control" ]; then
  "$rillproxy_data_dir/scripts/rillproxy.control" stop
fi
rm_data() {
  if [ ! -d "${rillproxy_data_dir}" ]; then
    exit 1
  else
    rm -rf "${rillproxy_data_dir}"
  fi
  
  if [ -f "/data/adb/ksu/service.d/rillproxy_service.sh" ]; then
    rm -rf "/data/adb/ksu/service.d/rillproxy_service.sh"
  fi

  if [ -f "/data/adb/service.d/rillproxy_service.sh" ]; then
    rm -rf "/data/adb/service.d/rillproxy_service.sh"
  fi

}

rm_data