#!/usr/bin/env bash
set -Eeuo pipefail

# 在 Debian/Ubuntu Linux 物理机上编译并安装 ratch-job systemd 服务。
# 用法：sudo ./deploy-linux.sh [源码目录]

APP_NAME="ratchjob"
INSTALL_DIR="${RATCH_INSTALL_DIR:-/opt/ratchjob}"
SERVICE_USER="${RATCH_SERVICE_USER:-ratchjob}"
SOURCE_DIR="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"

if [[ "${EUID}" -ne 0 ]]; then
  echo "请使用 sudo 运行：sudo $0 [源码目录]" >&2
  exit 1
fi

if [[ ! -f "$SOURCE_DIR/Cargo.toml" ]]; then
  echo "错误：$SOURCE_DIR 中未找到 Cargo.toml。请传入 ratch-job 源码目录。" >&2
  exit 1
fi

if ! command -v apt-get >/dev/null 2>&1; then
  echo "错误：此脚本目前支持 Debian/Ubuntu（需要 apt-get）。" >&2
  exit 1
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y build-essential pkg-config libssl-dev curl ca-certificates

if ! command -v cargo >/dev/null 2>&1; then
  if [[ -n "${SUDO_USER:-}" && "$SUDO_USER" != root ]]; then
    RUST_HOME="$(getent passwd "$SUDO_USER" | cut -d: -f6)/.cargo"
  else
    RUST_HOME="/root/.cargo"
  fi
  if [[ ! -x "$RUST_HOME/bin/rustup" ]]; then
    echo "安装 Rust 工具链到 $RUST_HOME"
    export CARGO_HOME="$RUST_HOME"
    export RUSTUP_HOME="${RUSTUP_HOME:-${RUST_HOME%/.cargo}/.rustup}"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  fi
  export PATH="$RUST_HOME/bin:$PATH"
fi

if ! id "$SERVICE_USER" >/dev/null 2>&1; then
  useradd --system --home-dir "$INSTALL_DIR" --shell /usr/sbin/nologin "$SERVICE_USER"
fi

mkdir -p "$INSTALL_DIR/data"
chown "$SERVICE_USER":"$SERVICE_USER" "$INSTALL_DIR/data"

if [[ -f "$SOURCE_DIR/.env" && "$SOURCE_DIR/.env" != "$INSTALL_DIR/.env" ]]; then
  install -o "$SERVICE_USER" -g "$SERVICE_USER" -m 600 "$SOURCE_DIR/.env" "$INSTALL_DIR/.env"
fi

 echo "编译 ratch-job..."
(
  cd "$SOURCE_DIR"
  cargo build --release --locked
)
install -o root -g root -m 755 "$SOURCE_DIR/target/release/$APP_NAME" "$INSTALL_DIR/$APP_NAME"

cat > /etc/systemd/system/${APP_NAME}.service <<EOF
[Unit]
Description=ratch-job distributed job scheduler
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=$SERVICE_USER
Group=$SERVICE_USER
WorkingDirectory=$INSTALL_DIR
Environment=RATCH_DATA_DIR=$INSTALL_DIR/data
Environment=RUST_LOG=info
ExecStart=$INSTALL_DIR/$APP_NAME
Restart=on-failure
RestartSec=5
LimitNOFILE=65536

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now "$APP_NAME"
systemctl --no-pager --full status "$APP_NAME" || true

echo "部署完成。控制台默认地址：http://<服务器IP>:8825/"
echo "API 端口：8725；控制台端口：8825；集群 gRPC 端口：8925。"
echo "数据目录：$INSTALL_DIR/data"
echo "日志查看：sudo journalctl -u $APP_NAME -f"
echo "提示：如需从外网访问，请按需配置防火墙；不要将集群端口暴露给不可信网络。"
