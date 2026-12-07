import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../core/app_state.dart';
import '../core/kernel.dart';
import '../core/native.dart';
import '../ui/layout.dart';

/// 「最终配置」：内核实际收到的配置原文，随时可看、可复制。
/// 某个内核表达不了的设置不会被悄悄丢掉，而是以提示列在最上面。
class ConfigPage extends StatelessWidget {
  const ConfigPage({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppScope.of(context);
    final native = Native.instance;
    final t = Theme.of(context);
    return Padding(
      padding: pagePadding(context),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text('最终配置', style: t.textTheme.headlineSmall?.copyWith(fontWeight: FontWeight.w600)),
          const SizedBox(height: 4),
          Text('这是${state.kernel.label}实际运行的配置，由你的设置自动生成',
              style: t.textTheme.bodyMedium?.copyWith(color: t.colorScheme.outline)),
          const SizedBox(height: 16),
          SegmentedButton<Kernel>(
            showSelectedIcon: false,
            segments: [for (final k in Kernel.values) ButtonSegment(value: k, label: Text(k.label))],
            selected: {state.kernel},
            onSelectionChanged: (s) => state.kernel = s.single,
          ),
          const SizedBox(height: 16),
          Expanded(
            child: native == null
                ? const _Missing()
                : FutureBuilder<String>(
                    future: state.profileJson(),
                    builder: (context, snap) => snap.hasData
                        ? _Result(result: native.compile(snap.data!, state.kernel))
                        : const Center(child: CircularProgressIndicator()),
                  ),
          ),
        ],
      ),
    );
  }
}

class _Result extends StatelessWidget {
  const _Result({required this.result});

  final CompileResult result;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    if (!result.ok) return _Banner(text: result.error!, color: t.colorScheme.errorContainer);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final w in result.warnings) ...[
          _Banner(text: w, color: t.colorScheme.tertiaryContainer),
          const SizedBox(height: 8),
        ],
        Expanded(
          child: Card(
            child: Stack(
              children: [
                Positioned.fill(
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.all(16),
                    child: SelectableText(
                      result.config,
                      style: const TextStyle(fontFamily: 'monospace', fontSize: 13, height: 1.45),
                    ),
                  ),
                ),
                Positioned(
                  top: 8,
                  right: 8,
                  child: IconButton(
                    tooltip: '复制',
                    icon: const Icon(Icons.copy_rounded, size: 18),
                    onPressed: () => Clipboard.setData(ClipboardData(text: result.config)),
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _Banner extends StatelessWidget {
  const _Banner({required this.text, required this.color});

  final String text;
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(12)),
        child: Text(text),
      );
}

class _Missing extends StatelessWidget {
  const _Missing();

  @override
  Widget build(BuildContext context) => const Center(
        child: Text('没有找到共用层 libanyclash。\n先在 native/ 目录运行 zig build，再重新启动应用。', textAlign: TextAlign.center),
      );
}
