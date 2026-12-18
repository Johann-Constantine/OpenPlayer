//! Stage contracts shared by admission, comparison, diagnostics and matrix tests.
use crate::effects::{Effects, Provider, Upscale};

pub(crate) fn supports_vendor(provider: Provider, vendor: Option<u32>) -> bool {
    match provider {
        Provider::Nvidia | Provider::Hdr | Provider::NvidiaHdr => vendor == Some(0x10de),
        Provider::Intel => vendor == Some(0x8086),
        Provider::Motion => vendor == Some(0x1002), // direct AMF only
        Provider::Standard => vendor.is_some(),
        Provider::Off => false,
    }
}

pub(crate) fn compatible_surface(mode: Provider, format: Option<&str>, depth: Option<u8>) -> bool {
    matches!((format, depth), (Some("nv12"), Some(8)))
        || matches!(
            mode,
            Provider::Standard
                | Provider::Nvidia
                | Provider::Intel
                | Provider::Motion
                | Provider::Hdr
                | Provider::NvidiaHdr
        ) && matches!((format, depth), (Some("p010" | "p010le"), Some(10)))
}

pub(crate) fn validate_stack(e: Effects) -> Result<(), &'static str> {
    if matches!(
        e.provider,
        Provider::Standard | Provider::Nvidia | Provider::Intel
    ) && e.upscale != Upscale::Off
    {
        return Err("D3D11 scaling replaces the shader upscaler. Choose one expansion stage.");
    }
    if e.provider.hdr()
        && (Effects {
            provider: Provider::Off,
            ..e
        }) != Effects::ORIGINAL
    {
        return Err("RTX HDR outputs PQ. The creative hooks require SDR.");
    }
    if e.restore && e.fast() {
        return Err("Fast modes already define their restoration stage");
    }
    if e.denoise && e.upscale == Upscale::FastC {
        return Err("Fast C already denoises during scaling");
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub enum State {
    #[default]
    Bypassed,
    Available,
    Requested,
    Initialized,
    Active,
    Suspended,
    Failed,
}
pub(crate) fn state(status: &str, enabled: bool, installed: bool) -> State {
    if !enabled || status == "Bypassed" {
        return State::Bypassed;
    }
    match status {
        "Failed" | "Automatically disabled" => State::Failed,
        "Available" => State::Available,
        "Suspended" => State::Suspended,
        "Requested" | "Waiting for video" => State::Requested,
        "Active" | "Active and confirmed" if installed => State::Active,
        _ if installed => State::Initialized,
        _ => State::Suspended,
    }
}

/// Classify the negotiated plan for UI. The planner never treats a cost as a format error.
pub(crate) fn classification(r: &crate::enhancement::Report) -> &'static str {
    let e = r.requested;
    if r.status == "Memory protection" || r.provider.status == "Memory protection" {
        return "Unsafe";
    }
    if r.status == "Confirmation required" || r.provider.status == "Confirmation required" {
        return "Expensive";
    }
    if matches!(r.provider.status, "Failed" | "Automatically disabled")
        || r.display_motion.status == "Failed"
        || r.shader_status == "Failed"
    {
        return "Activation failed";
    }
    if matches!(r.provider.status, "Unavailable" | "Unsupported input") {
        return if r.provider.alternative {
            "Alternative available · try FFmpeg"
        } else {
            "Unsupported"
        };
    }
    if matches!(r.status, "Unsupported" | "Failed") || r.display_motion.status == "Unsupported" {
        return "Unsupported";
    }
    if r.provider.conversion.is_some() {
        return "Compatible with conversion";
    }
    if e.smart.is_some() && e.sharpen > 0 {
        return "Redundant";
    }
    if e.upscale == Upscale::Fsrcnn && e.chroma == crate::effects::Chroma::Krig {
        return "Expensive";
    }
    if e.provider != Provider::Off || !r.display_motion.status.is_empty() {
        return "Experimental";
    }
    "Compatible"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negotiated_is_not_proof_of_activity() {
        assert!(matches!(state("Available", true, false), State::Available));
        assert!(matches!(
            state("Initializing", true, true),
            State::Initialized
        ));
        assert!(matches!(
            state("Requested but unconfirmed", true, true),
            State::Initialized
        ));
        assert!(matches!(state("Active", true, true), State::Active));
        assert!(matches!(state("Active", false, true), State::Bypassed));
        assert!(matches!(state("Active", true, false), State::Suspended));
        assert!(matches!(state("Failed", true, false), State::Failed));
    }
}
