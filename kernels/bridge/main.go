package bridge

import (
	"context"
	"flag"
	"fmt"
	"net"
	"os"
	"os/signal"
	"syscall"
)

const usage = `用法:
  %[1]s version                  打印内核与协议版本
  %[1]s check -c <配置文件>       用内核自身解析器校验配置
  %[1]s run   -c <配置文件>       前台运行（调试用）
  %[1]s serve -socket <路径>      作为受控进程运行，等待宿主指令
`

// Main 是三个适配器共用的进程入口。
func Main(k Kernel) {
	if len(os.Args) < 2 {
		fmt.Fprintf(os.Stderr, usage, os.Args[0])
		os.Exit(2)
	}
	fs := flag.NewFlagSet(os.Args[1], flag.ExitOnError)
	cfgPath := fs.String("c", "", "原生配置文件")
	workDir := fs.String("d", ".", "工作目录")
	sock := fs.String("socket", "", "控制套接字路径")
	_ = fs.Parse(os.Args[2:])

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	var err error
	switch os.Args[1] {
	case "version":
		fmt.Printf("%s %s (protocol %d)\n", k.Name(), k.Version(), ProtocolVersion)
	case "check":
		err = withConfig(*cfgPath, k.Check)
	case "run":
		err = withConfig(*cfgPath, func(b []byte) error {
			if err := k.Start(b, StartOptions{WorkDir: *workDir, TunFD: -1}); err != nil {
				return err
			}
			<-ctx.Done()
			return k.Stop()
		})
	case "serve":
		var ln net.Listener
		if ln, err = net.Listen("unix", *sock); err == nil {
			err = Serve(ctx, ln, k)
			_ = k.Stop()
		}
	default:
		fmt.Fprintf(os.Stderr, usage, os.Args[0])
		os.Exit(2)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, "error:", err)
		os.Exit(1)
	}
}

func withConfig(path string, f func([]byte) error) error {
	b, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	return f(b)
}
