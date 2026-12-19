//! Resolve target-specific DisplayConfig evidence independently of the renderer.
use crate::Display;

impl Display {
    pub fn color_evidence(
        &mut self,
        modern: Option<(u32, i32)>,
        legacy: Option<u32>,
        pq: Option<bool>,
    ) {
        self.dxgi_pq = pq;
        if let Some((flags, mode)) = modern {
            self.color_query = "DisplayConfig 2";
            self.advanced_color = Some(flags & 2 != 0);
            self.color_limited = Some(flags & 8 != 0);
            self.hdr_user = Some(flags & 32 != 0);
            self.hdr_active = match mode {
                2 => Some(true),
                0 | 1 => Some(false),
                _ => pq,
            };
            self.hdr_supported = Some(flags & 16 != 0 || self.hdr_active == Some(true));
            self.wide_gamut = Some(flags & 64 != 0);
            self.color_mode = match mode {
                0 => "SDR",
                1 => "Wide gamut",
                2 => "HDR",
                _ => "Unknown",
            };
        } else {
            self.color_query = if legacy.is_some() {
                "DisplayConfig 1 + DXGI"
            } else {
                "DXGI"
            };
            self.advanced_color = legacy.map(|f| f & 2 != 0);
            self.color_limited = legacy.map(|f| f & 8 != 0);
            // Legacy advancedColorEnabled alone includes wide color / ACM.
            self.hdr_active = pq.or_else(|| self.advanced_color.filter(|b| !b));
            self.hdr_supported = if pq == Some(true) {
                Some(true)
            } else {
                legacy.filter(|f| f & 1 == 0).map(|_| false)
            };
            self.color_mode = if pq == Some(true) { "HDR" } else { "Unknown" };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hdr_preference_policy_and_desktop_signal_are_distinct() {
        for (flags, mode, enabled, active) in [
            (16, 0, false, false),
            (56, 0, true, false),
            (51, 2, true, true),
            (67, 1, false, false),
        ] {
            let mut d = Display::default();
            d.color_evidence(Some((flags, mode)), None, Some(!active));
            assert_eq!(d.hdr_user, Some(enabled));
            assert_eq!(d.hdr_active, Some(active));
            assert_eq!(d.hdr_supported, Some(flags & 16 != 0));
        }
    }
    #[test]
    fn legacy_wide_color_is_ambiguous_and_pq_is_evidence() {
        let mut d = Display::default();
        d.color_evidence(None, Some(3), None);
        assert_eq!(
            (d.hdr_user, d.hdr_active, d.hdr_supported),
            (None, None, None)
        );
        d.color_evidence(None, Some(3), Some(true));
        assert_eq!((d.hdr_active, d.hdr_supported), (Some(true), Some(true)));
    }
}
