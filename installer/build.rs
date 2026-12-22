//! Embute o app já compilado. Rode antes `cargo build --release` na raiz,
//! ou use `scripts/gerar-instalador.ps1`, que faz tudo na ordem.

#[path = "../build/ico.rs"]
mod ico;

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let program = root.join("target/release/mare.exe");
    println!("cargo:rerun-if-changed={}", program.display());
    println!("cargo:rerun-if-changed=build.rs");
    let data = std::fs::read(&program).expect("compile o app antes: cargo build --release");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("mare.z"), miniz_oxide::deflate::compress_to_vec_zlib(&data, 9)).unwrap();
    println!("cargo:rustc-env=MARE_SIZE={}", data.len());

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(ico::write().to_str().unwrap());
    resource.set("ProductName", "Maré");
    resource.set("FileDescription", "Instalador do Maré");
    resource.set("LegalCopyright", "");
    // Sem isto o Windows pode supor que todo instalador precisa de administrador.
    resource.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
</assembly>"#,
    );
    resource.compile().unwrap();
}
