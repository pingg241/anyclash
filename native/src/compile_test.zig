const std = @import("std");
const compile = @import("compile.zig");

fn run(json: []const u8, k: compile.Kernel) !compile.Result {
    return compile.compile(std.testing.allocator_instance.allocator(), json, k);
}

test "invalid references are reported with the offending name" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const r = try compile.compile(arena.allocator(),
        \\{"rules":[{"type":"final","target":"不存在"}]}
    , .mihomo);
    try std.testing.expectEqualStrings("规则目标「不存在」不存在", r.invalid);
}

test "group cycles are rejected" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const r = try compile.compile(arena.allocator(),
        \\{"groups":[{"name":"A","type":"select","members":["B"]},{"name":"B","type":"select","members":["A"]}]}
    , .sing_box);
    try std.testing.expect(r == .invalid);
}

test "example profile compiles for every kernel" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const json = @embedFile("example_profile");
    for ([_]compile.Kernel{ .mihomo, .sing_box, .xray }) |k| {
        const r = try compile.compile(arena.allocator(), json, k);
        try std.testing.expect(r == .ok);
    }
    const x = (try compile.compile(arena.allocator(), json, .xray)).ok;
    try std.testing.expect(x.warnings.len == 1); // select 组在 Xray 上的降级提示
    try std.testing.expect(std.mem.indexOf(u8, x.config, "\"balancerTag\": \"自动选择\"") != null);
}
