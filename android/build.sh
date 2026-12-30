#!/bin/bash
# Builds the Android app. Usage: build.sh <version> <out.apk>, with a version such as 0.5.0
# Needs the Android SDK at ANDROID_HOME, or the Android tools of Debian and an android.jar of version 34 or later in
# ANDROID_JAR. With KEY (a key store) and PASS (a file with its password) it is signed too, otherwise it isn't.
# LIBS is the folder that core.sh made. Without it the app only works with a PC.
# API is where to look for new versions, only for tests.
set -e
here=$(cd "$(dirname "$0")" && pwd)
version=$1 out=$(realpath -m "$2")
# Android compares whole numbers: 0.5.0 counts as 500. Updates.java does the same sum.
number=$(IFS=.; set -- $version; echo $(($1 * 10000 + $2 * 100 + $3)))
sdk=${ANDROID_HOME:-/usr/lib/android-sdk}
tools=$(ls -d "$sdk"/build-tools/3[4-9].*.* "$sdk"/build-tools/debian 2>/dev/null | sort -V | grep -v debian | tail -1)
tools=${tools:-$sdk/build-tools/debian}
jar=${ANDROID_JAR:-$(ls "$sdk"/platforms/android-3[4-9]/android.jar | sort -V | tail -1)}
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
mkdir -p "$w/gen" "$w/classes" "$w/assets" "$w/dex"
cp -r "$here/res" "$w/res"
cat > "$w/res/values/made.xml" <<END
<resources><string name="api" translatable="false">${API:-https://api.github.com}</string><string name="repo" translatable="false">FerraroGage/openship</string></resources>
END
# The app's own screens with the made-up shop, and the page to connect with.
(cd "$here/.." && VERSION=$version python3 scripts/preview.py phone "$w/assets/index.html")
cp "$here/page/connect.html" "$here/../ui/fonts/schibsted-grotesk.woff2" "$here/../ui/fonts/OFL.txt" "$w/assets/"
"$tools/aapt2" compile --dir "$w/res" -o "$w/res.zip"
"$tools/aapt2" link -I "$jar" --manifest "$here/AndroidManifest.xml" -A "$w/assets" --java "$w/gen" \
  --version-code "$number" --version-name "$version" --min-sdk-version 26 --target-sdk-version 34 -o "$w/app.apk" "$w/res.zip"
# Reads the PC's code. From Maven Central, and only if it is exactly this one.
zxing=$w/zxing.jar
cp "${ZXING:-/nowhere}" "$zxing" 2>/dev/null || curl -sSf --retry 4 -o "$zxing" https://repo1.maven.org/maven2/com/google/zxing/core/3.5.3/core-3.5.3.jar
echo "8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82  $zxing" | sha256sum -c --quiet
if [ -x "$tools/d8" ]; then
  javac -nowarn --release 11 -cp "$jar:$zxing" -d "$w/classes" "$here"/src/*.java $(find "$w/gen" -name R.java)
  "$tools/d8" --release --min-api 26 --lib "$jar" --output "$w/dex" $(find "$w/classes" -name '*.class') "$zxing"
else
  javac -nowarn --release 8 -cp "$jar:$zxing" -d "$w/classes" "$here"/src/*.java $(find "$w/gen" -name R.java)
  dalvik-exchange --dex --min-sdk-version=26 --output="$w/dex/classes.dex" "$w/classes" "$zxing"
fi
(cd "$w/dex" && zip -q "$w/app.apk" classes.dex)
# The shop itself, for a phone without a PC, from core.sh.
[ -z "$LIBS" ] || { cp -r "$LIBS" "$w/lib"; (cd "$w" && zip -qr -9 app.apk lib); }
"$tools/zipalign" -f 4 "$w/app.apk" "$w/out.apk"
[ -z "$KEY" ] || "$tools/apksigner" sign --ks "$KEY" --ks-pass "file:$PASS" --v4-signing-enabled false "$w/out.apk"
mv "$w/out.apk" "$out"
