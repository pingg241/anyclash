// anycore-mihomo：嵌入 mihomo 的受控进程。
//
// mihomo 使用进程级全局状态，一个进程只承载一个实例，这正好符合
// “一个内核一个受控进程”的设计。
package main

import (
	"sync"

	"github.com/metacubex/mihomo/config"
	C "github.com/metacubex/mihomo/constant"
	"github.com/metacubex/mihomo/hub/executor"
	"github.com/metacubex/mihomo/tunnel/statistic"
	"github.com/pingg241/anyclash/kernels/bridge"
)

type kernel struct {
	mu      sync.Mutex
	running bool
}

func (*kernel) Name() string    { return "mihomo" }
func (*kernel) Version() string { return C.Version }

func (*kernel) Check(cfg []byte) error {
	_, err := config.Parse(cfg)
	return err
}

func (k *kernel) Start(cfg []byte, opts bridge.StartOptions) error {
	k.mu.Lock()
	defer k.mu.Unlock()
	if opts.WorkDir != "" {
		C.SetHomeDir(opts.WorkDir)
	}
	c, err := executor.ParseWithBytes(cfg)
	if err != nil {
		return err
	}
	if opts.TunFD >= 0 {
		c.General.Tun.Enable = true
		c.General.Tun.FileDescriptor = opts.TunFD
	}
	executor.ApplyConfig(c, true) // 热重载：已运行时只替换变化的部分
	k.running = true
	return nil
}

func (k *kernel) Stop() error {
	k.mu.Lock()
	defer k.mu.Unlock()
	if k.running {
		executor.Shutdown()
		k.running = false
	}
	return nil
}

func (*kernel) Traffic() (int64, int64) { return statistic.DefaultManager.Total() }

func main() { bridge.Main(&kernel{}) }
