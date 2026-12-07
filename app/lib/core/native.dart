import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

import 'kernel.dart';

/// libanyclash（Zig 共用层）的 Dart 绑定。ABI 见 native/include/anyclash.h。
class Native {
  Native._(DynamicLibrary lib)
      : _version = lib.lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>('ac_version'),
        _compile = lib.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size, Uint8),
            Pointer<Utf8> Function(Pointer<Uint8>, int, int)>('ac_compile'),
        _free = lib.lookupFunction<Void Function(Pointer<Utf8>), void Function(Pointer<Utf8>)>('ac_free');

  final Pointer<Utf8> Function() _version;
  final Pointer<Utf8> Function(Pointer<Uint8>, int, int) _compile;
  final void Function(Pointer<Utf8>) _free;

  /// 加载失败时返回 null（例如开发时还没构建共用层），界面据此给出提示而不是崩溃。
  static final Native? instance = () {
    // 先找随应用打包的位置（Linux 在 lib/，Windows 与可执行文件同目录），再交给系统搜索路径。
    final dir = File(Platform.resolvedExecutable).parent.path;
    for (final path in ['$dir/lib/$_libraryName', '$dir/$_libraryName', _libraryName]) {
      try {
        return Native._(DynamicLibrary.open(path));
      } on ArgumentError {
        continue;
      }
    }
    return null;
  }();

  static String get _libraryName => switch (Platform.operatingSystem) {
        'windows' => 'anyclash.dll',
        'macos' => 'libanyclash.dylib',
        _ => 'libanyclash.so',
      };

  String get version => _version().toDartString();

  /// 统一模型 → 某个内核的原生配置。纯计算、微秒级，可以在每次编辑后直接调用。
  CompileResult compile(String profileJson, Kernel kernel) {
    final bytes = utf8.encode(profileJson);
    final buf = malloc<Uint8>(bytes.length);
    try {
      buf.asTypedList(bytes.length).setAll(0, bytes);
      final out = _compile(buf, bytes.length, kernel.abi);
      if (out == nullptr) return const CompileResult.failure('共用层内存不足');
      try {
        return CompileResult.fromJson(jsonDecode(out.toDartString()) as Map<String, dynamic>);
      } finally {
        _free(out);
      }
    } finally {
      malloc.free(buf);
    }
  }
}

class CompileResult {
  const CompileResult.failure(this.error)
      : config = '',
        format = '',
        warnings = const [];

  CompileResult.fromJson(Map<String, dynamic> j)
      : config = j['config'] as String? ?? '',
        format = j['format'] as String? ?? '',
        warnings = (j['warnings'] as List?)?.cast<String>() ?? const [],
        error = j['ok'] == true ? null : j['error'] as String? ?? '未知错误';

  final String config;
  final String format;
  final List<String> warnings;
  final String? error;

  bool get ok => error == null;
}
