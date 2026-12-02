#!/usr/bin/env bash
# opencode.jsonc の平文apiKeyを {env:OPENCODE_API_KEY} へ移行（既定は乾燥実行）
# 秘密値は表示せず、600のenvファイルへ退避する。--apply で実行。
set -euo pipefail
apply=0; [ "${1:-}" = "--apply" ] && apply=1
cfg="$HOME/.config/opencode/opencode.jsonc"
envf="$HOME/.config/opencode/opencode.key.env"
ts=$(date +%Y%m%d-%H%M%S)
[ -f "$cfg" ] || { echo "SKIP: $cfg なし"; exit 0; }
python3 - "$cfg" "$envf" "$apply" "$ts" <<'PY'
import json, pathlib, re, sys
cfg = pathlib.Path(sys.argv[1]); envf = pathlib.Path(sys.argv[2])
apply = sys.argv[3] == '1'; ts = sys.argv[4]
text = cfg.read_text()
m = re.search(r'"apiKey"\s*:\s*"([^"]+)"', text)
if not m:
    print('  apiKey: 既に置換済み、または該当なし'); sys.exit(0)
val = m.group(1)
if val.startswith('{env:'):
    print('  apiKey: 既にenv参照'); sys.exit(0)
print('  apiKey: 1件検出（値は非表示）')
if not apply:
    print('  乾燥実行のみ。--apply で: 600のenvファイルへ退避し {env:OPENCODE_API_KEY} へ置換')
    sys.exit(0)
backup = cfg.with_name(cfg.name + f'.bak-{ts}')
backup.write_text(text)
envf.write_text(f'export OPENCODE_API_KEY={json.dumps(val)}\n')
envf.chmod(0o600)
cfg.write_text(text.replace(m.group(0), '"apiKey": "{env:OPENCODE_API_KEY}"', 1))
print(f'  置換完了。env: {envf} (0600) / バックアップ: {backup}')
print('  次: シェルrcに以下を追加（値は表示しない）:')
print('    [ -f ~/.config/opencode/opencode.key.env ] && . ~/.config/opencode/opencode.key.env')
print('  反映にはopencodeセッションの再起動が必要。')
PY
