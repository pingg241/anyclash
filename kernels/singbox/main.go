// anycore-singbox：嵌入 sing-box 的受控进程。
package main

import (
	"context"
	"errors"
	"net"
	"sync"
	"sync/atomic"

	"github.com/pingg241/anyclash/kernels/bridge"
	box "github.com/sagernet/sing-box"
	"github.com/sagernet/sing-box/adapter"
	C "github.com/sagernet/sing-box/constant"
	"github.com/sagernet/sing-box/include"
	"github.com/sagernet/sing-box/option"
	tun "github.com/sagernet/sing-tun"
	"github.com/sagernet/sing/common/bufio"
	"github.com/sagernet/sing/common/json"
	N "github.com/sagernet/sing/common/network"
)

type kernel struct {
	mu     sync.Mutex
	inst   *box.Box
	cancel context.CancelFunc
	up     atomic.Int64
	down   atomic.Int64
}

func (*kernel) Name() string    { return "sing-box" }
func (*kernel) Version() string { return C.Version }

func parse(ctx context.Context, cfg []byte) (option.Options, error) {
	return json.UnmarshalExtendedContext[option.Options](ctx, cfg)
}

func (*kernel) Check(cfg []byte) error {
	ctx, cancel := context.WithCancel(include.Context(context.Background()))
	defer cancel()
	opts, err := parse(ctx, cfg)
	if err != nil {
		return err
	}
	inst, err := box.New(box.Options{Context: ctx, Options: opts})
	if err != nil {
		return err
	}
	return inst.Close()
}

func (k *kernel) Start(cfg []byte, so bridge.StartOptions) error {
	if so.TunFD >= 0 {
		// M1：实现 adapter.PlatformInterface，在 OpenInterface 中用宿主传入的 fd 构造 tun。
		return errors.New("tun fd handoff for sing-box is not implemented yet")
	}
	k.mu.Lock()
	defer k.mu.Unlock()
	k.stop()
	ctx, cancel := context.WithCancel(include.Context(context.Background()))
	opts, err := parse(ctx, cfg)
	if err != nil {
		cancel()
		return err
	}
	inst, err := box.New(box.Options{Context: ctx, Options: opts})
	if err != nil {
		cancel()
		return err
	}
	inst.Router().AppendTracker((*tracker)(k))
	if err := inst.Start(); err != nil {
		inst.Close()
		cancel()
		return err
	}
	k.inst, k.cancel = inst, cancel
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
	k.cancel()
	k.inst, k.cancel = nil, nil
	return err
}

func (k *kernel) Traffic() (int64, int64) { return k.up.Load(), k.down.Load() }

// tracker 给每条被路由的连接套上计数器，直接读原子变量，不经过 Clash API。
type tracker kernel

func (t *tracker) RoutedConnection(_ context.Context, c net.Conn, _ adapter.InboundContext, _ adapter.Rule, _ adapter.Outbound) net.Conn {
	return bufio.NewInt64CounterConn(c, []*atomic.Int64{&t.up}, []*atomic.Int64{&t.down})
}

func (t *tracker) RoutedPacketConnection(_ context.Context, c N.PacketConn, _ adapter.InboundContext, _ adapter.Rule, _ adapter.Outbound) N.PacketConn {
	return bufio.NewInt64CounterPacketConn(c, []*atomic.Int64{&t.up}, nil, []*atomic.Int64{&t.down}, nil)
}

// RoutedFlow：TUN 快速路径的流量统计在 M1 接入。
func (*tracker) RoutedFlow(context.Context, adapter.InboundContext, adapter.Rule, adapter.Outbound) tun.FlowTracker {
	return nil
}

func main() { bridge.Main(&kernel{}) }
