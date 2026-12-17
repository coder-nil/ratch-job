#!/usr/bin/env bash
set -euo pipefail

# 从项目根目录启动，确保程序能读取项目的 .env 和相对数据路径。
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

if ! command -v cargo >/dev/null 2>&1; then
  cargo_bin="${CARGO_HOME:-$HOME/.cargo}/bin"
  if [[ ! -x "$cargo_bin/cargo" ]]; then
    printf '%s\n' '未找到 Cargo，请先安装 Rust 工具链：https://rustup.rs/' >&2
    exit 127
  fi
  export PATH="$cargo_bin:$PATH"
fi

# Cargo 会增量编译，并将脚本参数原样传给程序。
exec cargo run --bin ratchjob -- "$@"
