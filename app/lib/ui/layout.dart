import 'package:material_ui/material_ui.dart';

/// 内容最宽 880：大屏上留白，不把一行信息拉到满屏。
const maxContentWidth = 880.0;

EdgeInsets pagePadding(BuildContext context) {
  final width = MediaQuery.sizeOf(context).width;
  final side = width >= 720 ? 32.0 : 20.0;
  final extra = width - 80 - maxContentWidth - side * 2; // 80 ≈ 侧边导航
  return EdgeInsets.fromLTRB(side, 28, side + (extra > 0 ? extra : 0), 20);
}
