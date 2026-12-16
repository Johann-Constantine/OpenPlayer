//! Resolve mpv's prefix-based adapter option from a fresh native inventory.
//! LUIDs are boot-local. Only persistent preferences use PCI IDs + description.
use crate::{GraphicsAdapter, Hardware};

impl GraphicsAdapter {
    pub fn id(&self) -> u64 {
        (self.luid.0 as u32 as u64) << 32 | u64::from(self.luid.1)
    }
    pub fn key(&self) -> String {
        format!("{}-{}-{}", self.vendor_id, self.device_id, self.name)
    }
    pub fn local(&self) -> bool {
        !self.remote && !self.software
    }
}

impl Hardware {
    pub fn renderer(&self, luid: Option<u64>, pci: Option<(u32, u32)>) -> Option<usize> {
        let mut matched = self.graphics.iter().enumerate().filter(|(_, a)| {
            a.local()
                && luid.is_none_or(|id| id == a.id())
                && pci.is_none_or(|pair| pair == (a.vendor_id, a.device_id))
        });
        let (index, _) = matched.next()?;
        ((luid.is_some() || pci.is_some()) && matched.next().is_none()).then_some(index)
    }

    pub fn resolve_gpu(
        &self,
        key: &str,
        priority: Option<u64>,
    ) -> Result<Option<&str>, &'static str> {
        if key == "auto" {
            return Ok(None);
        }
        let a = self
            .graphics
            .iter()
            .find(|a| {
                a.local()
                    && match key {
                        "performance" | "efficient" => Some(a.id()) == priority,
                        _ => key == a.key(),
                    }
            })
            .ok_or("Preferred GPU unavailable. Using automatic selection.")?;
        let name = a.name.to_lowercase();
        if name.is_empty()
            || name == "help"
            || a.name.contains(char::is_control)
            || self
                .graphics
                .iter()
                .filter(|g| g.name.to_lowercase().starts_with(&name))
                .count()
                != 1
        {
            return Err("Adapter description is ambiguous. Using automatic selection.");
        }
        Ok(Some(&a.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hybrid_selection_and_evidence_are_independent() {
        let intel = GraphicsAdapter {
            name: "Intel UHD".into(),
            vendor_id: 0x8086,
            luid: (0, 1),
            ..Default::default()
        };
        let rtx = GraphicsAdapter {
            name: "NVIDIA RTX 3060".into(),
            vendor_id: 0x10de,
            device_id: 17,
            luid: (-1, 2),
            ..Default::default()
        };
        let mut h = Hardware {
            graphics: vec![intel, rtx.clone()],
            ..Default::default()
        };
        assert_eq!(h.renderer(None, None), None);
        assert_eq!(h.renderer(Some(0xffffffff00000002), None), Some(1));
        assert_eq!(h.renderer(Some(1), Some((0x10de, 17))), None);
        assert_eq!(h.renderer(None, Some((0x10de, 17))), Some(1));
        assert_eq!(
            h.resolve_gpu("performance", Some(rtx.id())),
            Ok(Some("NVIDIA RTX 3060"))
        );
        assert_eq!(h.resolve_gpu("efficient", Some(1)), Ok(Some("Intel UHD")));
        assert_eq!(h.resolve_gpu(&rtx.key(), None), Ok(Some("NVIDIA RTX 3060")));
        assert_eq!(h.resolve_gpu("auto", None), Ok(None));
        assert!(h.resolve_gpu("arbitrary", None).is_err());
        h.graphics.push(GraphicsAdapter {
            name: "NVIDIA RTX 3060 Ti".into(),
            luid: (0, 3),
            ..rtx.clone()
        });
        assert!(h.resolve_gpu(&rtx.key(), None).is_err());
        assert_eq!(h.renderer(None, Some((0x10de, 17))), None);
        h.graphics[1].remote = true;
        h.graphics[2].software = true;
        assert_eq!(h.renderer(None, Some((0x10de, 17))), None);
    }
}
