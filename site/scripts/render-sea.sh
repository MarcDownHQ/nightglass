#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source_file=${1:?Pass the absolute path to the original NPS Acadia coastal scenery MP4}
echo "3b9c2f22db35d66c279017e672c1b70413219ebff8064313fd651ea9416a9ac6  $source_file" | sha256sum --check

ffmpeg -v error -y -i "$source_file" -filter_complex '
  [0:v]split=3[coast][sunset][bay];
  [coast]trim=start_frame=325:end_frame=399,setpts=PTS-STARTPTS[a];
  [sunset]trim=start_frame=587:end_frame=629,setpts=PTS-STARTPTS[b];
  [bay]trim=start_frame=501:end_frame=577,setpts=PTS-STARTPTS[c];
  [a][b][c]concat=n=3:v=1:a=0,setpts=N/(24*TB),scale=1280:720:flags=lanczos[out]
' -map '[out]' -an -r 24 -c:v libx264 -preset slow -crf 24 -pix_fmt yuv420p -g 24 \
  -movflags +faststart public/sea.mp4
ffmpeg -v error -y -ss 3.5 -i public/sea.mp4 -frames:v 1 -c:v libwebp -quality 90 public/acadia.webp
