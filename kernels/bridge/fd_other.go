//go:build !unix

package bridge

import (
	"errors"
	"net"
)

// Windows 上 TUN 由内核自己通过 wintun 创建，不需要传 fd。
func receiveFD(net.Conn) (int, error) {
	return -1, errors.New("fd passing is not supported on this platform")
}
