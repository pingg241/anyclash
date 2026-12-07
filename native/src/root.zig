//! libanyclash：界面与内核之间的共用层。
//!
//! 对外只暴露一组很小的 C ABI（见 include/anyclash.h），三端原生界面直接调用：
//! Android 的 Kotlin 走 JNI，Windows 的 C# 走 P/Invoke，Linux 的 Rust 走 extern "C"。跨边界的数据一律是 UTF-8 JSON，
//! 这样 ABI 永远只有几个函数，新增能力不需要改动绑定。

const std = @import("std");
pub const model = @import("model.zig");
pub const compile = @import("compile.zig");
pub const kernels = @import("kernels.zig");

pub const version = "0.1.0";

const gpa = std.heap.smp_allocator;

/// 库版本，静态字符串，不要释放。
export fn ac_version() [*:0]const u8 {
    return version;
}

/// 把统一模型编译成指定内核的原生配置。
/// kernel：0 = mihomo，1 = sing-box，2 = xray。
/// 返回 JSON：{"ok":true,"format":"yaml","config":"...","warnings":[...]}
///        或  {"ok":false,"error":"..."}；调用方用 ac_free 释放。
export fn ac_compile(profile: [*]const u8, len: usize, kernel: u8) ?[*:0]u8 {
    var arena: std.heap.ArenaAllocator = .init(gpa);
    defer arena.deinit();
    const a = arena.allocator();
    const k = std.enums.fromInt(compile.Kernel, kernel) orelse
        return envelope(.{ .ok = false, .@"error" = "unknown kernel" });
    const r = compile.compile(a, profile[0..len], k) catch |err|
        return envelope(.{ .ok = false, .@"error" = @errorName(err) });
    return switch (r) {
        .ok => |o| envelope(.{ .ok = true, .format = @tagName(o.format), .config = o.config, .warnings = o.warnings }),
        .invalid => |msg| envelope(.{ .ok = false, .@"error" = msg }),
    };
}

/// 从发布清单里挑出本机平台上某个内核的下载包。
/// 返回 JSON：{"ok":true,"target":"linux-amd64","artifact":{...}}
///        或  {"ok":false,"error":"..."}；调用方用 ac_free 释放。
export fn ac_kernel_pick(manifest: [*]const u8, len: usize, kernel: u8) ?[*:0]u8 {
    var arena: std.heap.ArenaAllocator = .init(gpa);
    defer arena.deinit();
    const k = std.enums.fromInt(compile.Kernel, kernel) orelse
        return envelope(.{ .ok = false, .@"error" = "unknown kernel" });
    const m = kernels.parse(arena.allocator(), manifest[0..len]) catch |err|
        return envelope(.{ .ok = false, .@"error" = @errorName(err) });
    const a = kernels.pick(m, k, kernels.target) orelse
        return envelope(.{ .ok = false, .@"error" = "该内核没有适用于本机平台的发布包", .target = kernels.target });
    return envelope(.{ .ok = true, .target = kernels.target, .artifact = a });
}

/// 校验下载好的内核包。返回 0 = 通过，1 = 大小不符，2 = 摘要不符，3 = 清单里的摘要格式不对。
export fn ac_kernel_check(data: [*]const u8, len: usize, size: u64, sha256_hex: [*]const u8, hex_len: usize) u8 {
    const a: kernels.Artifact = .{ .kernel = "", .version = "", .target = "", .url = "", .size = size, .sha256 = sha256_hex[0..hex_len] };
    return @intFromEnum(kernels.check(a, data[0..len]));
}

/// 释放本库返回的字符串。传 NULL 无操作。
export fn ac_free(s: ?[*:0]u8) void {
    if (s) |p| gpa.free(std.mem.span(p));
}

fn envelope(v: anytype) ?[*:0]u8 {
    var out: std.Io.Writer.Allocating = .init(gpa);
    std.json.Stringify.value(v, .{}, &out.writer) catch return null;
    const z = out.toOwnedSliceSentinel(0) catch return null;
    return z.ptr;
}

test {
    std.testing.refAllDecls(@This());
    _ = @import("yaml.zig");
    _ = @import("compile_test.zig");
    _ = @import("kernels.zig");
}

test "c abi round trip" {
    const p = "{\"nodes\":[],\"mode\":\"direct\"}";
    const out = ac_compile(p, p.len, 1).?;
    defer ac_free(out);
    try std.testing.expect(std.mem.startsWith(u8, std.mem.span(out), "{\"ok\":true"));
    const bad = ac_compile(p, p.len, 9).?;
    defer ac_free(bad);
    try std.testing.expectEqualStrings("{\"ok\":false,\"error\":\"unknown kernel\"}", std.mem.span(bad));
}

test "kernel pick for this platform" {
    const m = "{\"schema\":1,\"kernels\":[]}";
    const out = ac_kernel_pick(m, m.len, 0).?;
    defer ac_free(out);
    try std.testing.expect(std.mem.startsWith(u8, std.mem.span(out), "{\"ok\":false"));
}
