# anyclash

一个同时适配 **mihomo、sing-box、Xray** 三个内核的代理客户端，覆盖 **Android、Windows、Linux**。

目标很简单：好看、快、配置看得见，并且不再有现有代理 App 里那些反人类的地方。

> 现在处于 M0 骨架阶段：三层架构都已能编译，统一配置能编译到三个内核并由真实内核校验通过，界面通过 Zig 共用层实时显示内核最终配置。还不能真正联网代理，见 [里程碑](docs/architecture.md#7-里程碑)。

| 概览 | 最终配置（Xray，含降级提示） |
|---|---|
| ![概览](docs/images/overview.png) | ![最终配置](docs/images/final-config.png) |

## 架构

```
Flutter 界面 ──dart:ffi──► libanyclash（Zig 共用层）──本地套接字──► anycore-{mihomo,singbox,xray}（Go，嵌入官方内核）
```

- **界面**：Flutter，一套代码三端，AOT 本机代码渲染。
- **共用层**：Zig，无运行时，C ABI。负责统一配置模型、三内核配置编译、订阅、进程管理、系统代理。
- **内核**：每个内核一个受控进程，官方源码原样编译进来，三者共用一套控制协议。

详见 [架构与技术选型](docs/architecture.md) 和 [内核控制协议](docs/protocol.md)。

## 目录

| 目录 | 内容 |
|---|---|
| `app/` | Flutter 界面 |
| `native/` | Zig 共用层 `libanyclash` 与调试命令行 `anyclash` |
| `kernels/` | Go 内核适配器：`bridge`（共用）与 `mihomo`、`singbox`、`xray` |
| `examples/` | 统一配置模型示例 |
| `scripts/` | 构建与校验脚本 |
| `docs/` | 设计文档 |

## 构建

需要 Zig 0.17.1、Go 1.26、Flutter 3.50（Linux 另需 `libgtk-3-dev`、`ninja-build`）。

```bash
# 共用层：测试并构建
cd native && zig build test && zig build -Drelease && cd ..

# 内核适配器（默认当前平台，输出到 dist/）
scripts/build-kernels.sh
scripts/build-kernels.sh windows amd64

# 端到端校验：统一模型 → 三个内核的原生配置 → 真实内核解析
scripts/check-configs.sh

# 界面（会自动打包已构建的 libanyclash）
cd app && flutter run -d linux
```

调试时可以直接用命令行查看某个内核会收到的配置：

```bash
native/zig-out/bin/anyclash compile sing-box examples/profile.json
```
