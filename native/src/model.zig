//! 统一配置模型：界面只编辑这一份，三个内核的原生配置都由它编译而来。
//! JSON 表示与字段名一一对应（snake_case），见 docs/architecture.md「统一配置模型」。

const std = @import("std");

pub const Profile = struct {
    mode: Mode = .rule,
    log_level: LogLevel = .warning,
    inbound: Inbound = .{},
    nodes: []const Node = &.{},
    groups: []const Group = &.{},
    rules: []const Rule = &.{},
};

pub const Mode = enum { rule, global, direct };
pub const LogLevel = enum { debug, info, warning, @"error", silent };

pub const Inbound = struct {
    listen: []const u8 = "127.0.0.1",
    port: u16 = 7890,
};

pub const Protocol = enum { shadowsocks, vless, trojan };

pub const Node = struct {
    name: []const u8,
    type: Protocol,
    server: []const u8,
    port: u16,
    /// shadowsocks
    method: ?[]const u8 = null,
    /// shadowsocks、trojan
    password: ?[]const u8 = null,
    /// vless
    uuid: ?[]const u8 = null,
    flow: ?[]const u8 = null,
    udp: bool = true,
    tls: ?Tls = null,
    transport: ?Transport = null,
};

pub const Tls = struct {
    server_name: ?[]const u8 = null,
    insecure: bool = false,
    fingerprint: ?[]const u8 = null,
    alpn: []const []const u8 = &.{},
    reality: ?Reality = null,
};

pub const Reality = struct {
    public_key: []const u8,
    short_id: []const u8 = "",
};

pub const Transport = struct {
    type: enum { ws, grpc },
    path: ?[]const u8 = null,
    host: ?[]const u8 = null,
    service_name: ?[]const u8 = null,
};

pub const Group = struct {
    name: []const u8,
    type: enum { select, url_test, fallback },
    members: []const []const u8,
    /// select 组当前选中的成员；为空时取第一个。
    selected: ?[]const u8 = null,
    test_url: []const u8 = "https://www.gstatic.com/generate_204",
    interval_s: u32 = 300,
};

pub const Rule = struct {
    type: enum { domain, domain_suffix, domain_keyword, ip_cidr, geoip, geosite, final },
    value: []const u8 = "",
    target: []const u8,
};

/// 规则或组成员指向的目标。
pub const Target = union(enum) {
    direct,
    reject,
    node: *const Node,
    group: *const Group,
};

pub const direct_name = "DIRECT";
pub const reject_name = "REJECT";

pub fn parse(arena: std.mem.Allocator, json: []const u8) !Profile {
    return std.json.parseFromSliceLeaky(Profile, arena, json, .{
        .ignore_unknown_fields = true,
        .allocate = .alloc_always,
    });
}

/// 校验名字唯一、引用存在、组成员不为空、无环。
/// 合法时返回 null，否则返回一条给人看的错误信息（指明是哪一项）。
pub fn validate(arena: std.mem.Allocator, p: Profile) !?[]const u8 {
    for (p.nodes, 0..) |n, i| {
        if (isBuiltin(n.name)) return fmt(arena, "节点「{s}」与内置目标重名", .{n.name});
        for (p.nodes[0..i]) |m| if (eql(n.name, m.name)) return fmt(arena, "节点「{s}」重名", .{n.name});
        const missing: ?[]const u8 = switch (n.type) {
            .shadowsocks => if (n.method == null) "method" else if (n.password == null) "password" else null,
            .vless => if (n.uuid == null) "uuid" else null,
            .trojan => if (n.password == null) "password" else null,
        };
        if (missing) |f| return fmt(arena, "节点「{s}」缺少 {s}", .{ n.name, f });
    }
    for (p.groups, 0..) |*g, i| {
        if (isBuiltin(g.name) or findNode(p, g.name) != null)
            return fmt(arena, "组「{s}」与节点或内置目标重名", .{g.name});
        for (p.groups[0..i]) |h| if (eql(g.name, h.name)) return fmt(arena, "组「{s}」重名", .{g.name});
        if (g.members.len == 0) return fmt(arena, "组「{s}」没有成员", .{g.name});
        for (g.members) |m| {
            const t = resolve(p, m) orelse return fmt(arena, "组「{s}」的成员「{s}」不存在", .{ g.name, m });
            if (t == .group and reaches(p, t.group, g, 0))
                return fmt(arena, "组「{s}」与「{s}」循环引用", .{ g.name, m });
        }
    }
    for (p.rules) |r| if (resolve(p, r.target) == null)
        return fmt(arena, "规则目标「{s}」不存在", .{r.target});
    return null;
}

pub fn resolve(p: Profile, name: []const u8) ?Target {
    if (eql(name, direct_name)) return .direct;
    if (eql(name, reject_name)) return .reject;
    if (findNode(p, name)) |n| return .{ .node = n };
    for (p.groups) |*g| if (eql(g.name, name)) return .{ .group = g };
    return null;
}

pub fn findNode(p: Profile, name: []const u8) ?*const Node {
    for (p.nodes) |*n| if (eql(n.name, name)) return n;
    return null;
}

/// 「全局」模式与「规则」模式兜底使用的目标：第一个组，否则第一个节点，否则直连。
pub fn defaultTarget(p: Profile) []const u8 {
    if (p.groups.len > 0) return p.groups[0].name;
    if (p.nodes.len > 0) return p.nodes[0].name;
    return direct_name;
}

/// from 是否（经由组成员）能到达 to。depth 防御超深嵌套。
fn reaches(p: Profile, from: *const Group, to: *const Group, depth: u8) bool {
    if (from == to or depth > 32) return true;
    for (from.members) |m| if (resolve(p, m)) |t| {
        if (t == .group and reaches(p, t.group, to, depth + 1)) return true;
    };
    return false;
}

fn isBuiltin(name: []const u8) bool {
    return eql(name, direct_name) or eql(name, reject_name);
}

fn eql(a: []const u8, b: []const u8) bool {
    return std.mem.eql(u8, a, b);
}

fn fmt(arena: std.mem.Allocator, comptime f: []const u8, args: anytype) !?[]const u8 {
    return try std.fmt.allocPrint(arena, f, args);
}
