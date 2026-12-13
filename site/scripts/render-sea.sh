#!/usr/bin/env bash
set -euo pipefail
binary=$(mktemp)
trap 'rm -f "$binary"' EXIT
g++ -std=c++17 -O3 -ffast-math -fopenmp scripts/sea.cpp -lfftw3f -o "$binary"
OMP_NUM_THREADS=7 "$binary" | ffmpeg -loglevel error -y -f rawvideo -pix_fmt rgb24 -s 1920x224 -r 24 -i - \
  -vf scale=1536:180:flags=lanczos -threads 5 -c:v libx264 -preset slow -crf 23 -pix_fmt yuv420p -g 24 -movflags +faststart public/sea.mp4
