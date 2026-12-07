// Package bridge 是三个内核适配器共用的薄层：统一的命令行入口与控制协议。
//
// 每个适配器（anycore-mihomo / anycore-singbox / anycore-xray）只需实现 Kernel 接口，
// 其余（进程入口、控制套接字、流量推送、TUN fd 接收）都由本包提供。
// 本包刻意不依赖任何内核，保证三个适配器各自的依赖树互不干扰。
package bridge

// Kernel 是一个被嵌入的代理内核。实现必须是并发安全的。
type Kernel interface {
	// Name 返回内核标识：mihomo、sing-box 或 xray。
	Name() string
	// Version 返回被嵌入内核的版本号。
	Version() string
	// Check 用内核自己的解析器校验原生配置，不启动任何监听。
	Check(config []byte) error
	// Start 用原生配置启动内核。已在运行时应先停止旧实例。
	Start(config []byte, opts StartOptions) error
	// Stop 停止内核并释放全部资源。未运行时返回 nil。
	Stop() error
	// Traffic 返回自启动以来的累计上行、下行字节数。
	Traffic() (up, down int64)
}

// StartOptions 是与配置文本无关、由宿主平台提供的启动参数。
type StartOptions struct {
	// WorkDir 是内核的工作目录（规则集、缓存数据库等）。
	WorkDir string
	// TunFD 是宿主已经打开的 TUN 设备文件描述符（Android VpnService 等），没有时为 -1。
	TunFD int
}
