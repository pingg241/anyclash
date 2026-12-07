import 'package:material_ui/material_ui.dart';

import '../pages/config_page.dart';
import '../pages/overview_page.dart';
import '../pages/placeholder_page.dart';

class _Dest {
  const _Dest(this.label, this.icon, this.selectedIcon, this.page);

  final String label;
  final IconData icon;
  final IconData selectedIcon;
  final Widget page;
}

const _dests = [
  _Dest('概览', Icons.space_dashboard_outlined, Icons.space_dashboard, OverviewPage()),
  _Dest('节点', Icons.public_outlined, Icons.public,
      PlaceholderPage(icon: Icons.public, title: '节点', note: '订阅与节点、分组、并发测速，M1 实现')),
  _Dest('规则', Icons.alt_route_outlined, Icons.alt_route,
      PlaceholderPage(icon: Icons.alt_route, title: '规则', note: '可视化规则编辑与命中测试，M2 实现')),
  _Dest('配置', Icons.description_outlined, Icons.description, ConfigPage()),
  _Dest('活动', Icons.timeline_outlined, Icons.timeline,
      PlaceholderPage(icon: Icons.timeline, title: '活动', note: '实时连接与日志，M1 实现')),
];

/// 自适应外壳：宽屏（桌面）用侧边导航，窄屏（手机）用底部导航，页面本身不感知差异。
class Shell extends StatefulWidget {
  const Shell({super.key});

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  int _index = 0;

  @override
  Widget build(BuildContext context) {
    final wide = MediaQuery.sizeOf(context).width >= 720;
    final body = IndexedStack(index: _index, children: [for (final d in _dests) d.page]);
    if (!wide) {
      return Scaffold(
        body: SafeArea(child: body),
        bottomNavigationBar: NavigationBar(
          selectedIndex: _index,
          onDestinationSelected: (i) => setState(() => _index = i),
          destinations: [
            for (final d in _dests)
              NavigationDestination(icon: Icon(d.icon), selectedIcon: Icon(d.selectedIcon), label: d.label),
          ],
        ),
      );
    }
    return Scaffold(
      body: Row(
        children: [
          NavigationRail(
            selectedIndex: _index,
            onDestinationSelected: (i) => setState(() => _index = i),
            leading: const Padding(
              padding: EdgeInsets.symmetric(vertical: 20),
              child: _Logo(),
            ),
            destinations: [
              for (final d in _dests)
                NavigationRailDestination(
                  icon: Icon(d.icon),
                  selectedIcon: Icon(d.selectedIcon),
                  label: Text(d.label),
                ),
            ],
          ),
          VerticalDivider(width: 1, color: Theme.of(context).colorScheme.outlineVariant.withValues(alpha: 0.4)),
          Expanded(child: body),
        ],
      ),
    );
  }
}

class _Logo extends StatelessWidget {
  const _Logo();

  @override
  Widget build(BuildContext context) {
    final c = Theme.of(context).colorScheme;
    return Container(
      width: 40,
      height: 40,
      decoration: BoxDecoration(color: c.primary, borderRadius: BorderRadius.circular(12)),
      alignment: Alignment.center,
      child: Text('a', style: TextStyle(color: c.onPrimary, fontSize: 22, fontWeight: FontWeight.w700)),
    );
  }
}
