import 'package:material_ui/material_ui.dart';

import '../core/app_state.dart';
import '../core/kernel.dart';
import '../ui/layout.dart';

/// 概览：一眼看清「通没通、走哪、用什么内核」，最常用的三个操作就在这里。
class OverviewPage extends StatelessWidget {
  const OverviewPage({super.key});

  @override
  Widget build(BuildContext context) {
    final state = AppScope.of(context);
    final t = Theme.of(context);
    return ListView(
      padding: pagePadding(context),
      children: [
        _StatusHeader(connected: state.connected, mode: state.mode, onToggle: state.toggleConnection),
        const SizedBox(height: 28),
        _Section(
          title: '出站模式',
          hint: state.mode.hint,
          child: SegmentedButton<ProxyMode>(
            showSelectedIcon: false,
            segments: [for (final m in ProxyMode.values) ButtonSegment(value: m, label: Text(m.label))],
            selected: {state.mode},
            onSelectionChanged: (s) => state.mode = s.single,
          ),
        ),
        const SizedBox(height: 20),
        _Section(
          title: '内核',
          hint: '切换内核不会丢失任何配置，三个内核共用同一份设置',
          child: SegmentedButton<Kernel>(
            showSelectedIcon: false,
            segments: [for (final k in Kernel.values) ButtonSegment(value: k, label: Text(k.label))],
            selected: {state.kernel},
            onSelectionChanged: (s) => state.kernel = s.single,
          ),
        ),
        const SizedBox(height: 28),
        LayoutBuilder(
          builder: (context, c) {
            final cols = c.maxWidth >= 640 ? 3 : 1;
            const tiles = [
              _Tile(label: '当前出口', value: '—', icon: Icons.near_me_outlined),
              _Tile(label: '上传', value: '—', icon: Icons.north),
              _Tile(label: '下载', value: '—', icon: Icons.south),
            ];
            return GridView(
              gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                crossAxisCount: cols,
                mainAxisSpacing: 12,
                crossAxisSpacing: 12,
                mainAxisExtent: 72,
              ),
              shrinkWrap: true,
              physics: const NeverScrollableScrollPhysics(),
              children: tiles,
            );
          },
        ),
        const SizedBox(height: 16),
        Text('数据在接入内核后（M1）实时显示', style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.outline)),
      ],
    );
  }
}

class _StatusHeader extends StatelessWidget {
  const _StatusHeader({required this.connected, required this.mode, required this.onToggle});

  final bool connected;
  final ProxyMode mode;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final c = t.colorScheme;
    return Row(
      children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(connected ? '已连接' : '未连接',
                  style: t.textTheme.headlineMedium?.copyWith(fontWeight: FontWeight.w600)),
              const SizedBox(height: 4),
              Text(connected ? '${mode.label}模式 · 系统代理' : '点右侧按钮开始',
                  style: t.textTheme.bodyLarge?.copyWith(color: c.outline)),
            ],
          ),
        ),
        AnimatedContainer(
          duration: const Duration(milliseconds: 220),
          curve: Curves.easeOutCubic,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            boxShadow: connected ? [BoxShadow(color: c.primary.withValues(alpha: 0.35), blurRadius: 24)] : const [],
          ),
          child: IconButton.filled(
            iconSize: 32,
            style: IconButton.styleFrom(
              fixedSize: const Size(72, 72),
              backgroundColor: connected ? c.primary : c.surfaceContainerHighest,
              foregroundColor: connected ? c.onPrimary : c.onSurfaceVariant,
            ),
            tooltip: connected ? '断开' : '连接',
            onPressed: onToggle,
            icon: const Icon(Icons.power_settings_new),
          ),
        ),
      ],
    );
  }
}

class _Section extends StatelessWidget {
  const _Section({required this.title, required this.hint, required this.child});

  final String title;
  final String hint;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: t.textTheme.titleSmall),
        const SizedBox(height: 8),
        child,
        const SizedBox(height: 6),
        Text(hint, style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.outline)),
      ],
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile({required this.label, required this.value, required this.icon});

  final String label;
  final String value;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Row(
          children: [
            Icon(icon, size: 20, color: t.colorScheme.primary),
            const SizedBox(width: 12),
            Expanded(child: Text(label, style: t.textTheme.bodyMedium)),
            Text(value, style: t.textTheme.titleMedium?.copyWith(fontFeatures: const [FontFeature.tabularFigures()])),
          ],
        ),
      ),
    );
  }
}
