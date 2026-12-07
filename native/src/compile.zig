//! 把统一模型编译成某个内核的原生配置。编译是纯函数：同样的输入永远得到同样的输出，
//! 所以界面可以在每次编辑后立即重新编译并展示「最终配置」，不需要启动内核。

const std = @import("std");
const model = @import("model.zig");
const yaml = @import("yaml.zig");

pub const Kernel = enum(u8) {
    mihomo = 0,
    sing_box = 1,
    xray = 2,

    pub fn format(k: Kernel) Format {
        return if (k == .mihomo) .yaml else .json;
    }
};

pub const Format = enum { yaml, json };

pub const Output = struct {
    config: []const u8,
    format: Format,
    /// 降级与提示：某个内核表达不了的语义不会被静默丢掉，而是在这里说明。
    warnings: []const []const u8,
};

pub const Result = union(enum) {
    ok: Output,
    /// 模型本身不合法（引用不存在、重名等），附带给人看的原因。
    invalid: []const u8,
};

/// 各内核编译器共享的上下文。所有分配都来自 arena，由调用方统一释放。
pub const Emitter = struct {
    arena: std.mem.Allocator,
    p: model.Profile,
    s: *std.json.Stringify,
    warnings: std.ArrayList([]const u8) = .empty,
    out_of_memory: bool = false,

    /// Stringify 的回调只能返回 WriteFailed，内存不足时先记下再借它跳出。
    pub const Error = std.json.Stringify.Error;

    pub fn oom(e: *Emitter) Error {
        e.out_of_memory = true;
        return error.WriteFailed;
    }

    pub fn print(e: *Emitter, comptime fmt: []const u8, args: anytype) Error![]const u8 {
        return std.fmt.allocPrint(e.arena, fmt, args) catch e.oom();
    }

    /// 记录一条降级提示（同样的提示只记一次）。
    pub fn warn(e: *Emitter, comptime fmt: []const u8, args: anytype) Error!void {
        const msg = try e.print(fmt, args);
        for (e.warnings.items) |w| if (std.mem.eql(u8, w, msg)) return;
        e.warnings.append(e.arena, msg) catch return e.oom();
    }

    /// 写一个键名在运行时才确定的字段。
    pub fn field(e: *Emitter, key: []const u8, value: anytype) !void {
        try e.s.objectField(key);
        try e.s.write(value);
    }

    /// 规则在当前模式下实际生效的列表，以及兜底目标。
    pub fn effectiveRules(e: *Emitter) struct { rules: []const model.Rule, final: []const u8 } {
        return switch (e.p.mode) {
            .direct => .{ .rules = &.{}, .final = model.direct_name },
            .global => .{ .rules = &.{}, .final = model.defaultTarget(e.p) },
            .rule => blk: {
                var final = model.defaultTarget(e.p);
                for (e.p.rules) |r| if (r.type == .final) {
                    final = r.target;
                };
                break :blk .{ .rules = e.p.rules, .final = final };
            },
        };
    }
};

pub fn compile(arena: std.mem.Allocator, profile_json: []const u8, kernel: Kernel) !Result {
    const p = model.parse(arena, profile_json) catch |err|
        return .{ .invalid = try std.fmt.allocPrint(arena, "配置不是合法的统一模型 JSON：{s}", .{@errorName(err)}) };
    return compileProfile(arena, p, kernel);
}

pub fn compileProfile(arena: std.mem.Allocator, p: model.Profile, kernel: Kernel) !Result {
    if (try model.validate(arena, p)) |msg| return .{ .invalid = msg };

    var out: std.Io.Writer.Allocating = .init(arena);
    var s: std.json.Stringify = .{
        .writer = &out.writer,
        .options = .{ .whitespace = .indent_2, .emit_null_optional_fields = false },
    };
    var e: Emitter = .{ .arena = arena, .p = p, .s = &s };
    const emitted = switch (kernel) {
        .mihomo => @import("emit/mihomo.zig").emit(&e),
        .sing_box => @import("emit/singbox.zig").emit(&e),
        .xray => @import("emit/xray.zig").emit(&e),
    };
    emitted catch |err| return if (e.out_of_memory) error.OutOfMemory else err;

    var text: []const u8 = out.written();
    if (kernel.format() == .yaml) text = try yaml.fromJson(arena, text);
    return .{ .ok = .{ .config = text, .format = kernel.format(), .warnings = e.warnings.items } };
}
