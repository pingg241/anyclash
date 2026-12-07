#!/usr/bin/env bash
# 构建三个内核适配器。用法：scripts/build-kernels.sh [GOOS] [GOARCH] [输出目录]
# 默认构建当前平台，输出到 dist/<GOOS>-<GOARCH>/。
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
goos="${1:-$(go env GOOS)}"
goarch="${2:-$(go env GOARCH)}"
out="${3:-$root/dist/$goos-$goarch}"
ext=""; [[ "$goos" == windows ]] && ext=".exe"
mkdir -p "$out"

# 适配器目录 | 内核模块 | 构建标签 | 版本号注入位置
kernels=(
  "mihomo|github.com/metacubex/mihomo|with_gvisor|github.com/metacubex/mihomo/constant.Version"
  "singbox|github.com/sagernet/sing-box|with_gvisor,with_quic,with_dhcp,with_wireguard,with_utls,with_acme,with_clash_api|github.com/sagernet/sing-box/constant.Version"
  "xray|github.com/xtls/xray-core||"
)

for entry in "${kernels[@]}"; do
  IFS='|' read -r dir module tags version_var <<<"$entry"
  cd "$root/kernels/$dir"
  ldflags="-s -w -buildid="
  if [[ -n "$version_var" ]]; then
    version="$(go list -m -f '{{.Version}}' "$module")"
    ldflags+=" -X $version_var=${version#v}"
  fi
  echo "==> anycore-$dir ($goos/$goarch)"
  CGO_ENABLED=0 GOOS="$goos" GOARCH="$goarch" \
    go build -trimpath -tags "$tags" -ldflags "$ldflags" -o "$out/anycore-$dir$ext" .
done
ls -l "$out"
