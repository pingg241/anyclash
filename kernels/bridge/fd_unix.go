//go:build unix

package bridge

import (
	"errors"
	"net"
	"syscall"
)

// receiveFD 从 Unix 套接字读取一条 SCM_RIGHTS 辅助消息并返回其中的文件描述符。
func receiveFD(c net.Conn) (int, error) {
	uc, ok := c.(*net.UnixConn)
	if !ok {
		return -1, errors.New("fd passing requires a unix socket")
	}
	oob := make([]byte, syscall.CmsgSpace(4))
	_, oobn, _, _, err := uc.ReadMsgUnix(make([]byte, 1), oob)
	if err != nil {
		return -1, err
	}
	msgs, err := syscall.ParseSocketControlMessage(oob[:oobn])
	if err != nil || len(msgs) != 1 {
		return -1, errors.New("no control message")
	}
	fds, err := syscall.ParseUnixRights(&msgs[0])
	if err != nil || len(fds) != 1 {
		return -1, errors.New("no fd in control message")
	}
	return fds[0], nil
}
