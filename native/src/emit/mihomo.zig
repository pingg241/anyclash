//! 统一模型 → mihomo 配置。先写成 JSON（YAML 的子集），再由 yaml.zig 转成易读的 YAML。

const std = @import("std");
const model = @import("../model.zig");
const Emitter = @import("../compile.zig").Emitter;

pub fn emit(e: *Emitter) Emitter.Error!void {
    const loopback = std.mem.eql(u8, e.p.inbound.listen, "127.0.0.1") or std.mem.eql(u8, e.p.inbound.listen, "::1");
    try e.s.write(.{
        .@"mixed-port" = e.p.inbound.port,
        .@"allow-lan" = !loopback,
        .@"bind-address" = if (loopback) null else e.p.inbound.listen,
        // 三种模式统一用规则表达，切换模式时三个内核的行为完全一致。
        .mode = "rule",
        .@"log-level" = @tagName(e.p.log_level),
        .proxies = Proxies{ .e = e },
        .@"proxy-groups" = Groups{ .e = e },
        .rules = Rules{ .e = e },
    });
}

const Proxies = struct {
    e: *Emitter,
    pub fn jsonStringify(self: Proxies, s: anytype) !void {
        try s.beginArray();
        for (self.e.p.nodes) |*n| try s.write(proxy(n));
        try s.endArray();
    }
};

fn proxy(n: *const model.Node) Proxy {
    const t = n.tls orelse model.Tls{};
    const tr = n.transport;
    return .{
        .name = n.name,
        .type = switch (n.type) {
            .shadowsocks => "ss",
            .vless => "vless",
            .trojan => "trojan",
        },
        .server = n.server,
        .port = n.port,
        .cipher = n.method,
        .password = n.password,
        .uuid = n.uuid,
        .flow = n.flow,
        .udp = n.udp,
        .tls = if (n.type == .vless) n.tls != null else null,
        .servername = if (n.type == .vless) t.server_name else null,
        .sni = if (n.type == .trojan) t.server_name else null,
        .@"skip-cert-verify" = if (n.tls != null) t.insecure else null,
        .@"client-fingerprint" = t.fingerprint orelse if (t.reality != null) @as([]const u8, "chrome") else null,
        .alpn = if (t.alpn.len > 0) t.alpn else null,
        .@"reality-opts" = if (t.reality) |r| .{ .@"public-key" = r.public_key, .@"short-id" = r.short_id } else null,
        .network = if (tr) |x| @tagName(x.type) else null,
        .@"ws-opts" = if (tr != null and tr.?.type == .ws)
            .{ .path = tr.?.path, .headers = if (tr.?.host) |h| .{ .Host = h } else null }
        else
            null,
        .@"grpc-opts" = if (tr != null and tr.?.type == .grpc) .{ .@"grpc-service-name" = tr.?.service_name } else null,
    };
}

const Proxy = struct {
    name: []const u8,
    type: []const u8,
    server: []const u8,
    port: u16,
    cipher: ?[]const u8,
    password: ?[]const u8,
    uuid: ?[]const u8,
    flow: ?[]const u8,
    udp: bool,
    tls: ?bool,
    servername: ?[]const u8,
    sni: ?[]const u8,
    @"skip-cert-verify": ?bool,
    @"client-fingerprint": ?[]const u8,
    alpn: ?[]const []const u8,
    @"reality-opts": ?struct { @"public-key": []const u8, @"short-id": []const u8 },
    network: ?[]const u8,
    @"ws-opts": ?struct { path: ?[]const u8, headers: ?struct { Host: []const u8 } },
    @"grpc-opts": ?struct { @"grpc-service-name": ?[]const u8 },
};

const Groups = struct {
    e: *Emitter,
    pub fn jsonStringify(self: Groups, s: anytype) !void {
        try s.beginArray();
        for (self.e.p.groups) |g| {
            const probe = g.type != .select;
            try s.write(.{
                .name = g.name,
                .type = switch (g.type) {
                    .select => "select",
                    .url_test => "url-test",
                    .fallback => "fallback",
                },
                .proxies = g.members,
                .url = if (probe) g.test_url else null,
                .interval = if (probe) g.interval_s else null,
            });
        }
        try s.endArray();
    }
};

const Rules = struct {
    e: *Emitter,
    pub fn jsonStringify(self: Rules, s: anytype) !void {
        const eff = self.e.effectiveRules();
        try s.beginArray();
        for (eff.rules) |r| {
            if (r.type == .final) continue;
            const kind = switch (r.type) {
                .domain => "DOMAIN",
                .domain_suffix => "DOMAIN-SUFFIX",
                .domain_keyword => "DOMAIN-KEYWORD",
                .ip_cidr => "IP-CIDR",
                .geoip => "GEOIP",
                .geosite => "GEOSITE",
                .final => unreachable,
            };
            try s.write(try self.e.print("{s},{s},{s}", .{ kind, r.value, r.target }));
        }
        try s.write(try self.e.print("MATCH,{s}", .{eff.final}));
        try s.endArray();
    }
};
