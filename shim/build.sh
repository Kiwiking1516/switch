#!/bin/sh
# Rebuild version.dll (needs mingw-w64: brew install mingw-w64). Only maintainers need this;
# the built file is committed and embedded into the app.
set -e
cd "$(dirname "$0")"
x86_64-w64-mingw32-gcc -shared -O2 -Wall -o version.dll version_ptrfix.c version.def -static-libgcc -luser32
