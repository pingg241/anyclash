//! 统一模型 → Xray JSON。
//!
//! Xray 没有「手动选择组」，也没有按顺序的故障转移，这里如实降级并给出提示：
//!   select   → 直接指向当前选中的节点（切换节点 = 重新编译 + 热重载）
//!   url_test → balancer(leastPing) + observatory
//!   fallback → 同 url_test，附带提示
//! balancer 的 selector 按 tag 前缀匹配，所以节点 tag 带上序号前缀「N|」以保证精确匹配。

const std = @import("std");
const model = @import("../model.zig");
const Emitter = @import("../compile.zig").Emitter;

pub fn emit(e: *Emitter) Emitter.Error!void {
    var probe: ?*const model.Group = null;
    for (e.p.groups) |*g| if (g.type != .select) {
        probe = g;
        break;
    };
    try e.s.write(.{
        .log = .{ .loglevel = if (e.p.log_level == .silent) "none" else @tagName(e.p.log_level) },
        .inbounds = .{.{
            .tag = "mixed-in",
            .listen = e.p.inbound.listen,
            .port = e.p.inbound.port,
            .protocol = "mixed",
            .settings = .{ .udp = true },
            .sniffing = .{ .enabled = true, .destOverride = .{ "http", "tls", "quic" }, .routeOnly = true },
        }},
        .outbounds = Outbounds{ .e = e },
        .routing = Routing{ .e = e },
        .observatory = if (probe) |g| Observatory{ .e = e, .g = g } else null,
        // 让 anycore-xray 能读到出站流量计数。
        .stats = struct {}{},
        .policy = .{ .system = .{ .statsOutboundUplink = true, .statsOutboundDownlink = true } },
    });
}

fn nodeTag(e: *Emitter, n: *const model.Node) Emitter.Error![]const u8 {
    const i = (@intFromPtr(n) - @intFromPtr(e.p.nodes.ptr)) / @sizeOf(model.Node);
    return e.print("{d}|{s}", .{ i, n.name });
}

const Outbounds = struct {
    e: *Emitter,
    pub fn jsonStringify(self: Outbounds, s: anytype) !void {
        try s.beginArray();
        for (self.e.p.nodes) |*n| try writeNode(self.e, s, n);
        try s.write(.{ .tag = model.direct_name, .protocol = "freedom" });
        try s.write(.{ .tag = model.reject_name, .protocol = "blackhole" });
        try s.endArray();
    }
};

fn writeNode(e: *Emitter, s: anytype, n: *const model.Node) Emitter.Error!void {
    const tag = try nodeTag(e, n);
    const stream = streamSettings(n);
    switch (n.type) {
        .shadowsocks => try s.write(.{
            .tag = tag,
            .protocol = "shadowsocks",
            .settings = .{ .servers = .{.{ .address = n.server, .port = n.port, .method = n.method.?, .password = n.password.? }} },
            .streamSettings = stream,
        }),
        .vless => try s.write(.{
            .tag = tag,
            .protocol = "vless",
            .settings = .{ .address = n.server, .port = n.port, .id = n.uuid.?, .encryption = "none", .flow = n.flow },
            .streamSettings = stream,
        }),
        .trojan => try s.write(.{
            .tag = tag,
            .protocol = "trojan",
            .settings = .{ .servers = .{.{ .address = n.server, .port = n.port, .password = n.password.? }} },
            .streamSettings = stream,
        }),
    }
}

fn streamSettings(n: *const model.Node) Stream {
    const needs_tls = n.type == .trojan or n.tls != null;
    const t = n.tls orelse model.Tls{};
    const fingerprint = t.fingerprint orelse if (t.reality != null) @as([]const u8, "chrome") else null;
    const tr = n.transport;
    return .{
        .network = if (tr) |x| @tagName(x.type) else "raw",
        .security = if (t.reality != null) "reality" else if (needs_tls) "tls" else "none",
        .tlsSettings = if (needs_tls and t.reality == null) .{
            .serverName = t.server_name,
            .allowInsecure = if (t.insecure) true else null,
            .fingerprint = fingerprint,
            .alpn = if (t.alpn.len > 0) t.alpn else null,
        } else null,
        .realitySettings = if (t.reality) |r| .{
            .serverName = t.server_name,
            .fingerprint = fingerprint.?,
            .publicKey = r.public_key,
            .shortId = r.short_id,
        } else null,
        .wsSettings = if (tr != null and tr.?.type == .ws) .{ .path = tr.?.path, .host = tr.?.host } else null,
        .grpcSettings = if (tr != null and tr.?.type == .grpc) .{ .serviceName = tr.?.service_name } else null,
    };
}

const Stream = struct {
    network: []const u8,
    security: []const u8,
    tlsSettings: ?struct {
        serverName: ?[]const u8,
        allowInsecure: ?bool,
        fingerprint: ?[]const u8,
        alpn: ?[]const []const u8,
    },
    realitySettings: ?struct {
        serverName: ?[]const u8,
        fingerprint: []const u8,
        publicKey: []const u8,
        shortId: []const u8,
    },
    wsSettings: ?struct { path: ?[]const u8, host: ?[]const u8 },
    grpcSettings: ?struct { serviceName: ?[]const u8 },
};

/// 规则目标在 Xray 中的落点：一个出站，或一个负载均衡器。
const Dest = union(enum) { outbound: []const u8, balancer: []const u8 };

fn dest(e: *Emitter, name: []const u8) Emitter.Error!Dest {
    return switch (model.resolve(e.p, name).?) {
        .direct => .{ .outbound = model.direct_name },
        .reject => .{ .outbound = model.reject_name },
        .node => |n| .{ .outbound = try nodeTag(e, n) },
        .group => |g| switch (g.type) {
            .select => blk: {
                try e.warn("Xray 不支持手动选择组「{s}」，已固定为当前选中的节点，切换时会热重载", .{g.name});
                break :blk dest(e, g.selected orelse g.members[0]);
            },
            .url_test, .fallback => .{ .balancer = g.name },
        },
    };
}

fn writeRule(e: *Emitter, s: anytype, match_key: ?[]const u8, match: []const u8, target: []const u8) Emitter.Error!void {
    try s.beginObject();
    try e.field("type", "field");
    if (match_key) |k| try e.field(k, .{match}) else try e.field("network", "tcp,udp");
    switch (try dest(e, target)) {
        .outbound => |t| try e.field("outboundTag", t),
        .balancer => |t| try e.field("balancerTag", t),
    }
    try s.endObject();
}

const Routing = struct {
    e: *Emitter,
    pub fn jsonStringify(self: Routing, s: anytype) !void {
        const e = self.e;
        const eff = e.effectiveRules();
        try s.beginObject();
        try e.field("domainStrategy", "IPIfNonMatch");

        try s.objectField("rules");
        try s.beginArray();
        for (eff.rules) |r| {
            const v = r.value;
            switch (r.type) {
                .final => continue,
                .domain => try writeRule(e, s, "domain", try e.print("full:{s}", .{v}), r.target),
                .domain_suffix => try writeRule(e, s, "domain", try e.print("domain:{s}", .{v}), r.target),
                .domain_keyword => try writeRule(e, s, "domain", try e.print("keyword:{s}", .{v}), r.target),
                .geosite => try writeRule(e, s, "domain", try e.print("geosite:{s}", .{v}), r.target),
                .ip_cidr => try writeRule(e, s, "ip", v, r.target),
                .geoip => try writeRule(e, s, "ip", try e.print("geoip:{s}", .{v}), r.target),
            }
        }
        try writeRule(e, s, null, "", eff.final);
        try s.endArray();

        try s.objectField("balancers");
        try s.beginArray();
        for (e.p.groups) |*g| if (g.type != .select) {
            if (g.type == .fallback)
                try e.warn("Xray 没有按顺序的故障转移，组「{s}」改为选延迟最低的节点", .{g.name});
            try s.write(.{
                .tag = g.name,
                .selector = try leafTags(e, g),
                .strategy = .{ .type = "leastPing" },
            });
        };
        try s.endArray();
        try s.endObject();
    }
};

/// 组展开成叶子节点的 tag（Xray 的 balancer 不能嵌套）。
fn leafTags(e: *Emitter, g: *const model.Group) Emitter.Error![]const []const u8 {
    var out: std.ArrayList([]const u8) = .empty;
    try collectLeaves(e, g, &out, 0);
    return out.items;
}

fn collectLeaves(e: *Emitter, g: *const model.Group, out: *std.ArrayList([]const u8), depth: u8) !void {
    for (g.members) |m| switch (model.resolve(e.p, m).?) {
        .node => |n| out.append(e.arena, try nodeTag(e, n)) catch return e.oom(),
        .group => |sub| {
            if (depth == 0) try e.warn("Xray 的负载均衡不能嵌套，组「{s}」已展开为其中的节点", .{g.name});
            try collectLeaves(e, sub, out, depth + 1);
        },
        .direct, .reject => try e.warn("Xray 的负载均衡组「{s}」不能包含直连或拒绝，已忽略", .{g.name}),
    };
}

const Observatory = struct {
    e: *Emitter,
    g: *const model.Group,
    pub fn jsonStringify(self: Observatory, s: anytype) !void {
        const e = self.e;
        var subjects: std.ArrayList([]const u8) = .empty;
        for (e.p.groups) |*g| if (g.type != .select) {
            try collectLeaves(e, g, &subjects, 1);
            if (g.interval_s != self.g.interval_s or !std.mem.eql(u8, g.test_url, self.g.test_url))
                try e.warn("Xray 只有一个全局测速器，所有组共用「{s}」的测速地址和间隔", .{self.g.name});
        };
        try s.write(.{
            .subjectSelector = subjects.items,
            .probeUrl = self.g.test_url,
            .probeInterval = try e.print("{d}s", .{self.g.interval_s}),
            .enableConcurrency = true,
        });
    }
};
