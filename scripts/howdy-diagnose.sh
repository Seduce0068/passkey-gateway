#!/usr/bin/env bash
# 顔認証カメラの簡易診断（非root）: IR/RGBフレーム取得 + 顔検出 + 明るさ
set -uo pipefail
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
echo "== howdy camera diagnose =="
for dev in /dev/video0 /dev/video2; do
  [ -e "$dev" ] || continue
  fmt=$(v4l2-ctl -d "$dev" --list-formats 2>/dev/null | grep -m1 -oE "'[A-Z0-9]+'" | tr -d "'")
  echo "-- $dev ($fmt)"
  if timeout 20 ffmpeg -hide_banner -loglevel error -y -f v4l2 -i "$dev" -frames:v 1 "$tmp/$(basename "$dev").png" 2>/dev/null; then
    python3 - "$tmp/$(basename "$dev").png" "$dev" <<'PY'
import sys
try:
    from PIL import Image
    import numpy as np, dlib
    p=sys.argv[1]; arr=np.array(Image.open(p).convert('L'))
    faces=dlib.get_frontal_face_detector()(arr, 1)
    print(f"   平均輝度={arr.mean():.1f} 最大={arr.max()} 顔候補={len(faces)}")
except Exception as e:
    print("   解析失敗:", e)
PY
  else
    echo "   フレーム取得失敗"
  fi
done
echo "== 目安 =="
echo "  顔候補0 → カメラが顔を向いていない/照明不足。howdy testで位置調整。"
echo "  平均輝度が著しく低い → 室内を明るくするかdark_threshold調整。"
