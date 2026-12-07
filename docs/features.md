# anyclash 功能全清单

本清单从三个内核自己的配置结构和控制接口逐项整理，不是照着别的客户端抄：mihomo 1.19.34 的 `config/config.go`、`rules/parser.go`、`adapter/parser.go`、`hub/route`；sing-box 1.14.8 的 `option/`、`constant/`；Xray 26.3.27 的 `infra/conf/` 与 `app/*/command`。

标记：**M** = mihomo，**S** = sing-box，**X** = Xray；「●」原生支持，「○」可以由 anyclash 降级实现或部分支持，「—」该内核没有。最后一列是界面上怎么做，原则是**每一项都有可视化编辑**，原始 YAML / JSON 只作为兜底视图。

里程碑：**M1** 能用，**M2** 好用（v0.1），**M3** 完整（v0.2），**M4** 高级。

## 1. 本机接入（入站）

| 功能 | M | S | X | 界面 | 里程碑 |
|---|---|---|---|---|---|
| 混合端口（HTTP + SOCKS5 共用） | ● | ● | ● | 设置 › 网络，端口占用时直接提示是谁占用 | M1 |
| 独立 HTTP、SOCKS 端口 | ● | ● | ● | 同上，默认收起 | M2 |
| 允许局域网，局域网白名单与黑名单 | ● | ● | ○ | 开关 + IP 段列表，显示本机局域网地址和二维码 | M1 |
| 入站认证（用户名密码、免认证网段） | ● | ● | ● | 表单 | M2 |
| TUN 虚拟网卡 | ● | ● | ● | 一个总开关，下面是分组好的高级项（见第 6 节） | M2 |
| 透明代理 redirect / tproxy（Linux） | ● | ● | ● | Linux 专属页，可一键写入 nftables 规则并在退出时撤销 | M3 |
| 端口转发 / 隧道（本地端口转发到远端） | ● | ● | ● | 「隧道」列表：本地端口 → 目标地址 → 经由哪个出口 | M3 |
| 多入站（额外监听器，如给局域网设备提供一个带密码的 SOCKS） | ● | ● | ● | 「监听器」列表，每个监听器可绑定独立规则 | M3 |
| 在本机开代理服务端（SS、VLESS、Trojan、Hysteria2、TUIC、AnyTLS、Mieru 等） | ● | ● | ● | 同上，按协议显示需要填的字段，生成分享链接和二维码 | M4 |
| 入站 TCP Fast Open、MPTCP | ● | ● | ● | 高级开关 | M3 |

## 2. 出站协议

| 协议 | M | S | X | 备注 |
|---|---|---|---|---|
| Shadowsocks（含 2022） | ● | ● | ● | |
| ShadowsocksR | ● | — | — | sing-box 1.6 起已移除 |
| SOCKS5 / HTTP(S) | ● | ● | ● | |
| VMess | ● | ● | ● | |
| VLESS（Vision、Reality、XHTTP） | ● | ● | ● | XHTTP 只有 Xray 与 mihomo 支持，界面会标出 |
| Trojan | ● | ● | ● | |
| Hysteria / Hysteria2（含端口跳跃） | ● | ● | ● | |
| TUIC v5 | ● | ● | — | |
| WireGuard（含多 peer、AmneziaWG 参数） | ● | ● | ● | |
| AnyTLS | ● | ● | — | |
| ShadowTLS | ○ | ● | — | mihomo 作为 SS 插件支持 |
| Snell | ● | ● | — | |
| SSH | ● | ● | — | |
| NaiveProxy | — | ● | — | |
| Tor | — | ● | — | |
| Mieru、Sudoku、ShadowQUIC、TrustTunnel、MASQUE | ● | — | — | |
| OpenVPN 客户端 | ● | ● | — | |
| OpenConnect | — | ● | — | |
| Tailscale、ZeroTier、EasyTier 组网 | ● | ○ | — | sing-box 只有 Tailscale |
| DNS 出站、直连、拒绝 | ● | ● | ● | |

sing-box 的 NaiveProxy、OpenConnect、OpenVPN、Tailscale、Cloudflare 隧道都要在编译时打开对应标签，anycore-singbox 会全部打开；NaiveProxy 依赖 Cronet，体积较大，作为可选下载。

**传输层**：WebSocket、gRPC、HTTP/2、HTTPUpgrade、QUIC（三个内核都有）；XHTTP、mKCP、raw 伪装头（Xray）；early data、多路复用 smux / yamux / h2mux 与 TCP Brutal（M、S）、UDP over TCP（M、S）。

**TLS 与伪装**：SNI、ALPN、跳过证书验证、证书固定、uTLS 指纹、Reality、ECH（三个内核）；TLS 分片与记录分片（S、X）；Xray freedom 的 fragment 与 noise；mihomo 全局客户端指纹。

**拨号选项**：前置代理 / 链式代理（M `dialer-proxy`、S `detour`、X `dialerProxy`）；绑定网卡、路由标记、TFO、MPTCP、Keep-Alive；sing-box 的网络策略（优先 Wi-Fi 或蜂窝、回退延迟）；Xray 的 happy eyeballs 与地址解析策略。

**界面**：节点编辑器按协议只显示相关字段，字段旁一句人话说明；分享链接、二维码双向转换；当前内核不支持的协议或字段直接标灰并说明原因。M1 覆盖主流协议，M3 覆盖全部。

## 3. 策略组与订阅源

| 功能 | M | S | X | 界面 | 里程碑 |
|---|---|---|---|---|---|
| 手动选择 | ● | ● | ○ | 点选节点 | M1 |
| 自动测速选最快（间隔、容差、懒测速） | ● | ● | ● | 组设置面板 | M1 |
| 故障转移（按顺序） | ● | ○ | ○ | 拖动排序 | M2 |
| 负载均衡（一致性哈希、轮询、粘性会话） | ● | — | ● | 策略下拉 + 一句说明 | M2 |
| Xray 均衡策略 random / leastPing / leastLoad / roundRobin 与 observatory、burstObservatory | — | — | ● | 同上 | M2 |
| 链式（relay，按顺序串联多个节点） | ● | ○ | ○ | 拖出一条链 | M2 |
| 按正则或关键词自动收纳节点（filter、exclude-filter、exclude-type、include-all） | ● | ○ | ○ | 输入条件时实时高亮会被收进来的节点 | M2 |
| 嵌套分组 | ● | ● | ○ | 组可以拖进组 | M2 |
| 切换节点时中断旧连接或保持 | ○ | ● | — | 开关 | M2 |
| 记住选择（重启后保持） | ● | ● | ○ | 默认开 | M1 |
| 订阅源（proxy-providers）：更新间隔、经代理更新、健康检查、过滤、批量覆写字段 | ● | ○ | ○ | 订阅页；S、X 由 anyclash 下载后展开 | M1 |

## 4. 规则

**匹配条件**（三个内核取并集，界面里统一成一个规则编辑器，当前内核不支持的条件标灰）：

| 条件 | M | S | X |
|---|---|---|---|
| 域名：完整、后缀、关键词、正则、通配符 | ● | ● | ● |
| GeoSite 分类 | ● | ● | ● |
| 目标 IP 段、GeoIP、IP 后缀、ASN、私有地址 | ● | ● | ● |
| 来源 IP 段、来源 GeoIP、来源 ASN | ● | ● | ● |
| 目标端口、来源端口、入站端口、端口范围 | ● | ● | ● |
| 网络（TCP / UDP）、协议嗅探结果（TLS、QUIC、BitTorrent 等） | ● | ● | ● |
| 进程名、进程路径（含正则、通配符） | ● | ● | ● |
| Android 应用包名、系统用户 UID | ● | ● | — |
| 入站类型、入站名称、入站用户 | ● | ● | ● |
| DSCP | ● | — | — |
| Wi-Fi 名称（SSID / BSSID）、网络类型（Wi-Fi、蜂窝、以太网）、按流量计费网络 | — | ● | — |
| 来源 MAC 地址、来源主机名（局域网设备） | — | ● | — |
| 当前 Clash 模式 | ● | ● | — |
| HTTP 头、VLESS 路由字段、自定义属性 | — | — | ● |
| 逻辑组合 AND / OR / NOT，子规则（sub-rules） | ● | ● | ○ |
| 规则集（内联、本地、远程；文本、二进制 mrs / srs） | ● | ● | ○ |

**动作**：走某个出口、拒绝（REJECT、DROP、回复空响应）、直连、劫持 DNS、仅嗅探、仅解析、返回预设 DNS 结果、修改目标地址或端口、指定该连接的 TLS 分片和网络策略（sing-box 的 route-options）、重新匹配（mihomo REMATCH）。

**界面**

- 规则列表：类型、内容、去向、今日命中次数；拖动排序；单条临时停用（mihomo 运行时 `PATCH /rules/disable`，其他内核热重载）。
- 规则编辑器：选条件类型后给出对应输入方式，GeoSite 分类可搜索、进程可从正在运行的程序里挑、IP 段校验格式；逻辑规则用缩进的树来搭。
- 规则测试：输入域名、IP、端口和进程，显示命中第几条、为什么、走哪个出口；Xray 直接调用 RoutingService 的 TestRoute。
- 从连接页一键生成规则：「以后这个域名都直连」。
- 规则集管理：来源、格式、条目数、更新时间、经由哪个出口下载，支持把文本规则编译成二进制格式。
- GeoIP / GeoSite / ASN 数据：来源地址、自动更新间隔、立即更新（mihomo `POST /configs/geo`）。

里程碑：基础规则与测试 M2，逻辑规则、子规则、规则集编辑 M3。

## 5. DNS

| 功能 | M | S | X | 界面 | 里程碑 |
|---|---|---|---|---|---|
| 上游类型：UDP、TCP、DoT、DoH、DoQ、DoH3、DHCP、系统 | ● | ● | ● | 上游列表，地址粘贴后自动识别类型 | M2 |
| mDNS、Tailscale DNS | — | ● | — | 同上 | M4 |
| fake-ip（地址池、过滤名单、TTL、IPv6 池）与真实 IP 模式 | ● | ● | ● | 模式二选一，每个模式一句话讲清代价 | M2 |
| 按域名分流上游（nameserver-policy / DNS 规则 / servers.domains） | ● | ● | ● | 「这些域名用这个上游」列表 | M2 |
| 代理节点域名专用上游、直连专用上游 | ● | ○ | ○ | 同上 | M2 |
| 回退上游与回退过滤（GeoIP、IP 段、域名） | ● | ○ | ● | 高级 | M3 |
| 期望 IP / 排除 IP（防污染） | ○ | ● | ● | 高级 | M3 |
| hosts、使用系统 hosts | ● | ● | ● | 表格编辑 | M2 |
| 缓存算法与大小、过期缓存继续服务、并发查询 | ● | ● | ● | 高级 | M3 |
| ECS（客户端子网） | ○ | ● | ● | 高级 | M3 |
| DNS 规则动作：拒绝、返回预设结果 | ○ | ● | — | 规则编辑器复用 | M3 |
| 本地 DNS 监听 | ● | ● | ● | 端口 | M2 |
| DNS 查询工具（经内核查询并显示走了哪个上游） | ● | ○ | ○ | 诊断页 | M2 |
| 清空 DNS 缓存、清空 fake-ip 映射 | ● | ● | ○ | 一个按钮 | M2 |

界面里有一张 DNS 流程图：查询 → 命中哪条策略 → 用哪个上游 → 是否经代理，改哪个环节就点哪里。

## 6. TUN

| 功能 | M | S | X | 里程碑 |
|---|---|---|---|---|
| 网络栈：system、gVisor、mixed | ● | ● | ○ | M2 |
| 自动路由、严格路由、自动识别出口网卡 | ● | ● | ○ | M2 |
| DNS 劫持 | ● | ● | ○ | M2 |
| MTU、GSO、端点无关 NAT、UDP 超时 | ● | ● | ○ | M3 |
| 路由包含 / 排除地址与地址集 | ● | ● | ○ | M3 |
| 包含 / 排除网卡 | ● | ● | ○ | M3 |
| 包含 / 排除 UID、Android 用户、应用包名 | ● | ● | ○ | M2（Android 分应用代理） |
| 包含 / 排除 MAC 地址、端口范围 | ● | ● | — | M4 |
| Linux auto-redirect（nftables）、iproute2 表与规则编号、网络命名空间 | ● | ● | — | M3 |
| 外部传入 TUN 文件描述符（Android VpnService） | ● | ● | ● | M1 |

## 7. 嗅探

| 功能 | M | S | X | 里程碑 |
|---|---|---|---|---|
| HTTP、TLS、QUIC | ● | ● | ● | M2 |
| DNS、STUN、BitTorrent、DTLS、SSH、RDP、NTP | — | ● | ○ | M3 |
| 用嗅探到的域名覆盖目标 | ● | ● | ● | M2 |
| 强制嗅探域名、跳过域名、跳过来源 / 目标地址、端口白名单 | ● | ○ | ● | M3 |
| 只用于路由、不改目标（routeOnly） | ○ | ● | ● | M3 |
| 对纯 IP 连接也嗅探 | ● | ● | ● | M3 |

## 8. 运行中控制（内核接口）

anyclash 不让用户碰这些接口，但界面上的每个按钮都对应到内核原生能力：

| 能力 | mihomo | sing-box | Xray |
|---|---|---|---|
| 切换节点、测单个节点 / 整组延迟 | `/proxies`、`/group/{name}/delay` | Clash API 兼容层 | 重载 |
| 更新订阅源、健康检查 | `/providers/proxies` | — | — |
| 更新规则集 | `/providers/rules` | 重载 | 重载 |
| 列出与关闭连接 | `/connections` | Clash API | — |
| 实时流量、内存、日志 | `/traffic`、`/memory`、`/logs` | Clash API | StatsService、LoggerService |
| 按出口 / 入站 / 用户统计流量与在线用户 | 连接汇总 | V2Ray API | StatsService |
| 运行时增删入站、出站、用户 | — | — | HandlerService |
| 运行时增删路由规则、改均衡器目标、测路由 | `PATCH /rules/disable` | — | RoutingService |
| 出站健康状态 | 健康检查 | URLTest 历史 | ObservatoryService |
| 改模式、日志级别、端口而不重启 | `PATCH /configs` | Clash API 模式 | — |
| DNS 查询、清缓存、清 fake-ip | `/dns/query`、`/cache/*/flush` | 缓存文件 | — |
| 更新 GeoIP / GeoSite | `POST /configs/geo` | 远程规则集 | — |
| 持久化选择、fake-ip、拒绝缓存 | profile.store-* | cache_file | — |

## 9. 系统集成

| 功能 | 平台 | 里程碑 |
|---|---|---|
| 系统代理（含绕过列表、PAC），退出和崩溃后自动恢复 | Windows、Linux（GNOME、KDE） | M1 |
| TUN，一次授权后不再弹权限 | 三端 | M2 |
| 分应用代理：全部 / 绕过所选 / 仅代理所选，改动热更新 | Android | M2 |
| 查找进程（关闭、按需、总是） | 三端 | M2 |
| 托盘：开关、切模式、切节点、看速率 | Windows、Linux | M3 |
| 快捷设置磁贴、桌面小组件、通知栏切节点 | Android | M3 |
| 全局快捷键、命令面板 | Windows、Linux | M3 |
| 开机自启、关闭窗口后台继续 | 三端 | M2 |
| 按网络自动切换（某个 Wi-Fi 下直连、蜂窝下走代理） | 三端 | M3 |
| NTP 校时（时间不准时协议握手会失败） | 三端 | M3 |
| 睡眠唤醒、网络切换后自动重建 TUN 与 DNS | 三端 | M2 |

## 10. 订阅与配置管理

- 导入：订阅链接、单个或批量分享链接、二维码、文件拖入、剪贴板自动识别；自动识别 Clash、sing-box、Xray、Base64、SIP008 格式。M1
- 订阅更新：间隔、User-Agent、经当前代理更新、读取流量与到期信息（`subscription-userinfo`）、失败原因说人话。M1
- 覆写：端口、规则、分组、DNS、节点字段批量改写，每项可单独开关，订阅更新不会冲掉；改动前后可以看差异。M2
- 原始视图：任何配置都能切到 YAML / JSON 原文，和可视化编辑双向同步，校验错误定位到行。M2
- 原生配置直通：直接给某个内核喂原生配置，anyclash 只负责启动与监控。M2
- 历史与撤销、导出与备份（加密文件、WebDAV）。M2 / M3
- 内核按需下载、校验、升级、回退；显示每个内核对当前配置的支持情况。M1

## 11. 观察与诊断

- 概览：连接状态、出口链路、出口 IP 与地区、实时速率、今日流量、订阅余量。M1
- 连接：目标、嗅探到的域名、进程、命中规则、出口链路、速率、时长；筛选、搜索、暂停、关闭；已关闭的保留 10 分钟。M2
- 日志：三个内核的日志统一格式，按级别和连接聚合，可导出原始日志。M1
- 流量统计：按出口、应用、日期汇总，长期保存在本地。M3
- 测速：延迟（三种测速地址可选）、下载速度、按地区批量测。M1 / M3
- 诊断：DNS 查询、路由测试、DNS 泄漏检查、内核内存、一键导出诊断包（自动去掉密码和订阅链接）。M3

## 12. 高级与服务（M4）

- sing-box：Tailscale、WireGuard 端点组网，DERP 中继，resolved 服务，SSM API（管理 SS 服务端用户），ACME 自动证书，Cloudflare 隧道。
- mihomo：TUIC 服务端、iptables 透明代理、外部控制器与网页面板。
- Xray：反向代理（reverse 桥接）、metrics、FakeDNS 地址池、按用户的策略等级（缓冲区、超时）。
