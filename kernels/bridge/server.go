package bridge

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"sync"
	"time"
)

// Serve 在 ln 上接受控制连接，直到 ctx 结束。同一时刻通常只有一个宿主连接，
// 但实现允许多个（例如界面和托盘各一条）。
func Serve(ctx context.Context, ln net.Listener, k Kernel) error {
	go func() { <-ctx.Done(); ln.Close() }()
	for {
		c, err := ln.Accept()
		if err != nil {
			if ctx.Err() != nil {
				return nil
			}
			return err
		}
		go (&session{k: k, conn: c}).run(ctx)
	}
}

type session struct {
	k    Kernel
	conn net.Conn
	wmu  sync.Mutex
	enc  *json.Encoder
}

func (s *session) send(v any) {
	s.wmu.Lock()
	defer s.wmu.Unlock()
	_ = s.enc.Encode(v)
}

func (s *session) run(ctx context.Context) {
	defer s.conn.Close()
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	s.enc = json.NewEncoder(s.conn)

	sc := bufio.NewScanner(s.conn)
	sc.Buffer(make([]byte, 64<<10), 16<<20) // 配置可能较大
	for sc.Scan() {
		var req Request
		if err := json.Unmarshal(sc.Bytes(), &req); err != nil {
			s.send(Response{Error: "bad request: " + err.Error()})
			continue
		}
		res, err := s.handle(ctx, req)
		r := Response{ID: req.ID, Result: res}
		if err != nil {
			r.Error = err.Error()
		}
		s.send(r)
	}
}

func (s *session) handle(ctx context.Context, req Request) (any, error) {
	switch req.Method {
	case "hello":
		return Hello{ProtocolVersion, s.k.Name(), s.k.Version()}, nil
	case "check":
		var p StartParams
		if err := json.Unmarshal(req.Params, &p); err != nil {
			return nil, err
		}
		return nil, s.k.Check([]byte(p.Config))
	case "start":
		var p StartParams
		if err := json.Unmarshal(req.Params, &p); err != nil {
			return nil, err
		}
		opts := StartOptions{WorkDir: p.WorkDir, TunFD: -1}
		if p.UseTun {
			fd, err := receiveFD(s.conn)
			if err != nil {
				return nil, fmt.Errorf("receive tun fd: %w", err)
			}
			opts.TunFD = fd
		}
		return nil, s.k.Start([]byte(p.Config), opts)
	case "stop":
		return nil, s.k.Stop()
	case "subscribe.traffic":
		go s.pushTraffic(ctx)
		return nil, nil
	default:
		return nil, errors.New("unknown method: " + req.Method)
	}
}

// pushTraffic 每秒推送一次流量；数值不变时不推送，界面空闲时几乎零开销。
func (s *session) pushTraffic(ctx context.Context) {
	t := time.NewTicker(time.Second)
	defer t.Stop()
	lastUp, lastDown := s.k.Traffic()
	var sentIdle bool
	for {
		select {
		case <-ctx.Done():
			return
		case <-t.C:
		}
		up, down := s.k.Traffic()
		idle := up == lastUp && down == lastDown
		if idle && sentIdle {
			continue
		}
		s.send(Event{"traffic", Traffic{up, down, up - lastUp, down - lastDown}})
		lastUp, lastDown, sentIdle = up, down, idle
	}
}
