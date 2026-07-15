#!/bin/bash
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export DEVELOPER_DIR=/Library/Developer/CommandLineTools
command -v python3 >/dev/null 2>&1 || exit 0
f=$(python3 -c 'import json,sys; print(json.load(sys.stdin).get("tool_input",{}).get("file_path",""))' 2>/dev/null)
[ -z "$f" ] || [ ! -f "$f" ] && exit 0
case "$f" in
  *.rs)
    command -v rustfmt >/dev/null 2>&1 && rustfmt --edition 2024 "$f" 2>/dev/null
    ;;
  *.ts|*.tsx|*.js|*.jsx|*.css)
    p="$CLAUDE_PROJECT_DIR/demos/web/node_modules/.bin/prettier"
    [ -x "$p" ] && "$p" --write "$f" >/dev/null 2>&1
    ;;
esac
exit 0
