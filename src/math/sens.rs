/// Physical mouse distance (cm) for one full 360-degree turn.
pub fn cm_per_360(dpi: f32, sens: f32, yaw_deg_per_count: f32) -> f32 {
    let denom = (dpi * sens * yaw_deg_per_count).max(1e-6);
    (360.0 / denom) * 2.54
}

/// Game sensitivity that yields the given cm/360 at `dpi` and `yaw_deg_per_count`.
pub fn sens_from_cm360(dpi: f32, cm360: f32, yaw_deg_per_count: f32) -> f32 {
    let denom = (dpi * cm360 * yaw_deg_per_count).max(1e-6);
    (360.0 * 2.54) / denom
}

/// Degrees of rotation per raw mouse count from DPI and physical cm/360.
pub fn deg_per_count(dpi: f32, cm360: f32) -> f32 {
    let denom = (dpi * cm360).max(1e-6);
    (360.0 * 2.54) / denom
}

/// Effective DPI (source game units).
pub fn edpi(dpi: f32, sens: f32) -> f32 {
    dpi * sens
}

/// Convert sensitivity from one game/DPI to another preserving physical cm/360.
pub fn convert_sens(
    source_sens: f32,
    source_yaw: f32,
    source_dpi: f32,
    target_yaw: f32,
    target_dpi: f32,
) -> f32 {
    let ty = target_yaw.max(1e-6);
    let td = target_dpi.max(1e-6);
    source_sens * (source_yaw / ty) * (source_dpi / td)
}

/// Convert horizontal FOV (degrees) to vertical FOV (degrees) for a given aspect ratio (w/h).
pub fn hfov_to_vfov(hfov_deg: f32, aspect: f32) -> f32 {
    let half_h = (hfov_deg.clamp(1.0, 175.0) * 0.5).to_radians();
    (2.0 * (half_h.tan() / aspect.max(0.2)).atan()).to_degrees()
}

/// Convert vertical FOV (degrees) to horizontal FOV (degrees) for a given aspect ratio (w/h).
#[allow(dead_code)]
pub fn vfov_to_hfov(vfov_deg: f32, aspect: f32) -> f32 {
    let half_v = (vfov_deg.clamp(1.0, 175.0) * 0.5).to_radians();
    (2.0 * (half_v.tan() * aspect.max(0.2)).atan()).to_degrees()
}

/// Monitor-distance / focal-length ADS sensitivity multiplier.
///
/// - `md_coeff == 0.0`: 0% Monitor Distance (focal-length / exact small-angle tangent match)
/// - `md_coeff > 0.0`: e.g. `1.0` = 100% MDH, `1.3333` = 133% MDH (CoD default relative ADS)
pub fn ads_multiplier(hip_fov_deg: f32, ads_fov_deg: f32, md_coeff: f32) -> f32 {
    let hip_t = (hip_fov_deg.clamp(1.0, 170.0) * 0.5).to_radians().tan();
    let ads_t = (ads_fov_deg.clamp(1.0, 170.0) * 0.5).to_radians().tan();
    if md_coeff.abs() < 1e-4 {
        (ads_t / hip_t.max(1e-6)).max(0.01)
    } else {
        let num = (md_coeff * ads_t).atan();
        let den = (md_coeff * hip_t).atan().max(1e-6);
        (num / den).max(0.01)
    }
}

/// Calculate physical degrees needed for a 180-degree flick relative to mousepad width.
pub fn turns_per_pad(cm360: f32, mousepad_width_cm: f32) -> f32 {
    (mousepad_width_cm / cm360.max(1e-3)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valorant_cm360_known_value() {
        // 800 DPI * 0.4 sens * 0.07 yaw => 40.8214 cm/360
        let cm = cm_per_360(800.0, 0.4, 0.07);
        assert!((cm - 40.8214).abs() < 0.01);
        let back = sens_from_cm360(800.0, cm, 0.07);
        assert!((back - 0.4).abs() < 1e-5);
    }

    #[test]
    fn convert_valorant_to_cs2_and_back() {
        let cs2 = convert_sens(0.4, 0.07, 800.0, 0.022, 800.0);
        assert!((cs2 - 1.2727).abs() < 0.002);
        let cm_val = cm_per_360(800.0, 0.4, 0.07);
        let cm_cs = cm_per_360(800.0, cs2, 0.022);
        assert!((cm_val - cm_cs).abs() < 0.001);
    }

    #[test]
    fn convert_with_dpi_change() {
        let val_1600 = convert_sens(0.4, 0.07, 800.0, 0.07, 1600.0);
        assert!((val_1600 - 0.2).abs() < 1e-5);
    }

    #[test]
    fn ads_scaling_focal_and_mdh() {
        assert!((ads_multiplier(103.0, 103.0, 0.0) - 1.0).abs() < 1e-5);
        assert!((ads_multiplier(103.0, 103.0, 1.3333) - 1.0).abs() < 1e-5);
        let m0 = ads_multiplier(103.0, 51.5, 0.0);
        let m1 = ads_multiplier(103.0, 51.5, 1.0);
        assert!(m0 < m1 && m0 > 0.2 && m1 < 1.0);
    }
}
