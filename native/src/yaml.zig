//! 把 JSON 文本转成块风格 YAML，只为了「最终配置」好读。
//! 对象键保持原有顺序；拿不准的标量一律用 JSON 双引号形式（它本身就是合法 YAML）。

const std = @import("std");
const Value = std.json.Value;
const Writer = std.Io.Writer;

pub fn fromJson(arena: std.mem.Allocator, json: []const u8) ![]const u8 {
    const v = try std.json.parseFromSliceLeaky(Value, arena, json, .{});
    var out: Writer.Allocating = .init(arena);
    try writeBlock(&out.writer, v, 0);
    return out.written();
}

fn writeBlock(w: *Writer, v: Value, indent: usize) Writer.Error!void {
    switch (v) {
        .object => |o| {
            var it = o.iterator();
            while (it.next()) |kv| {
                try w.splatByteAll(' ', indent);
                try writeScalarString(w, kv.key_ptr.*);
                try w.writeByte(':');
                try writeChild(w, kv.value_ptr.*, indent + 2);
            }
        },
        .array => |a| for (a.items) |item| {
            try w.splatByteAll(' ', indent);
            try w.writeAll("- ");
            if (item == .object and item.object.count() > 0) {
                // 第一个键与 "- " 同行，其余键对齐到其后。
                var it = item.object.iterator();
                var first = true;
                while (it.next()) |kv| {
                    if (!first) try w.splatByteAll(' ', indent + 2);
                    first = false;
                    try writeScalarString(w, kv.key_ptr.*);
                    try w.writeByte(':');
                    try writeChild(w, kv.value_ptr.*, indent + 4);
                }
            } else {
                try writeInline(w, item);
                try w.writeByte('\n');
            }
        },
        else => {
            try writeInline(w, v);
            try w.writeByte('\n');
        },
    }
}

fn writeChild(w: *Writer, v: Value, indent: usize) !void {
    const nested = switch (v) {
        .object => |o| o.count() > 0,
        .array => |a| a.items.len > 0,
        else => false,
    };
    if (nested) {
        try w.writeByte('\n');
        try writeBlock(w, v, if (v == .array) indent - 2 else indent);
    } else {
        try w.writeByte(' ');
        try writeInline(w, v);
        try w.writeByte('\n');
    }
}

fn writeInline(w: *Writer, v: Value) !void {
    switch (v) {
        .null => try w.writeAll("null"),
        .bool => |b| try w.writeAll(if (b) "true" else "false"),
        .integer => |i| try w.print("{d}", .{i}),
        .float => |f| try w.print("{d}", .{f}),
        .number_string => |s| try w.writeAll(s),
        .string => |s| try writeScalarString(w, s),
        .object => try w.writeAll("{}"),
        .array => try w.writeAll("[]"),
    }
}

fn writeScalarString(w: *Writer, s: []const u8) !void {
    if (isPlainSafe(s)) return w.writeAll(s);
    try std.json.Stringify.value(s, .{}, w);
}

fn isPlainSafe(s: []const u8) bool {
    if (s.len == 0 or s[s.len - 1] == ' ' or s[s.len - 1] == ':') return false;
    if (!(std.ascii.isAlphabetic(s[0]) or s[0] == '/' or s[0] >= 0x80)) return false;
    for (s, 0..) |c, i| {
        const ok = std.ascii.isAlphanumeric(c) or c >= 0x80 or std.mem.indexOfScalar(u8, "-_./,:@+= ", c) != null;
        if (!ok) return false;
        // 「: 」和「 #」在 YAML 里有特殊含义。
        if (i + 1 < s.len and ((c == ':' and s[i + 1] == ' ') or (c == ' ' and s[i + 1] == '#'))) return false;
    }
    const reserved = [_][]const u8{ "true", "false", "null", "yes", "no", "on", "off", "y", "n" };
    for (reserved) |r| if (std.ascii.eqlIgnoreCase(s, r)) return false;
    return true;
}

test "yaml from json" {
    var arena: std.heap.ArenaAllocator = .init(std.testing.allocator);
    defer arena.deinit();
    const y = try fromJson(arena.allocator(),
        \\{"mixed-port":7890,"mode":"rule","proxies":[{"name":"HK 01","port":1,"pw":"1x","on":"yes"}],"rules":["MATCH,DIRECT"],"empty":[]}
    );
    try std.testing.expectEqualStrings(
        \\mixed-port: 7890
        \\mode: rule
        \\proxies:
        \\- name: HK 01
        \\  port: 1
        \\  pw: "1x"
        \\  "on": "yes"
        \\rules:
        \\- MATCH,DIRECT
        \\empty: []
        \\
    , y);
}
