#!/bin/sh
# Builds assets/arnis-live.jar with javac and jar (Java 21 or newer).
# API_CP: the Paper or Leaf API jar and its libraries, colon separated, e.g. the jars under a
# server's libraries/ folder.
set -eu
cd "$(dirname "$0")"
: "${API_CP:?set API_CP to the Paper or Leaf API jar and its libraries}"
out=$(mktemp -d)
javac --release 21 -Xlint:deprecation -encoding UTF-8 -cp "$API_CP" -d "$out" src/arnis/live/*.java
cp plugin.yml config.yml "$out"
# A fixed date, so the same sources give the same jar.
jar --create --date=2026-01-01T00:00:00Z --file ../../assets/arnis-live.jar -C "$out" .
rm -rf "$out"
