/// 三个内核。数值与 libanyclash 的 `enum ac_kernel` 一致。
enum Kernel {
  mihomo(0, 'mihomo'),
  singBox(1, 'sing-box'),
  xray(2, 'Xray');

  const Kernel(this.abi, this.label);

  final int abi;
  final String label;
}

/// 出站模式。三个内核上的语义完全一致（由共用层统一编译成规则）。
enum ProxyMode {
  rule('规则', '按规则分流，国内直连'),
  global('全局', '所有流量走代理'),
  direct('直连', '不使用代理');

  const ProxyMode(this.label, this.hint);

  final String label;
  final String hint;
}
