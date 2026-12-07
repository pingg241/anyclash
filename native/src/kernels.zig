//! 内核按需下载：发布清单的解析、按平台选包、下载后的校验。
//!
//! 清单 kernels.json 随每个 anyclash 发布一起上传（见 scripts/make-manifest.sh），
//! 列出每个内核在每个平台上的下载地址、大小与 SHA-256。下载与落盘由调用方完成，
//! 这里只做纯计算，方便测试，也让三端界面共用同一套判断。

const std = @import("std");
const builtin = @import("builtin");
const Kernel = @import("compile.zig").Kernel;

pub const Artifact = struct {
    kernel: []const u8,
    version: []const u8,
    target: []const u8,
    url: []const u8,
    size: u64,
    sha256: []const u8,
};

pub const Manifest = struct {
    schema: u32,
    kernels: []const Artifact,
};

pub const Check = enum { ok, size_mismatch, hash_mismatch, malformed_hash };

/// 清单里内核的名字，与发布文件名一致。
pub fn name(k: Kernel) []const u8 {
    return switch (k) {
        .mihomo => "mihomo",
        .sing_box => "sing-box",
        .xray => "xray",
    };
}

/// 本机平台，形如 linux-amd64、windows-amd64、android-arm64。
pub const target: []const u8 = blk: {
    const os = if (builtin.abi.isAndroid()) "android" else @tagName(builtin.os.tag);
    const arch = switch (builtin.cpu.arch) {
        .x86_64 => "amd64",
        .aarch64 => "arm64",
        .arm => "armv7",
        .x86 => "386",
        else => @tagName(builtin.cpu.arch),
    };
    break :blk os ++ "-" ++ arch;
};

pub fn parse(arena: std.mem.Allocator, bytes: []const u8) !Manifest {
    const m = try std.json.parseFromSliceLeaky(Manifest, arena, bytes, .{ .ignore_unknown_fields = true });
    if (m.schema != 1) return error.UnsupportedManifest;
    return m;
}

/// 找到某个内核在某个平台上的包。
pub fn pick(m: Manifest, k: Kernel, on: []const u8) ?Artifact {
    for (m.kernels) |a| {
        if (std.mem.eql(u8, a.kernel, name(k)) and std.mem.eql(u8, a.target, on)) return a;
    }
    return null;
}

/// 下载完成后的校验：先比大小（便宜），再算 SHA-256。
pub fn check(a: Artifact, data: []const u8) Check {
    var want: [32]u8 = undefined;
    if (a.sha256.len != 64) return .malformed_hash;
    _ = std.fmt.hexToBytes(&want, a.sha256) catch return .malformed_hash;
    if (data.len != a.size) return .size_mismatch;
    var got: [32]u8 = undefined;
    std.crypto.hash.sha2.Sha256.hash(data, &got, .{});
    return if (std.crypto.timing_safe.eql([32]u8, got, want)) .ok else .hash_mismatch;
}

const example =
    \\{"schema":1,"kernels":[
    \\ {"kernel":"mihomo","version":"1.19.34","target":"linux-amd64","url":"https://example.invalid/m","size":3,
    \\  "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"},
    \\ {"kernel":"xray","version":"26.3.27","target":"android-arm64","url":"https://example.invalid/x","size":1,
    \\  "sha256":"00"}]}
;

test "pick by kernel and target" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const m = try parse(arena.allocator(), example);
    try std.testing.expectEqualStrings("1.19.34", pick(m, .mihomo, "linux-amd64").?.version);
    try std.testing.expect(pick(m, .mihomo, "windows-amd64") == null);
    try std.testing.expect(pick(m, .sing_box, "linux-amd64") == null);
}

test "check size and digest" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const m = try parse(arena.allocator(), example);
    const a = pick(m, .mihomo, "linux-amd64").?;
    try std.testing.expectEqual(Check.ok, check(a, "abc"));
    try std.testing.expectEqual(Check.hash_mismatch, check(a, "abd"));
    try std.testing.expectEqual(Check.size_mismatch, check(a, "abcd"));
    try std.testing.expectEqual(Check.malformed_hash, check(pick(m, .xray, "android-arm64").?, "a"));
}

test "unknown schema is rejected" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    try std.testing.expectError(error.UnsupportedManifest, parse(arena.allocator(), "{\"schema\":2,\"kernels\":[]}"));
}
