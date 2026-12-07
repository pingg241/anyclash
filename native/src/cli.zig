//! anyclash：开发与调试用的命令行，和界面走同一套编译逻辑。
//!   anyclash compile <mihomo|sing-box|xray> <profile.json>

const std = @import("std");
const compile = @import("anyclash").compile;

pub fn main(init: std.process.Init) !u8 {
    const io = init.io;
    const args = try init.minimal.args.toSlice(init.arena.allocator());
    var errbuf: [1024]u8 = undefined;
    var stderr = std.Io.File.stderr().writer(io, &errbuf);
    defer stderr.interface.flush() catch {};
    const err = &stderr.interface;

    if (args.len != 4 or !std.mem.eql(u8, args[1], "compile")) {
        try err.writeAll("用法: anyclash compile <mihomo|sing-box|xray> <profile.json>\n");
        return 2;
    }
    const kernel: compile.Kernel = if (std.mem.eql(u8, args[2], "mihomo")) .mihomo else if (std.mem.eql(u8, args[2], "sing-box")) .sing_box else if (std.mem.eql(u8, args[2], "xray")) .xray else {
        try err.print("未知内核: {s}\n", .{args[2]});
        return 2;
    };

    const a = init.arena.allocator();
    const json = try std.Io.Dir.cwd().readFileAlloc(io, args[3], a, .limited(64 << 20));
    switch (try compile.compile(a, json, kernel)) {
        .invalid => |msg| {
            try err.print("配置无效: {s}\n", .{msg});
            return 1;
        },
        .ok => |o| {
            for (o.warnings) |w| try err.print("提示: {s}\n", .{w});
            var outbuf: [4096]u8 = undefined;
            var stdout = std.Io.File.stdout().writer(io, &outbuf);
            try stdout.interface.writeAll(o.config);
            try stdout.interface.writeByte('\n');
            try stdout.interface.flush();
            return 0;
        },
    }
}
