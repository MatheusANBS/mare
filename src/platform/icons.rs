//! Ícones dos programas, extraídos dos executáveis.

use crate::core::wide;
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO};

pub const SIZE: usize = 48;

/// Pixels RGBA de `SIZE` × `SIZE`, ou `None` se o programa não tem ícone.
pub fn extract(path: &str) -> Option<Vec<u8>> {
    let mut icon: HICON = std::ptr::null_mut();
    let mut id = 0;
    // SAFETY: pedimos um único ícone e há espaço para um; ele é destruído abaixo.
    unsafe {
        let side = SIZE as i32;
        let found = PrivateExtractIconsW(wide(path).as_ptr(), 0, side, side, &mut icon, &mut id, 1, 0);
        if found == 0 || found == u32::MAX || icon.is_null() {
            return None;
        }
        let pixels = pixels(icon);
        DestroyIcon(icon);
        pixels
    }
}

/// # Safety
/// `icon` precisa ser um ícone válido de `SIZE` × `SIZE`.
unsafe fn pixels(icon: HICON) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    if GetIconInfo(icon, &mut info) == 0 {
        return None;
    }
    let mut data = vec![0u8; SIZE * SIZE * 4];
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE as i32,
            biHeight: -(SIZE as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = if info.hbmColor.is_null() {
        0
    } else {
        let screen = GetDC(std::ptr::null_mut());
        let target = data.as_mut_ptr().cast();
        let lines = GetDIBits(
            screen,
            info.hbmColor,
            0,
            SIZE as u32,
            target,
            &mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(std::ptr::null_mut(), screen);
        DeleteObject(info.hbmColor);
        lines
    };
    DeleteObject(info.hbmMask);
    if lines == 0 {
        return None;
    }
    // Ícones antigos não têm alfa: melhor opacos do que invisíveis.
    let opaque = data.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        if opaque {
            pixel[3] = 255;
        }
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    #[test]
    fn extracts_the_explorer_icon() {
        let root = std::env::var("SystemRoot").unwrap();
        let pixels = super::extract(&format!("{root}\\explorer.exe")).unwrap();
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        assert!(super::extract("C:\\nao\\existe.exe").is_none());
    }
}
