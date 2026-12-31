# syntax=docker/dockerfile:1
# 格间 GEJIAN（Rust 全栈版）
#   构建期：在容器里编译 Axum 服务端（前端 HTML + WASM 已预先编译并随仓库提交）
#   运行期：单个可执行文件，数据与照片落在挂载的 /data
#
#   docker build -t gejian-rs .
#   docker run -d -p 8088:80 -v /volume1/docker/gejian/data:/data gejian-rs

FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release -p gejian-server --locked

FROM debian:bookworm-slim
COPY --from=build /app/target/release/gejian-server /usr/local/bin/gejian-server
ENV GEJIAN_DATA=/data \
    GEJIAN_BIND=0.0.0.0:80
VOLUME ["/data"]
EXPOSE 80
CMD ["gejian-server"]
