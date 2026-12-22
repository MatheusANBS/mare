//! Ícone e dados de versão do executável.

#[path = "build/ico.rs"]
mod ico;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/ico.rs");
    println!("cargo:rerun-if-changed=src/platform/app_icon.rs");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(ico::write().to_str().unwrap());
    resource.set("ProductName", "Maré");
    resource.set("FileDescription", "Maré");
    resource.set("LegalCopyright", "");
    resource.compile().unwrap();
}
