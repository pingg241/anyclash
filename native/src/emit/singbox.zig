//! 统一模型 → sing-box JSON。

const std = @import("std");
const model = @import("../model.zig");
const Emitter = @import("../compile.zig").Emitter;

pub fn emit(e: *Emitter) Emitter.Error!void {
    const silent = e.p.log_level == .silent;
    try e.s.write(.{
        .log = .{ .disabled = silent, .level = if (silent) null else logLevel(e.p.log_level) },
        .inbounds = .{.{
            .type = "mixed",
            .tag = "mixed-in",
            .listen = e.p.inbound.listen,
            .listen_port = e.p.inbound.port,
        }},
        .outbounds = Outbounds{ .e = e },
        .route = Route{ .e = e },
    });
}

fn logLevel(l: model.LogLevel) []const u8 {
    return switch (l) {
        .warning => "warn",
        else => @tagName(l),
    };
}

/// 模型里的目标名 → sing-box 出站 tag。
fn outboundTag(name: []const u8) []const u8 {
    return if (std.mem.eql(u8, name, model.direct_name)) "direct" else name;
}

const Outbounds = struct {
    e: *Emitter,

    pub fn jsonStringify(self: Outbounds, s: anytype) !void {
        try s.beginArray();
        for (self.e.p.nodes) |*n| try s.write(node(n));
        for (self.e.p.groups) |*g| try writeGroup(self.e, s, g);
        try s.write(.{ .type = "direct", .tag = "direct" });
        try s.endArray();
    }

    fn writeGroup(e: *Emitter, s: anytype, g: *const model.Group) Emitter.Error!void {
        const members = e.arena.alloc([]const u8, g.members.len) catch return e.oom();
        for (g.members, members) |m, *out| out.* = outboundTag(m);
        switch (g.type) {
            .select => try s.write(.{
                .type = "selector",
                .tag = g.name,
                .outbounds = members,
                .default = if (g.selected) |sel| outboundTag(sel) else null,
            }),
            // sing-box 没有独立的 fallback，用容差为 0 的 urltest 近似（总是选最快的可用节点）。
            .url_test, .fallback => try s.write(.{
                .type = "urltest",
                .tag = g.name,
                .outbounds = members,
                .url = g.test_url,
                .interval = Seconds{ .s = g.interval_s },
            }),
        }
    }
};

const Seconds = struct {
    s: u32,
    pub fn jsonStringify(self: Seconds, s: anytype) !void {
        var buf: [16]u8 = undefined;
        try s.write(std.fmt.bufPrint(&buf, "{d}s", .{self.s}) catch unreachable);
    }
};

fn node(n: *const model.Node) Node {
    const needs_tls = n.type == .trojan or n.tls != null;
    const t = n.tls orelse model.Tls{};
    // REALITY 必须伪装成真实浏览器指纹，未指定时默认 chrome。
    const fingerprint = t.fingerprint orelse if (t.reality != null) @as([]const u8, "chrome") else null;
    return .{
        .type = @tagName(n.type),
        .tag = n.name,
        .server = n.server,
        .server_port = n.port,
        .method = n.method,
        .password = n.password,
        .uuid = n.uuid,
        .flow = n.flow,
        .network = if (n.udp) null else "tcp",
        .tls = if (!needs_tls) null else .{
            .enabled = true,
            .server_name = t.server_name,
            .insecure = t.insecure,
            .alpn = if (t.alpn.len > 0) t.alpn else null,
            .utls = if (fingerprint) |fp| .{ .enabled = true, .fingerprint = fp } else null,
            .reality = if (t.reality) |r| .{ .enabled = true, .public_key = r.public_key, .short_id = r.short_id } else null,
        },
        .transport = if (n.transport) |tr| switch (tr.type) {
            .ws => .{ .type = "ws", .path = tr.path, .headers = if (tr.host) |h| .{ .Host = h } else null },
            .grpc => .{ .type = "grpc", .service_name = tr.service_name },
        } else null,
    };
}

const Node = struct {
    type: []const u8,
    tag: []const u8,
    server: []const u8,
    server_port: u16,
    method: ?[]const u8,
    password: ?[]const u8,
    uuid: ?[]const u8,
    flow: ?[]const u8,
    network: ?[]const u8,
    tls: ?struct {
        enabled: bool,
        server_name: ?[]const u8,
        insecure: bool,
        alpn: ?[]const []const u8,
        utls: ?struct { enabled: bool, fingerprint: []const u8 },
        reality: ?struct { enabled: bool, public_key: []const u8, short_id: []const u8 },
    },
    transport: ?struct {
        type: []const u8,
        path: ?[]const u8 = null,
        headers: ?struct { Host: []const u8 } = null,
        service_name: ?[]const u8 = null,
    },
};

const Route = struct {
    e: *Emitter,

    pub fn jsonStringify(self: Route, s: anytype) !void {
        const e = self.e;
        const eff = e.effectiveRules();
        try s.beginObject();

        try s.objectField("rules");
        try s.beginArray();
        try s.write(.{ .action = "sniff" });
        for (eff.rules) |r| {
            if (r.type == .final) continue;
            try s.beginObject();
            switch (r.type) {
                .geoip, .geosite => try e.field("rule_set", .{try ruleSetTag(e, r)}),
                else => try e.field(@tagName(r.type), .{r.value}),
            }
            if (std.mem.eql(u8, r.target, model.reject_name))
                try e.field("action", "reject")
            else
                try e.field("outbound", outboundTag(r.target));
            try s.endObject();
        }
        try s.endArray();

        try s.objectField("rule_set");
        try s.beginArray();
        var seen: std.StringHashMapUnmanaged(void) = .empty;
        for (eff.rules) |r| if (r.type == .geoip or r.type == .geosite) {
            const tag = try ruleSetTag(e, r);
            if ((seen.getOrPut(e.arena, tag) catch return e.oom()).found_existing) continue;
            const repo = if (r.type == .geoip) "sing-geoip" else "sing-geosite";
            try s.write(.{
                .type = "remote",
                .tag = tag,
                .format = "binary",
                .url = try e.print("https://raw.githubusercontent.com/SagerNet/{s}/rule-set/{s}.srs", .{ repo, tag }),
            });
        };
        try s.endArray();

        if (std.mem.eql(u8, eff.final, model.reject_name)) {
            try e.warn("sing-box 不能把「拒绝」设为兜底，已改为直连", .{});
            try e.field("final", "direct");
        } else try e.field("final", outboundTag(eff.final));
        try s.endObject();
    }
};

fn ruleSetTag(e: *Emitter, r: model.Rule) Emitter.Error![]const u8 {
    const lower = std.ascii.allocLowerString(e.arena, r.value) catch return e.oom();
    return e.print("{s}-{s}", .{ @tagName(r.type), lower });
}
