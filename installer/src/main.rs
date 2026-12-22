#![windows_subsystem = "windows"]

fn main() {
    let payload = mare::setup::Payload {
        compressed: include_bytes!(concat!(env!("OUT_DIR"), "/mare.z")),
        size: env!("MARE_SIZE").parse().expect("tamanho definido pelo build.rs"),
    };
    std::process::exit(mare::setup::install(payload));
}
