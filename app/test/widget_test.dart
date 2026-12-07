import 'package:anyclash/core/app_state.dart';
import 'package:anyclash/main.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('connect button toggles status', (tester) async {
    await tester.pumpWidget(AnyclashApp(state: AppState()));
    expect(find.text('未连接'), findsOneWidget);
    await tester.tap(find.byIcon(Icons.power_settings_new));
    await tester.pump();
    expect(find.text('已连接'), findsOneWidget);
  });
}
