# 内核控制协议（v1）

共用层（Zig）与内核进程（`anycore-*`）之间的协议。三个内核共用同一套协议，界面不需要知道当前是哪个内核。

## 传输

- 本地套接字：Linux、Android 为 Unix 域套接字；Windows 10 1803 起同样支持 `AF_UNIX`。
- 每条消息一行 UTF-8 JSON（JSON Lines）。单行上限 16 MB（配置可能较大）。
- 内核进程以 `anycore-<kernel> serve -socket <路径>` 启动，套接字文件只对当前用户可读写。

## 消息

```jsonc
// 请求
{"id": 1, "method": "start", "params": {...}}
// 应答（成功）
{"id": 1, "result": {...}}
// 应答（失败）
{"id": 1, "error": "人能看懂的原因"}
// 事件（服务端主动推送，没有 id）
{"event": "traffic", "data": {...}}
```

## 方法

| 方法 | 参数 | 结果 | 说明 |
|---|---|---|---|
| `hello` | 无 | `{"protocol":1,"kernel":"xray","version":"26.3.27"}` | 握手，比对协议主版本 |
| `check` | `{"config":"..."}` | 无 | 用内核自己的解析器校验，不启动监听 |
| `start` | `{"config":"...","workDir":"...","useTun":false}` | 无 | 启动或热重载。`useTun` 为 true 时，TUN fd 紧随这条消息以 `SCM_RIGHTS` 发送（仅类 Unix） |
| `stop` | 无 | 无 | 停止内核，释放全部资源 |
| `subscribe.traffic` | 无 | 无 | 开始推送 `traffic` 事件 |

## 事件

| 事件 | 数据 | 频率 |
|---|---|---|
| `traffic` | `{"up":字节,"down":字节,"upRate":字节每秒,"downRate":字节每秒}` | 每秒最多一次；连续空闲时只推一次 |

## 规划中（M1）

`proxies`（分组与当前选择）、`select`、`delay`（并发测速，结果逐个以事件推送）、`subscribe.connections`（增量）、`close`（断开连接）、`subscribe.logs`（按级别过滤）。新增方法只增不改，协议主版本不变。
