import 'package:flutter/material.dart';

import 'core/api/pulse_api.dart';
import 'features/shell/pulse_shell.dart';

class PulseApp extends StatelessWidget {
  const PulseApp({super.key, this.api});

  final PulseApi? api;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Linxira Pulse',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(
          seedColor: const Color(0xFF2F6FED),
          brightness: Brightness.light,
        ),
        scaffoldBackgroundColor: const Color(0xFFF4F6F8),
        dividerColor: const Color(0xFFDCE1E7),
        cardTheme: const CardThemeData(
          margin: EdgeInsets.zero,
          elevation: 0,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.all(Radius.circular(6)),
            side: BorderSide(color: Color(0xFFDCE1E7)),
          ),
        ),
        inputDecorationTheme: const InputDecorationTheme(
          filled: true,
          fillColor: Colors.white,
          border: OutlineInputBorder(
            borderRadius: BorderRadius.all(Radius.circular(6)),
          ),
        ),
        useMaterial3: true,
      ),
      home: PulseShell(api: api ?? HttpPulseApi()),
    );
  }
}
