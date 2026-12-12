#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
mkdir -p payload
java -m jdk.compiler/com.sun.tools.javac.Main -source 11 -target 11 -Xlint:-options -encoding UTF-8 -d "$out" hotspot/Hotspot.java
r8=${R8_JAR:-"$out/r8.jar"}
if [ ! -f "$r8" ]; then
    curl -fsSL --retry 3 https://dl.google.com/dl/android/maven2/com/android/tools/r8/8.6.27/r8-8.6.27.jar -o "$r8"
fi
echo "9007144728d47b5f11338c9292d5b74899b6579ad9ddc6942d419e3600c3d6d7  $r8" | sha256sum -c -
java -cp "$r8" com.android.tools.r8.D8 --min-api 30 --output "$out" "$out"/*.class
cp "$out/classes.dex" payload/hotspot.dex
