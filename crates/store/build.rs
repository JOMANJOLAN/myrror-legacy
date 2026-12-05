fn main() {
    // 稳定版 Rust 不会自动追踪 migrate! 宏读取的整个目录；SQL 变化时必须重新展开迁移宏。
    println!("cargo:rerun-if-changed=../../migrations");
}
