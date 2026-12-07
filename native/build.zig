const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{ .preferred_optimize_mode = .fast });

    const strip = optimize != .debug;

    const mod = b.addModule("anyclash", .{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
        .strip = strip,
    });
    mod.addAnonymousImport("example_profile", .{ .root_source_file = b.path("../examples/profile.json") });

    // 给 Flutter（dart:ffi）与 Android（JNI）加载的动态库。
    const lib = b.addLibrary(.{ .name = "anyclash", .linkage = .dynamic, .root_module = mod });
    b.installArtifact(lib);
    b.getInstallStep().dependOn(&b.addInstallHeaderFile(b.path("include/anyclash.h"), "anyclash.h").step);

    const cli = b.addExecutable(.{
        .name = "anyclash",
        .root_module = b.createModule(.{
            .root_source_file = b.path("src/cli.zig"),
            .target = target,
            .optimize = optimize,
            .strip = strip,
            .imports = &.{.{ .name = "anyclash", .module = mod }},
        }),
    });
    b.installArtifact(cli);

    const tests = b.addTest(.{ .root_module = mod });
    b.step("test", "运行单元测试").dependOn(&b.addRunArtifact(tests).step);
}
