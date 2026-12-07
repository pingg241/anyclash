# anyclash 架构与技术选型

> 状态：M0（骨架）。本文是后续开发的依据，标注「待定」的地方需要项目负责人拍板。

## 1. 一页纸结论

anyclash 是一个同时适配 **mihomo、sing-box、Xray** 三个内核的代理客户端，覆盖 **Android、Windows、Linux**。

```
┌──────────────────────────── 界面进程 ────────────────────────────┐
│  Flutter（Dart，AOT 编译为本机代码，Impeller 渲染）               │
│        │ dart:ffi（同步调用，零拷贝，无平台通道）                  │
│  libanyclash（Zig，无运行时，C ABI，约 250 KB）                    │
│   统一配置模型 · 三内核配置编译 · 订阅解析 · 配置存储与撤销         │
│   内核进程管理 · 控制协议客户端 · 系统代理 · 崩溃恢复              │
└───────────────┬──────────────────────────────────────────────────┘
                │ 本地套接字 · JSON Lines 控制协议（docs/protocol.md）
┌───────────────┴──────── 内核进程（每个内核一个，同时只跑一个）──────┐
│  anycore-mihomo │ anycore-singbox │ anycore-xray                    │
│  Go：官方内核源码原样编译进来 + 共用的 kernels/bridge（约 300 行）  │
└──────────────────────────────────────────────────────────────────┘
平台层（各自原生）：Android VpnService（Kotlin）· Windows wintun + 服务 · Linux CAP_NET_ADMIN
```

四个关键决定：

1. **界面用 Flutter，一套代码三端**：一致的设计语言，本机代码渲染，不是 WebView。
2. **共用层用 Zig**（采纳你的建议）：它在界面进程里，没有 GC 和运行时，用 C ABI 同时服务 Dart 和 Kotlin。
3. **内核各自原生嵌入**：每个内核由官方 Go 源码直接编译进一个独立的受控进程，不翻译、不魔改、不跑三合一大杂烩。
4. **一份统一配置，编译到三个内核**：切换内核不丢配置；内核实际收到的配置随时可见，表达不了的设置明确提示，绝不静默丢弃。

## 2. 调研

### 2.1 现有客户端

| 客户端 | 技术栈 | 内核 | 可借鉴 | 常被吐槽的地方 |
|---|---|---|---|---|
| Clash Verge Rev | Tauri（Rust + WebView） | mihomo | 功能全、配置覆写 | 卡死闪退；关机时开着代理，下次开机断网；睡眠唤醒后 TUN 下 DNS 失效；重启后 TUN 被关；订阅时常更新失败；窗口关了 WebView2 仍占约 8% CPU |
| FlClash | Flutter | mihomo（嵌入） | Android 体验、Material 风格 | Windows 上 TUN 与全局模式不稳；订阅更新失败；托盘图标总被藏起 |
| Hiddify | Flutter | sing-box（+ Xray 出站） | 一键导入、上手简单 | 过度简化，最终配置不可见，高级用户无从下手 |
| v2rayN | Avalonia / WPF | Xray、sing-box、mihomo | 多内核切换 | 界面拥挤，路由设置难懂，Windows 味重 |
| NekoBox | Qt / Kotlin | sing-box | 多协议、分组 | 设置项繁多，新手难上手 |
| GUI.for.Cores | Wails（Go + WebView） | mihomo、sing-box | 插件化 | 偏极客，配置即界面 |

Clash Verge Rev 与 FlClash 两行取自 V2EX 上的用户讨论，其余是对其界面与交互的评估。

共性结论：痛点几乎都不在内核，而在**状态管理**（系统代理残留、TUN 状态丢失、订阅覆盖改动）和**可见性**（配置是黑盒、错误说不清）。界面框架本身不是问题，Flutter 客户端难看是设计问题。

### 2.2 三个内核的集成要点（以本仓库锁定版本实测）

| | mihomo 1.19.34 | sing-box 1.14.8 | Xray 26.3.27 |
|---|---|---|---|
| 作为 Go 库嵌入 | `hub/executor`，进程级全局状态 | `box.New`，实例化 | `core.New`，实例化 |
| 配置格式 | YAML（JSON 也能读） | JSON | JSON |
| 热重载 | `ApplyConfig` 增量替换 | 重建实例 | 重建实例 |
| 接收外部 TUN fd | `tun.file-descriptor` | 实现 `adapter.PlatformInterface.OpenInterface` | 环境变量 `xray.tun.fd` |
| 流量统计 | `statistic.DefaultManager` | `Router().AppendTracker` 计数 | `stats` + `policy.system` |
| 规则数据 | GeoIP/GeoSite 数据文件 | 远程 rule-set（.srs） | geoip.dat / geosite.dat |
| 适配器编译体积（linux/amd64，-s -w） | 69 MB（gzip 24 MB） | 43 MB（gzip 15 MB） | 30 MB（gzip 11 MB） |

三个内核的依赖树互相冲突（quic-go、gVisor、sing 系列库版本各不相同，mihomo 还用的是 metacubex 分叉），**不能编进同一个 Go 程序**，也不能在一个进程里加载多个 Go 动态库（每个都带自己的运行时）。这直接决定了「一个内核一个进程」。

## 3. 关键选型与取舍

### 3.1 界面：Flutter（推荐）

| 方案 | 优点 | 缺点 |
|---|---|---|
| **Flutter**（推荐） | 一套设计系统三端一致；AOT 本机代码 + Impeller；Linux（GTK）与 Windows 支持成熟；`dart:ffi` 直连 Zig，无平台通道开销 | 桌面原生控件感需要自己打磨 |
| 各平台原生（Compose + WinUI 3 + GTK4） | 最「原生」 | 工作量约三倍，三端体验必然走样 |
| Compose Multiplatform | Android 原生 | 桌面跑在 JVM 上，常驻内存数百 MB、启动慢 |
| Tauri / Wails / Electron | Web 生态 | WebView 常驻开销（上面 Verge 的问题），Linux WebKitGTK 性能差 |
| Qt / QML、Slint | 性能好 | Android 体验弱或生态太新，设计迭代慢 |

「各自原生实现」我的理解是：**内核原生嵌入**、**系统集成按平台原生写**（VpnService、wintun、netlink），界面则用一套编译到本机代码的 Flutter。如果你指的是三端各写一套原生界面，见第 9 节。

### 3.2 共用层：Zig（采纳）

你建议共用层用 Zig。评估后结论是**合适，并且比 Go 或 Rust 更合适这个位置**，前提是边界划清楚：

**放在 Zig 里的**（与内核无关、每个平台都要、要求轻快的部分）

- 统一配置模型、校验、编译到三个内核（本 PR 已实现骨架）
- 订阅下载与解析：分享链接、Base64、Clash YAML、sing-box JSON（YAML 解析用 Zig 直接编译的 C 库 libfyaml）
- 配置存储：原子写入、历史版本与撤销
- 桌面上的内核进程管理、崩溃重启、控制协议客户端
- 系统代理设置与崩溃恢复（Windows WinINet、Linux GNOME/KDE）
- 桌面特权助手 `anyclash-helper`（同一份 Zig 代码编出的小可执行文件，见 3.5）

**不放在 Zig 里的**

- 任何内核功能：内核永远是官方 Go 代码，Zig 不重写协议
- 界面：Flutter
- Android 系统 API：Kotlin 薄层（VpnService、通知、快捷设置磁贴）

**边界与 FFI**

| 边界 | 方式 | 说明 |
|---|---|---|
| Dart ⇄ Zig | `dart:ffi` 调 C ABI | 同步调用；跨边界一律 UTF-8 JSON，ABI 只有少数几个函数（见 `native/include/anyclash.h`）；事件用 `NativeCallable.listener` 回推 |
| Kotlin ⇄ Zig | JNI 调同一个 C ABI | Android 上 VpnService 拿到 fd 后交给 Zig |
| Zig ⇄ Go 内核 | 进程边界 + 本地套接字 | JSON Lines 控制协议；Android 上 TUN fd 用 `SCM_RIGHTS` 传递 |

**为什么不是 Go 做共用层**：Go 编成动态库加载进界面进程，会多一个带 GC 的运行时和信号处理，且一个进程只能安全加载一个 Go 动态库。Zig 没有运行时，`libanyclash.so` 当前只有约 250 KB。

**为什么不是 Rust**：Rust 生态更成熟（serde、tokio），是同样稳妥的选择。选 Zig 是因为：C 互操作零成本（直接编译 C 依赖）、交叉编译一条命令覆盖 Android/Windows/Linux（本 PR 已验证 `aarch64-linux-android` 与 `x86_64-windows-gnu`）、产物极小、编译快，而这一层体量小、边界清楚，用不上 Rust 的大型生态。

**风险与对策**：Zig 尚未 1.0，标准库每个版本都有破坏性改动（这次从文档写法迁到 0.17 就碰到构建 API 改名）。对策是锁定版本（`build.zig.zon` 与 CI 都固定 0.17.1）、标准库只用窄面（内存、JSON、文件、HTTP），升级 Zig 作为独立的 PR 处理。

### 3.3 内核集成：每个内核一个受控进程

```
kernels/
  bridge/    共用：进程入口、控制协议、流量推送、fd 接收（不依赖任何内核）
  mihomo/    anycore-mihomo：实现 bridge.Kernel 的约 60 行
  singbox/   anycore-singbox
  xray/      anycore-xray
```

每个目录是独立的 Go module，各自锁定内核版本，依赖互不干扰。对比过的其他方案：

- **直接跑官方二进制，用各自的 REST/gRPC API 控制**：三套 API 风格迥异（mihomo REST、sing-box Clash API、Xray gRPC），统计口径不一，TUN fd 交接做不到统一。
- **三合一 Go 程序**：依赖冲突，编不出来。
- **gomobile**：一个 App 只能有一个 gomobile AAR，三个内核放不下。

嵌入的好处：内核原样运行（性能就是内核本身的性能），而界面看到的是**同一套控制协议**，流量统计直接读内核内部计数器，不经过任何 HTTP API。

**Android 的特别处理**：桌面上内核是独立可执行文件；Android 上把同一份适配器编成 `c-shared` 动态库，在独立的 `:core` 服务进程里 `System.loadLibrary` 加载（一个进程只有一个 Go 运行时），切换内核时重启该进程。这样不需要从 APK 里执行二进制，TUN fd 也在进程内直接交给内核。

### 3.4 统一配置模型

界面只编辑一份统一模型（`native/src/model.zig`，JSON 表示见 `examples/profile.json`），由共用层编译成内核原生配置：

```
订阅（只提供节点）──┐
我的节点 ──────────┼─→ 统一模型 ──编译──→ mihomo YAML / sing-box JSON / Xray JSON
我的分组与规则 ─────┤         │
设置（模式、端口…）─┘         └─→ 「最终配置」页：原文可看可复制 + 降级提示
```

原则：

- **订阅只是节点来源**。用户自己的分组、规则、设置单独保存，更新订阅只替换节点，永远不覆盖用户改动。
- **编译是纯函数**，微秒级，界面每次编辑后都可以重新编译并预览。
- **能力差异显式化**：某个内核表达不了的语义，编译器给出降级方案和一句人话提示，界面显示在「最终配置」顶部。例如 Xray 没有手动选择组，就固定为当前选中节点，切换时热重载。
- **原生配置直通**（M2）：高级用户可以直接给某个内核喂原生配置，界面只做监控，不被统一模型限制。

能力矩阵（会随 M1 实测扩充）：

| 统一模型语义 | mihomo | sing-box | Xray |
|---|---|---|---|
| 手动选择组 | 原生 | 原生 selector | 降级：固定当前节点，切换时热重载 |
| 自动测速组 | 原生 url-test | 原生 urltest | balancer + observatory |
| 按顺序故障转移 | 原生 fallback | 降级：urltest | 降级：leastPing |
| 嵌套分组 | 支持 | 支持 | 降级：展开为叶子节点 |
| GeoIP / GeoSite 规则 | 数据文件 | 远程 rule-set，编译器自动生成 | 数据文件 |
| 拒绝作为兜底 | 支持 | 降级：直连 | 支持 |
| 三种出站模式 | 统一编译为规则，三内核行为一致 | 同左 | 同左 |

### 3.5 各平台的系统代理与 TUN

| 平台 | 系统代理 | TUN |
|---|---|---|
| Android | 不需要 | `VpnService.Builder` 建立后把 fd 交给内核；分应用代理用 `addAllowedApplication` / `addDisallowedApplication` |
| Windows | WinINet `InternetSetOption`，退出与崩溃后恢复 | 内核自带 wintun；需要管理员权限，由一次性安装的 `anyclash-helper` 服务代为启动内核，之后不再弹 UAC |
| Linux | GNOME `gsettings`、KDE `kwriteconfig`，并写环境变量提示 | 内核需要 `CAP_NET_ADMIN`：安装时由 `anyclash-helper`（systemd 单元或 polkit 一次授权）以该能力启动内核 |

`anyclash-helper` 只接受一种请求：「以某个内核运行某个配置文件」，只听当前登录用户的本地套接字，攻击面极小。

### 3.6 性能策略

- **数据面与界面分离**：关掉窗口就是退出界面进程，代理继续由内核进程承载；常驻内存只有内核本身。
- **共用层零运行时**：Zig 没有 GC，配置编译、订阅解析在微秒到毫秒级。
- **控制协议只推变化**：流量每秒最多一条，空闲时不推；连接列表推增量；息屏（Android）停止推送。
- **大列表虚拟化**：节点、连接、日志用惰性列表，几千个节点不卡。
- **测速在内核侧并发**：用内核自己的测速能力，结果逐个回推，不阻塞界面。
- **构建**：Go 用 `-trimpath -s -w`，Zig 用 ReleaseFast 并去符号，后续评估 Go PGO。

## 4. 功能清单与 MVP

**MVP（v0.1 = M1 + 桌面 TUN）**

- 订阅：URL、剪贴板、分享链接、二维码（Android）导入；自动更新，失败时经当前代理重试并说清原因，保留旧节点
- 节点：列表、分组、并发测速、一键切换
- 三种出站模式；三个内核一键切换
- 系统代理（桌面）、VPN（Android）、TUN（桌面，经 `anyclash-helper`）
- 概览：连接状态、当前出口、实时流量
- 「最终配置」页、日志页

**之后**：可视化规则编辑与命中测试、规则集管理、连接页、DNS 设置、按应用代理（Android）、配置历史与撤销、内核更新、托盘与全局快捷键、开机自启、备份与同步、多语言、Android 快捷设置磁贴。

## 5. 要规避的反人类设计

| 现状 | anyclash 的做法 |
|---|---|
| 更新订阅冲掉自己改的分组和规则 | 订阅只提供节点，用户设置独立保存 |
| 配置是黑盒，合并、覆写、脚本层层叠加 | 只有「订阅」和「我的设置」两层；最终配置原文随时可见 |
| 崩溃或关机后系统代理残留，开机断网 | 内核进程退出时恢复；下次启动先自检残留；助手服务兜底 |
| TUN 每次都要授权，重启后被关 | 一次性安装助手，状态持久化 |
| 睡眠唤醒后 DNS 失效 | 监听唤醒与网络切换，自动重建 TUN、刷新 DNS |
| 窗口关了还在后台吃 CPU | 界面进程直接退出，数据面独立 |
| Fake-IP、redir-host、stack 等术语劈头盖脸 | 安全默认值；术语收进「高级」，每项一句人话说明 |
| 几千个节点卡顿，测速时界面冻住 | 虚拟列表；测速在内核侧并发、逐个回推 |
| 订阅更新失败只说「失败」 | 说清是 DNS、证书、403 还是格式问题，并自动经代理重试 |
| 改个设置要重启内核、断线 | mihomo 增量热重载；其他内核快速重建，系统代理不抖动 |
| 规则优先级看不懂 | 命中测试：输入域名或 IP，立即显示命中哪条规则、走哪个出口 |
| 添加单个节点很难 | 粘贴分享链接或扫码，一步加入「我的节点」 |
| 切换内核就要换一套配置 | 统一模型，切换只是重新编译；不支持的项明确列出 |
| 设置散落、开关成堆 | 分层：常用 / 网络 / 高级，并可搜索 |
| 日志刷屏不可读 | 结构化日志，默认只显示警告以上，按连接聚合 |
| Android 耗电 | 息屏停推送、无轮询；通知栏可直接切节点和断开 |

## 6. 目录结构

```
anyclash/
├─ app/                  Flutter 界面（android/ linux/ windows/ lib/）
├─ native/               Zig 共用层 libanyclash 与命令行 anyclash
│  ├─ include/anyclash.h C ABI
│  └─ src/               model · compile · emit/{mihomo,singbox,xray} · yaml · root(C ABI) · cli
├─ kernels/              Go 内核适配器
│  ├─ bridge/            共用：入口、控制协议、fd 接收
│  └─ mihomo/ singbox/ xray/
├─ examples/             统一模型示例
├─ docs/                 本文档、控制协议
├─ scripts/              构建与校验脚本
└─ .github/workflows/    CI
```

## 7. 里程碑

| 里程碑 | 内容 | 完成标志 |
|---|---|---|
| **M0 骨架**（本 PR） | 三层骨架可编译；统一模型能编译到三个内核并由真实内核校验；界面经 FFI 显示最终配置 | CI 全绿 |
| **M1 能用** | 订阅导入与解析、节点与测速、桌面系统代理、Android VPN、三内核启停与切换、实时流量、日志 | 三端日常可用 |
| **M2 好用** | 桌面 TUN 与助手服务、规则编辑与命中测试、连接页、DNS、按应用代理、撤销、原生配置直通 | 发布 v0.1 |
| **M3 精致** | 托盘与快捷键、开机自启、备份同步、多语言、磁贴、动效打磨 | 发布 v0.2 |

## 8. 许可证

mihomo 与 sing-box 是 GPL-3.0（sing-box 另有附加条款），Xray 是 MPL-2.0。内核编译进 anycore 适配器后，分发的程序需要遵守 GPL-3.0。建议整个仓库采用 **GPL-3.0-or-later**（待定，本 PR 未添加 LICENSE 文件）。

## 9. 待定事项

1. **界面方案**：Flutter 一套代码（推荐），还是三端各写原生界面（工作量约三倍）。
2. **Zig 共用层**：按 3.2 的边界采用（推荐），锁定 0.17.1。
3. **许可证**：GPL-3.0-or-later（推荐）。
4. **Android 安装包**：三个内核全部内置（arm64 压缩后约 50 MB），还是默认只带一个、其他首次切换时下载。
5. **macOS / iOS**：架构已预留（Zig 与 Flutter 都支持），是否进入规划。
