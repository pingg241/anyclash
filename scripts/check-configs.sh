#!/usr/bin/env bash
# 端到端校验：用 Zig 共用层把统一模型编译成三个内核的原生配置，
# 再交给真实内核自己的解析器校验。任何一个内核拒绝都算失败。
# 用法：scripts/check-configs.sh [anyclash 命令行路径] [anycore 目录] [统一模型 JSON]
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cli="${1:-$root/native/zig-out/bin/anyclash}"
bin="${2:-$root/dist/$(go env GOOS)-$(go env GOARCH)}"
profile="${3:-$root/examples/offline.json}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

check() {
  local kernel="$1" adapter="$2" file="$work/config.$1"
  "$cli" compile "$kernel" "$profile" >"$file"
  "$bin/anycore-$adapter" check -c "$file" >/dev/null
  echo "ok  $kernel"
}

check mihomo mihomo
check sing-box singbox
check xray xray
