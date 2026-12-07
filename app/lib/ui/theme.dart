import 'package:material_ui/material_ui.dart';

/// 设计基调：克制、留白、一个强调色。不用渐变、不堆卡片阴影。
const _accent = Color(0xFF3B6CF6);

ThemeData buildTheme(Brightness brightness) {
  final dark = brightness == Brightness.dark;
  final scheme = ColorScheme.fromSeed(
    seedColor: _accent,
    brightness: brightness,
    surface: dark ? const Color(0xFF111318) : const Color(0xFFF7F8FA),
  );
  return ThemeData(
    colorScheme: scheme,
    scaffoldBackgroundColor: scheme.surface,
    visualDensity: VisualDensity.standard,
    cardTheme: CardThemeData(
      elevation: 0,
      margin: EdgeInsets.zero,
      color: dark ? const Color(0xFF1A1D24) : Colors.white,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.5)),
      ),
    ),
    navigationRailTheme: NavigationRailThemeData(
      backgroundColor: scheme.surface,
      indicatorColor: scheme.primaryContainer,
      labelType: NavigationRailLabelType.all,
    ),
    segmentedButtonTheme: SegmentedButtonThemeData(
      style: ButtonStyle(visualDensity: VisualDensity.comfortable),
    ),
  );
}
