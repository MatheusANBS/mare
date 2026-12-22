//! Leitura do estado da memória física.

use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemorySnapshot {
    pub total: u64,
    pub available: u64,
}

impl MemorySnapshot {
    pub fn read() -> Option<Self> {
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `status` é válido e `dwLength` informa o tamanho correto.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
        ok.then_some(Self {
            total: status.ullTotalPhys,
            available: status.ullAvailPhys,
        })
    }

    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    /// Fração em uso, de 0 a 1.
    pub fn ratio(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.used() as f64 / self.total as f64) as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plausible_values_from_this_machine() {
        let snapshot = MemorySnapshot::read().expect("leitura de memória");
        assert!(snapshot.total > 512 * 1024 * 1024);
        assert!(snapshot.available <= snapshot.total);
        assert!((0.0..=1.0).contains(&snapshot.ratio()));
    }

    #[test]
    fn empty_snapshot_does_not_divide_by_zero() {
        assert_eq!(MemorySnapshot::default().ratio(), 0.0);
    }
}
