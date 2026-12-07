import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'kernel.dart';

/// 界面状态。骨架阶段只有本地状态；M1 起由 libanyclash 驱动真实连接。
class AppState extends ChangeNotifier {
  Kernel _kernel = Kernel.mihomo;
  ProxyMode _mode = ProxyMode.rule;
  bool _connected = false;
  String? _profileJson;

  Kernel get kernel => _kernel;
  ProxyMode get mode => _mode;
  bool get connected => _connected;

  set kernel(Kernel k) => _update(() => _kernel = k);
  set mode(ProxyMode m) => _update(() => _mode = m);
  void toggleConnection() => _update(() => _connected = !_connected);

  /// 当前配置（统一模型 JSON）。骨架阶段使用内置示例。
  Future<String> profileJson() async =>
      _profileJson ??= await rootBundle.loadString('assets/sample_profile.json');

  void _update(VoidCallback change) {
    change();
    notifyListeners();
  }
}

/// 让任意子组件通过 `AppScope.of(context)` 读到状态，并在状态变化时重建。
class AppScope extends InheritedNotifier<AppState> {
  const AppScope({super.key, required AppState state, required super.child}) : super(notifier: state);

  static AppState of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AppScope>()!.notifier!;
}
