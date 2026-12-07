package bridge

import "encoding/json"

// ProtocolVersion 是控制协议版本，握手时双方比对主版本。
const ProtocolVersion = 1

// 控制协议：本地套接字上按行分隔的 JSON（JSON Lines）。
//
//	请求  {"id":1,"method":"start","params":{...}}
//	应答  {"id":1,"result":{...}}  或  {"id":1,"error":"..."}
//	事件  {"event":"traffic","data":{...}}            （无 id，服务端主动推送）
//
// 详见 docs/protocol.md。

type Request struct {
	ID     uint64          `json:"id"`
	Method string          `json:"method"`
	Params json.RawMessage `json:"params,omitempty"`
}

type Response struct {
	ID     uint64 `json:"id"`
	Result any    `json:"result,omitempty"`
	Error  string `json:"error,omitempty"`
}

type Event struct {
	Event string `json:"event"`
	Data  any    `json:"data"`
}

type Hello struct {
	Protocol int    `json:"protocol"`
	Kernel   string `json:"kernel"`
	Version  string `json:"version"`
}

type StartParams struct {
	Config  string `json:"config"`
	WorkDir string `json:"workDir,omitempty"`
	// UseTun 为 true 时，TUN fd 随同一条消息以 SCM_RIGHTS 附带传入（仅类 Unix）。
	UseTun bool `json:"useTun,omitempty"`
}

type Traffic struct {
	Up       int64 `json:"up"`
	Down     int64 `json:"down"`
	UpRate   int64 `json:"upRate"`
	DownRate int64 `json:"downRate"`
}
