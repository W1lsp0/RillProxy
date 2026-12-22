#!/system/bin/sh

# Script configuration variables
SKIPUNZIP=1
SKIPMOUNT=false
PROPFILE=true
POSTFSDATA=false
LATESTARTSERVICE=true

# Check installation conditions
if [ "$BOOTMODE" != true ]; then
  abort "-----------------------------------------------------------"
  ui_print "! Please install in Magisk/KernelSU/APatch Manager"
  ui_print "! Install from recovery is NOT supported"
  abort "-----------------------------------------------------------"
elif [ "$KSU" = true ] && [ "$KSU_VER_CODE" -lt 10670 ]; then
  abort "-----------------------------------------------------------"
  ui_print "! Please update your KernelSU and KernelSU Manager"
  abort "-----------------------------------------------------------"
fi

service_dir="/data/adb/service.d"
backup_rillproxy="false"
if [ "$KSU" = "true" ]; then
  ui_print "— KernelSU version: $KSU_VER ($KSU_VER_CODE)"
  [ "$KSU_VER_CODE" -lt 10683 ] && service_dir="/data/adb/ksu/service.d"
elif [ "$APATCH" = "true" ]; then
  APATCH_VER=$(cat "/data/adb/ap/version")
  ui_print "— APatch version: $APATCH_VER"
else
  ui_print "— Magisk version: $MAGISK_VER ($MAGISK_VER_CODE)"
fi

has_clash_profile() {
  profile_dir="$1/clash"
  for profile in "$profile_dir"/*.yaml "$profile_dir"/*.yml; do
    [ -f "$profile" ] || continue
    case "$(basename "$profile")" in
      config_docs.yaml) continue ;;
    esac
    # A user's profile may use a different structure or omit the bundled
    # routing sections. A non-empty YAML file is still user data and must be
    # included in upgrade recovery.
    if [ -s "$profile" ]; then
      return 0
    fi
  done
  return 1
}

stop_existing_rillproxy() {
  if [ -x /data/adb/rillproxy/scripts/rillproxy.service ]; then
    ui_print "— Stopping existing RillProxy service"
    /system/bin/sh /data/adb/rillproxy/scripts/rillproxy.service stop >/dev/null 2>&1 || true
  elif [ -x /data/adb/rillproxy/scripts/rillproxy.control ]; then
    ui_print "— Stopping existing RillProxy core"
    /data/adb/rillproxy/scripts/rillproxy.control stop >/dev/null 2>&1 || true
  fi
}

# Set up service directory and clean old installations
mkdir -p "${service_dir}"

# Both modules bind the same ports and use the same routing table.
for legacy in /data/adb/modules/box_for_root /data/adb/modules/box_for_magisk /data/adb/modules/proxyflow; do
  if [ -d "$legacy" ] && [ ! -e "$legacy/disable" ]; then
    abort "Disable the previous proxy module and reboot before installing RillProxy."
  fi
done

# Extract files and configure directories
ui_print "— Installing RillProxy for Magisk/KernelSU/APatch"
unzip -o "$ZIPFILE" -x 'META-INF/*' -x 'webroot/*' -d "$MODPATH" >&2
[ -s "$MODPATH/payload/$ARCH" ] || abort "Missing RillProxy controller for $ARCH"
mv "$MODPATH/payload/$ARCH" "$MODPATH/rillproxy/scripts/rillproxy.control" || abort "Controller installation failed"
mv "$MODPATH/payload/hotspot.dex" "$MODPATH/rillproxy/hotspot.dex" || abort "Hotspot helper missing"
rm -rf "$MODPATH/payload"
if [ -d "/data/adb/rillproxy" ]; then
  # Stop the old controller before copying its replacement. Android keeps an
  # executing binary open, which can otherwise make an overwrite install fail
  # with "Text file busy" and leave the module half-updated.
  stop_existing_rillproxy
  ui_print "— Backup existing rillproxy data"
  temp_bak=$(mktemp -d "/data/adb/rillproxy-backup.XXXXXXXXXX") || abort "Backup failed"
  temp_dir="${temp_bak}"
  # Keep the live data directory in place. Some managers remove or partially
  # replace module files during an overwrite install, so moving the directory
  # can leave the restore phase without a stable destination.
  cp -a /data/adb/rillproxy/. "${temp_dir}/" || abort "Backup failed"
  # Recover from the previous installer backup when an overwrite install has
  # already left the live profile directory empty. This makes the next update
  # self-healing instead of requiring a manual copy on the device.
  previous_backup=""
  for candidate in $(ls -dt /data/adb/rillproxy-backup.* 2>/dev/null); do
    [ "$candidate" = "$temp_dir" ] && continue
    if has_clash_profile "$candidate"; then
      previous_backup="$candidate"
      break
    fi
  done
  if ! has_clash_profile /data/adb/rillproxy && [ -n "$previous_backup" ]; then
    ui_print "— Recovering profiles from $previous_backup"
    for item in settings.ini hotspot.list ap.list.cfg gid.list.cfg package.list.cfg crontab.cfg; do
      [ -e "$previous_backup/$item" ] && cp -a "$previous_backup/$item" "$temp_dir/"
    done
    for dir in clash xray v2fly sing-box hysteria; do
      [ -d "$previous_backup/$dir" ] && mkdir -p "$temp_dir/$dir" && cp -a "$previous_backup/$dir/." "$temp_dir/$dir/"
    done
  fi
  cp -a "$MODPATH/rillproxy/." /data/adb/rillproxy/ || abort "Upgrade failed. Backup: $temp_dir"
  backup_rillproxy="true"
else
  mv "$MODPATH/rillproxy" /data/adb/
fi

# Directory creation and file extraction
ui_print "— Create directories..."
mkdir -p /data/adb/rillproxy/ /data/adb/rillproxy/run/ /data/adb/rillproxy/bin/xclash/
mkdir -p $MODPATH/system/bin

ui_print "— Extracting..."
ui_print "     ↳  uninstall.sh → $MODPATH"
ui_print "     ↳  rillproxy_service.sh → ${service_dir}"
ui_print "     ↳  rillproxyctl → $MODPATH/system/bin"
unzip -j -o "$ZIPFILE" 'uninstall.sh' -d "$MODPATH" >&2
unzip -j -o "$ZIPFILE" 'rillproxy_service.sh' -d "${service_dir}" >&2
unzip -j -o "$ZIPFILE" 'rillproxyctl' -d "$MODPATH/system/bin" >&2

# Set permissions
ui_print "— Setting permissions..."
set_perm_recursive $MODPATH 0 0 0755 0644
set_perm_recursive /data/adb/rillproxy/ 0 3005 0755 0644
set_perm /data/adb/rillproxy/hotspot.dex 0 0 0444
set_perm_recursive /data/adb/rillproxy/scripts/ 0 3005 0755 0700
set_perm ${service_dir}/rillproxy_service.sh 0 0 0755
set_perm $MODPATH/uninstall.sh 0 0 0755
set_perm $MODPATH/system/bin/rillproxyctl 0 0 0755

chmod ugo+x ${service_dir}/rillproxy_service.sh $MODPATH/uninstall.sh /data/adb/rillproxy/scripts/*
# KernelSU's SELinux context can retain a stale label after an in-place
# module mount. Reassert ownership and executable permissions for the live
# controller data so network watchers can invoke renew after reboot/hotspot
# recreation.
chown -R root:net_admin /data/adb/rillproxy
find /data/adb/rillproxy/scripts -type f -exec chmod 0755 {} +
chmod 0600 /data/adb/rillproxy/settings.ini 2>/dev/null || true

apply_mirror() {
  ui_print "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
  ui_print "— Do you want to use the 'ghfast.top' ?"
  ui_print "     ↳  mirror to speed up downloads"
  ui_print "— [ Vol UP(+): Yes ]"
  ui_print "— [ Vol DOWN(-): No ]"
  START_TIME=$(date +%s)
  while true ; do
    NOW_TIME=$(date +%s)
    timeout 1 getevent -lc 1 2>&1 | grep KEY_VOLUME > "$TMPDIR/events"
    if [ $(( NOW_TIME - START_TIME )) -gt 9 ]; then
      ui_print "— No input detected after 10 seconds..."
      ui_print "— ghfast acceleration enabled."
      sed -i 's/use_ghproxy=.*/use_ghproxy="true"/' /data/adb/rillproxy/scripts/rillproxy.tool
      break
    elif $(cat $TMPDIR/events | grep -q KEY_VOLUMEUP); then
      ui_print "— ghfast acceleration enabled."
      sed -i 's/use_ghproxy=.*/use_ghproxy="true"/' /data/adb/rillproxy/scripts/rillproxy.tool
      break
    elif $(cat $TMPDIR/events | grep -q KEY_VOLUMEDOWN); then
      ui_print "— ghfast acceleration disabled."
      sed -i 's/use_ghproxy=.*/use_ghproxy="false"/' /data/adb/rillproxy/scripts/rillproxy.tool
      break
    fi
  done
}

# Mirror selection is only useful for a first install. An overwrite upgrade
# must be non-interactive because KernelSU's command installer has no volume
# key event stream. Waiting here used to leave modules_update half-installed.
if [ "$backup_rillproxy" != "true" ]; then
  apply_mirror
fi
timeout 1 getevent -cl >/dev/null

find_bin() {
  bin_dir="$temp_bak"

  check_bin() {
    local name="$1"
    local path="$bin_dir/bin/$name"
    if [ -e "$path" ]; then
        ui_print "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
        ui_print "— $name → ⭕ FOUND"
    else
        ui_print "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
        ui_print "— $name → ❌ NOT FOUND"
    fi
  }

  handle_download() {
    local bin="$1"
    local action=""
    local existing=""
    case "$bin" in
      yq) action="upyq" ;;
      curl) action="upcurl" ;;
      *) action="all $bin" ;;
    esac

    # Overwrite upgrades run without a volume-key UI in KernelSU's command
    # installer. Reusing the working binaries avoids waiting for getevent and
    # prevents an upgrade from being left half-installed in modules_update.
    if [ "$bin" = "clash" ]; then
      [ -s "$bin_dir/bin/xclash/mihomo" ] && existing="$bin_dir/bin/xclash/mihomo"
    else
      [ -s "$bin_dir/bin/$bin" ] && existing="$bin_dir/bin/$bin"
    fi
    if [ -n "$existing" ]; then
      ui_print "— Keeping existing $bin"
      return 0
    fi

  START_TIME=$(date +%s)
  while true; do
    NOW_TIME=$(date +%s)
    timeout 1 getevent -lc 1 2>&1 | grep KEY_VOLUME > "$TMPDIR/events"
    
    if [ $(( NOW_TIME - START_TIME )) -gt 9 ]; then
      ui_print "— No input detected after 10 seconds..."
      if [ "$bin" = "clash" ]; then
        ui_print "— Download enabled for clash."
        /data/adb/rillproxy/scripts/rillproxy.tool $action
      else
        ui_print "— Download disabled for $bin."
      fi
      break
    elif grep -q KEY_VOLUMEUP "$TMPDIR/events"; then
      ui_print "— Download enabled."
      /data/adb/rillproxy/scripts/rillproxy.tool $action
      break
    elif grep -q KEY_VOLUMEDOWN "$TMPDIR/events"; then
      ui_print "— Download disabled."
      break
    fi
    done
  }

  # List of binaries to check
  for bin in yq curl sing-box v2fly xray hysteria; do
    timeout 1 getevent -cl >/dev/null

    check_bin "$bin"
    ui_print "— Do you want to download or update it?"
    ui_print "— [ Vol UP(+): Yes ]"
    ui_print "— [ Vol DOWN(-): No ]"
    handle_download "$bin"
    sleep 1
  done

  # Special case for clash
  if [ -e "$bin_dir/bin/xclash/mihomo" ]; then
      ui_print "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
      ui_print "— mihomo → ⭕ FOUND"
      ui_print "-- Do you want to download or update clash?"
      ui_print "— [ Vol UP(+): Yes ]"
      ui_print "— [ Vol DOWN(-): No ]"
      handle_download "clash"
  else
      ui_print "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
      ui_print "— mihomo → ❌ NOT FOUND  "
      ui_print "— Do you want to download or update mihomo?"
      ui_print "— [ Vol UP(+): Yes ]"
      ui_print "— [ Vol DOWN(-): No ]"
      handle_download "clash"
  fi
}

find_bin
timeout 1 getevent -cl >/dev/null

# Preserve ports, selected files and schedules without importing old code.
if [ "$backup_rillproxy" = true ] && [ -s "$temp_dir/settings.ini" ]; then
  /system/bin/sh /data/adb/rillproxy/scripts/restore.settings "$temp_dir/settings.ini" /data/adb/rillproxy/settings.ini ||
    abort "Failed to restore settings. Backup: $temp_dir"
fi

# Restore backup configurations if present
if [ "${backup_rillproxy}" = "true" ]; then
  ui_print "— Restoring configurations..."
  ui_print "     ↳  xray"
  ui_print "     ↳  hysteria"
  ui_print "     ↳  clash"
  ui_print "     ↳  sing-box"
  ui_print "     ↳  v2fly"
  restore_config() {
    config_dir="$1"
    [ -d "$temp_dir/$config_dir" ] || return 0
    # Avoid reintroducing the empty template and example as selectable profiles.
    if [ "$config_dir" = clash ] && ls "$temp_dir/clash/"*.y*ml >/dev/null 2>&1; then
      rm -f /data/adb/rillproxy/clash/config.yaml /data/adb/rillproxy/clash/config_docs.yaml
    fi
    cp -a "$temp_dir/$config_dir/." "/data/adb/rillproxy/$config_dir/" || abort "Restore failed. Backup: $temp_dir"
  }
  for dir in clash xray v2fly sing-box hysteria; do
    restore_config "$dir"
  done

  # A profile is the user's primary data. Refuse to finish silently if the
  # backup contained profiles but the restored directory is empty.
  if has_clash_profile "$temp_dir" && ! has_clash_profile /data/adb/rillproxy; then
    abort "Configuration restore failed. Backup: $temp_dir"
  fi

  restore_kernel() {
    kernel_name="$1"
    if [ ! -f "/data/adb/rillproxy/bin/$kernel_name" ] && [ -f "${temp_dir}/bin/${kernel_name}" ]; then
      ui_print "— Restoring kernel ${kernel_name}..."
      cp -p "${temp_dir}/bin/${kernel_name}" "/data/adb/rillproxy/bin/${kernel_name}" || abort "Core restore failed"
    fi
  }

  for kernel in curl yq xray sing-box v2fly hysteria xclash/mihomo xclash/premium; do
    restore_kernel "$kernel"
  done

  ui_print "— Restoring..."
  # PIDs, locks and generated runtime profiles never survive an upgrade.
  if [ -f "$temp_dir/hotspot.list" ]; then
    cp -p "$temp_dir/hotspot.list" /data/adb/rillproxy/ || abort "Profile list restore failed"
  fi
  ui_print "     ↳  ap.list.cfg"
  ui_print "     ↳  crontab.cfg"
  ui_print "     ↳  package.list.cfg"
  cp -rf "${temp_dir}/ap.list.cfg" "/data/adb/rillproxy/ap.list.cfg"
  cp -rf "${temp_dir}/crontab.cfg" "/data/adb/rillproxy/crontab.cfg"
  [ ! -f "$temp_dir/manual" ] || touch /data/adb/rillproxy/manual
  [ ! -f "$temp_dir/gid.list.cfg" ] || cp -f "$temp_dir/gid.list.cfg" /data/adb/rillproxy/
  cp -rf "${temp_dir}/package.list.cfg" "/data/adb/rillproxy/package.list.cfg"
fi

# create_resolv() {
  # # Check if the resolv.conf file exists
  # if [ ! -f /system/etc/resolv.conf ]; then
    # # Ensure the target directory exists before writing the file
    # mkdir -p "$MODPATH/system/etc/security/cacerts/"
    # # Create resolv.conf with the specified nameservers
    # cat > "$MODPATH/system/etc/resolv.conf" <<EOF
# # nameserver 8.8.8.8
# # nameserver 1.1.1.1
# # nameserver 114.114.114.114
# EOF
  # fi
  # ui_print "— create $MODPATH/system/etc/resolv.conf"
# }
# create_resolv

# Update module description if no kernel binaries are found
[ -z "$(find /data/adb/rillproxy/bin -type f)" ] && sed -Ei 's/^description=(\[.*][[:space:]]*)?/description=[ 😱 Module installed but manual Kernel download required ] /g' $MODPATH/module.prop

unzip -o "$ZIPFILE" 'webroot/*' -d "$MODPATH" >&2

# The Clash API serves external-ui relative to the active profile directory.
# Copy the bundled RillProxy UI there so upgrades cannot leave an old upstream
# dashboard behind after the profile backup is restored.
if [ -f "$MODPATH/webroot/index.html" ]; then
  webui_target="/data/adb/rillproxy/clash/dashboard"
  rm -rf "$webui_target"
  mkdir -p "$webui_target" || abort "WebUI directory creation failed"
  cp -a "$MODPATH/webroot/." "$webui_target/" || abort "WebUI restore failed"
fi

# The backup is only needed while an upgrade can still fail. Remove completed
# upgrade snapshots so repeated installs do not consume /data/adb storage.
if [ "${backup_rillproxy:-false}" = "true" ]; then
  for old_backup in /data/adb/rillproxy-backup.*; do
    [ -d "$old_backup" ] || continue
    rm -rf "$old_backup"
  done
fi

# Clean up temporary files
ui_print "— Cleaning up leftover files"
rm -rf /data/adb/rillproxy/bin/.bin $MODPATH/rillproxy $MODPATH/rillproxyctl $MODPATH/rillproxy_service.sh

ui_print ""
# Create a symbolic link to run /dev/rillproxyctl as a shortcut to rillproxyctl
ln -sf "$MODPATH/system/bin/rillproxyctl" /dev/rillproxyctl
ui_print "— Shortcut '/dev/rillproxyctl' created."
ui_print "     ↳  You can now run: su -c /dev/rillproxyctl"
ui_print ""
# Complete installation
ui_print "— Installation complete. Please reboot your device."
ui_print "— Report issues to t.me.taamarin"
