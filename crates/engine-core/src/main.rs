use frockzee_engine_core::engine_info;

fn main() {
    let info = engine_info();
    println!("{} engine v{}", info.name, info.version);
    println!("Fondasi proyek siap dikembangkan.");
}
