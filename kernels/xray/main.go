// anycore-xray：嵌入 Xray-core 的受控进程。
package main

import (
	"bytes"
	"os"
	"strconv"
	"strings"
	"sync"

	"github.com/pingg241/anyclash/kernels/bridge"
	"github.com/xtls/xray-core/app/stats"
	"github.com/xtls/xray-core/common/platform"
	"github.com/xtls/xray-core/core"
	featstats "github.com/xtls/xray-core/features/stats"
	_ "github.com/xtls/xray-core/main/distro/all"
)

type kernel struct {
	mu   sync.Mutex
	inst *core.Instance
}

func (*kernel) Name() string    { return "xray" }
func (*kernel) Version() string { return core.Version() }

func (*kernel) Check(cfg []byte) error {
	_, err := core.LoadConfig("json", bytes.NewReader(cfg))
	return err
}

func (k *kernel) Start(cfg []byte, opts bridge.StartOptions) error {
	k.mu.Lock()
	defer k.mu.Unlock()
	k.stop()
	if opts.TunFD >= 0 {
		// Xray 的 tun 入站在 Android 上从该环境变量读取宿主传入的 fd。
		os.Setenv(platform.TunFdKey, strconv.Itoa(opts.TunFD))
	}
	c, err := core.LoadConfig("json", bytes.NewReader(cfg))
	if err != nil {
		return err
	}
	inst, err := core.New(c)
	if err != nil {
		return err
	}
	if err := inst.Start(); err != nil {
		inst.Close()
		return err
	}
	k.inst = inst
	return nil
}

func (k *kernel) Stop() error {
	k.mu.Lock()
	defer k.mu.Unlock()
	return k.stop()
}

func (k *kernel) stop() error {
	if k.inst == nil {
		return nil
	}
	err := k.inst.Close()
	k.inst = nil
	return err
}

// Traffic 汇总所有出站计数器（需要配置中开启 policy.system.statsOutbound*，
// 由共用层编译配置时自动加上）。
func (k *kernel) Traffic() (up, down int64) {
	k.mu.Lock()
	defer k.mu.Unlock()
	if k.inst == nil {
		return 0, 0
	}
	m, ok := k.inst.GetFeature(featstats.ManagerType()).(*stats.Manager)
	if !ok {
		return 0, 0
	}
	m.VisitCounters(func(name string, c featstats.Counter) bool {
		switch {
		case !strings.HasPrefix(name, "outbound>>>"):
		case strings.HasSuffix(name, ">>>uplink"):
			up += c.Value()
		case strings.HasSuffix(name, ">>>downlink"):
			down += c.Value()
		}
		return true
	})
	return up, down
}

func main() { bridge.Main(&kernel{}) }
