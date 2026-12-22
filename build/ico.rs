//! Gera o .ico a partir do desenho da marca. Usado pelos dois build.rs.

#[allow(dead_code)]
#[path = "../src/platform/app_icon.rs"]
mod app_icon;

use std::path::PathBuf;

/// Grava o ícone na pasta de saída do Cargo.
pub fn write() -> PathBuf {
    let path = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("mare.ico");
    std::fs::write(&path, ico(&[16, 24, 32, 48, 64, 128, 256])).unwrap();
    path
}

/// Monta um .ico com imagens BMP de 32 bits.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| bmp(s)).collect();
    let mut out = vec![0, 0, 1, 0];
    out.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&size, image) in sizes.iter().zip(&images) {
        out.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += image.len() as u32;
    }
    out.extend(images.concat());
    out
}

fn bmp(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for value in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(value.to_le_bytes());
    }
    let rgba = app_icon::render(size, 0.56, app_icon::tide_rgb(0.4));
    for row in rgba.chunks_exact(size as usize * 4).rev() {
        out.extend(row.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    // Máscara de 1 bit, vazia: a transparência já está no canal alfa.
    out.resize(out.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
    out
}
