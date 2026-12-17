#!/usr/bin/env bash
set -Eeuo pipefail

# ratch-job 单机 Docker 部署脚本
# 可选环境变量：IMAGE、CONTAINER_NAME、DATA_DIR、API_PORT、CONSOLE_PORT、GRPC_PORT
IMAGE="${IMAGE:-qingpan/ratchjob:stable}"
CONTAINER_NAME="${CONTAINER_NAME:-ratchjob}"
DATA_DIR="${DATA_DIR:-./data}"
API_PORT="${API_PORT:-8725}"
CONSOLE_PORT="${CONSOLE_PORT:-8825}"
GRPC_PORT="${GRPC_PORT:-8925}"

if ! command -v docker >/dev/null 2>&1; then
  echo "错误：未找到 docker，请先安装 Docker。" >&2
  exit 1
fi

mkdir -p "$DATA_DIR"

if docker container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
  echo "停止并移除旧容器：$CONTAINER_NAME"
  docker rm -f "$CONTAINER_NAME"
fi

echo "拉取镜像：$IMAGE"
docker pull "$IMAGE"

echo "启动容器：$CONTAINER_NAME"
docker run -d \
  --name "$CONTAINER_NAME" \
  --restart unless-stopped \
  -p "${API_PORT}:8725" \
  -p "${CONSOLE_PORT}:8825" \
  -p "${GRPC_PORT}:8925" \
  -v "$(cd "$DATA_DIR" && pwd):/io:rw" \
  -e RATCH_HTTP_API_PORT=8725 \
  -e RATCH_XXL_DEFAULT_ACCESS_TOKEN="${RATCH_XXL_DEFAULT_ACCESS_TOKEN:-default_token}" \
  -e DEFAULT_XXL_JOB_ADMIN_PREFIX_PATH=/xxl-job-admin \
  "$IMAGE"

echo "部署完成。控制台地址：http://127.0.0.1:${CONSOLE_PORT}/"
echo "查看日志：docker logs -f ${CONTAINER_NAME}"
