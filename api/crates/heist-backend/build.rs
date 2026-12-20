// `sqlx::migrate!()` lit ces fichiers à la compilation, sans que Cargo le sache.
fn main() {
    println!("cargo::rerun-if-changed=migrations");
    println!("cargo::rerun-if-changed=sqlx.toml");
}
