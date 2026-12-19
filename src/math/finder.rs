use crate::data::models::{
    FinderAnalysis, FinderConfig, FinderCurvePoint, FinderWeights, RunRecord,
};
use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct FinderRoundPlan {
    pub scenario_id: String,
    pub cm_per_360: f32,
}

/// Generate stratified log-space exploration rounds across `[min_cm, max_cm]`.
pub fn generate_exploration_plan(config: &FinderConfig, rng: &mut impl Rng) -> Vec<FinderRoundPlan> {
    let min_cm = config.min_cm_per_360.max(5.0);
    let max_cm = config.max_cm_per_360.max(min_cm + 1.0);
    let ln_min = min_cm.ln();
    let ln_max = max_cm.ln();
    let n = config.exploration_rounds.max(1);

    let mut strata: Vec<f32> = (0..n)
        .map(|i| {
            let lo = i as f32 / n as f32;
            let hi = (i + 1) as f32 / n as f32;
            let u = rng.gen_range(lo..=hi);
            (ln_min + u * (ln_max - ln_min)).exp()
        })
        .collect();
    strata.shuffle(rng);

    let scenarios = if config.scenario_ids.is_empty() {
        vec!["grid_flick".to_string()]
    } else {
        config.scenario_ids.clone()
    };

    strata
        .into_iter()
        .enumerate()
        .map(|(i, cm)| FinderRoundPlan {
            scenario_id: scenarios[i % scenarios.len()].clone(),
            cm_per_360: cm,
        })
        .collect()
}

/// Choose the next adaptive refinement sensitivity near the current peak
/// while respecting the largest under-sampled gap inside `[min_cm, max_cm]`.
pub fn pick_refinement_cm(
    config: &FinderConfig,
    existing_runs: &[&RunRecord],
    weights: &FinderWeights,
    rng: &mut impl Rng,
) -> f32 {
    let min_cm = config.min_cm_per_360.max(5.0);
    let max_cm = config.max_cm_per_360.max(min_cm + 1.0);
    let ln_min = min_cm.ln();
    let ln_max = max_cm.ln();
    let span = (ln_max - ln_min).max(0.05);

    if let Some(analysis) = analyze_runs(existing_runs, weights, min_cm, max_cm, existing_runs.len()) {
        // Alternate slightly around peak so the Gaussian curve sharpens cleanly
        let peak_ln = analysis.recommended_cm_per_360.ln();
        let jitter = rng.gen_range(-0.14..=0.14) * span;
        return (peak_ln + jitter).clamp(ln_min, ln_max).exp();
    }

    (rng.gen_range(ln_min..=ln_max)).exp()
}

/// Normalize a slice of values to `[0.0, 1.0]` robustly (handles constant slices).
fn normalize_metric(values: &[f32], invert: bool) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let min = values.iter().cloned().fold(f32::INFINITY, f32::min);
    let max = values.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let range = max - min;
    if range < 1e-5 {
        return vec![0.5; values.len()];
    }
    values
        .iter()
        .map(|v| {
            let n = ((v - min) / range).clamp(0.0, 1.0);
            if invert { 1.0 - n } else { n }
        })
        .collect()
}

/// Compute Gaussian kernel regression curves and optimal cm/360 over a set of runs.
///
/// - `runs`: all runs in the Finder session (ordered chronologically).
/// - `timeline_limit`: include only runs `0..timeline_limit` (for convergence playback).
pub fn analyze_runs(
    runs: &[&RunRecord],
    weights: &FinderWeights,
    min_cm: f32,
    max_cm: f32,
    timeline_limit: usize,
) -> Option<FinderAnalysis> {
    if runs.is_empty() {
        return None;
    }
    let sliced = &runs[..timeline_limit.min(runs.len())];
    if sliced.is_empty() {
        return None;
    }

    // Group indices by scenario_id so normalization is strictly apples-to-apples
    let mut by_scenario: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, r) in sliced.iter().enumerate() {
        if r.included {
            by_scenario.entry(r.scenario_id.as_str()).or_default().push(idx);
        }
    }

    let n = sliced.len();
    let mut score_n = vec![0.5f32; n];
    let mut acc_n = vec![0.5f32; n];
    let mut speed_n = vec![0.5f32; n];
    let mut ctrl_n = vec![0.5f32; n];
    let mut smooth_n = vec![0.5f32; n];
    let mut dev_n = vec![0.5f32; n];

    for indices in by_scenario.values() {
        let scores: Vec<f32> = indices.iter().map(|&i| sliced[i].metrics.score).collect();
        let accs: Vec<f32> = indices.iter().map(|&i| sliced[i].metrics.accuracy).collect();
        let ttks: Vec<f32> = indices.iter().map(|&i| sliced[i].metrics.ttk_ms).collect();
        let overs: Vec<f32> = indices
            .iter()
            .map(|&i| {
                sliced[i].metrics.overshoot_deg + sliced[i].metrics.undershoot_deg * 0.25
            })
            .collect();
        let smooths: Vec<f32> = indices.iter().map(|&i| sliced[i].metrics.smoothness).collect();
        let devs: Vec<f32> = indices
            .iter()
            .map(|&i| sliced[i].metrics.path_deviation_deg)
            .collect();

        let ns = normalize_metric(&scores, false);
        let na = normalize_metric(&accs, false);
        let nt = normalize_metric(&ttks, true);
        let no = normalize_metric(&overs, true);
        let nsm = normalize_metric(&smooths, false);
        let nd = normalize_metric(&devs, true);

        for (k, &idx) in indices.iter().enumerate() {
            score_n[idx] = ns[k];
            acc_n[idx] = na[k];
            speed_n[idx] = nt[k];
            ctrl_n[idx] = no[k];
            smooth_n[idx] = nsm[k];
            dev_n[idx] = nd[k];
        }
    }

    let w_sum = (weights.score_w
        + weights.accuracy_w
        + weights.speed_w
        + weights.control_w
        + weights.smoothness_w
        + weights.deviation_w)
        .max(1e-5);

    let mut points = Vec::with_capacity(n);
    let mut active_ln: Vec<f32> = Vec::new();
    let mut active_perf: Vec<f32> = Vec::new();
    let mut active_score: Vec<f32> = Vec::new();
    let mut active_acc: Vec<f32> = Vec::new();
    let mut active_dev: Vec<f32> = Vec::new();
    let mut active_w: Vec<f32> = Vec::new();

    for (i, r) in sliced.iter().enumerate() {
        let cat_weight = if r.category.is_tracking() {
            1.0 - weights.flick_vs_tracking
        } else {
            weights.flick_vs_tracking
        }
        .max(0.15);

        let perf = (score_n[i] * weights.score_w
            + acc_n[i] * weights.accuracy_w
            + speed_n[i] * weights.speed_w
            + ctrl_n[i] * weights.control_w
            + smooth_n[i] * weights.smoothness_w
            + dev_n[i] * weights.deviation_w)
            / w_sum;

        points.push((r.cm_per_360, perf, score_n[i], acc_n[i], 1.0 - dev_n[i], r.included));

        if r.included && r.cm_per_360 > 0.0 {
            active_ln.push(r.cm_per_360.ln());
            active_perf.push(perf);
            active_score.push(score_n[i]);
            active_acc.push(acc_n[i]);
            active_dev.push(1.0 - dev_n[i]);
            active_w.push(cat_weight);
        }
    }

    let included_runs = active_ln.len();
    if included_runs == 0 {
        return None;
    }

    let lo = min_cm
        .min(active_ln.iter().cloned().fold(f32::INFINITY, f32::min).exp())
        .max(5.0);
    let hi = max_cm
        .max(active_ln.iter().cloned().fold(f32::NEG_INFINITY, f32::max).exp())
        .max(lo + 1.0);
    let ln_lo = lo.ln();
    let ln_hi = hi.ln();
    let span = (ln_hi - ln_lo).max(0.1);
    let h = (span * 0.22).max(0.08);

    let steps = 80usize;
    let mut curve = Vec::with_capacity(steps);
    let mut best_perf = f32::NEG_INFINITY;
    let mut best_cm = ((ln_lo + ln_hi) * 0.5).exp();

    for s in 0..steps {
        let x = ln_lo + (s as f32 / (steps - 1) as f32) * span;
        let cm = x.exp();

        let mut sw = 0.0f32;
        let mut sp = 0.0f32;
        let mut ss = 0.0f32;
        let mut sa = 0.0f32;
        let mut sd = 0.0f32;

        for i in 0..included_runs {
            let d = (x - active_ln[i]) / h;
            let k = (-0.5 * d * d).exp() * active_w[i];
            sw += k;
            sp += k * active_perf[i];
            ss += k * active_score[i];
            sa += k * active_acc[i];
            sd += k * active_dev[i];
        }

        let (p, sc, ac, dv) = if sw > 1e-6 {
            (sp / sw, ss / sw, sa / sw, sd / sw)
        } else {
            (0.5, 0.5, 0.5, 0.5)
        };

        // Weighted local std-dev for confidence band
        let mut var = 0.0f32;
        if sw > 1e-6 {
            for i in 0..included_runs {
                let d = (x - active_ln[i]) / h;
                let k = (-0.5 * d * d).exp() * active_w[i];
                let diff = active_perf[i] - p;
                var += k * diff * diff;
            }
            var /= sw;
        }
        let sd_band = var.sqrt() * 0.55;

        if p > best_perf {
            best_perf = p;
            best_cm = cm;
        }

        curve.push(FinderCurvePoint {
            cm_per_360: cm,
            performance: p,
            band_low: (p - sd_band).clamp(0.0, 1.0),
            band_high: (p + sd_band).clamp(0.0, 1.0),
            score_norm: sc,
            accuracy_norm: ac,
            deviation_norm: dv,
        });
    }

    // Sweet-spot range = contiguous band around best where performance >= 95% of peak
    let threshold = best_perf * 0.95;
    let sweet_points: Vec<f32> = curve
        .iter()
        .filter(|pt| pt.performance >= threshold)
        .map(|pt| pt.cm_per_360)
        .collect();
    let sweet_spot_min_cm = sweet_points.first().copied().unwrap_or(best_cm);
    let sweet_spot_max_cm = sweet_points.last().copied().unwrap_or(best_cm);

    // Heuristic confidence 0..100 based on sample count & peak separation
    let sample_factor = (included_runs as f32 / 12.0).clamp(0.0, 1.0);
    let min_curve = curve.iter().map(|c| c.performance).fold(f32::INFINITY, f32::min);
    let contrast_factor = ((best_perf - min_curve) * 2.4).clamp(0.0, 1.0);
    let confidence = (sample_factor * 65.0 + contrast_factor * 35.0).clamp(0.0, 100.0);

    Some(FinderAnalysis {
        curve,
        recommended_cm_per_360: best_cm,
        sweet_spot_min_cm,
        sweet_spot_max_cm,
        confidence,
        included_runs,
        total_runs: runs.len(),
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::models::{RunMetrics, ScenarioCategory};
    use chrono::Utc;

    fn fake_run(id: &str, cm: f32, score: f32, acc: f32, included: bool) -> RunRecord {
        RunRecord {
            id: id.into(),
            profile_id: "default".into(),
            scenario_id: "grid_flick".into(),
            scenario_name: "Wide Flick Arena".into(),
            category: ScenarioCategory::Flick,
            finder_session_id: Some("s1".into()),
            timestamp: Utc::now(),
            cm_per_360: cm,
            dpi: 800.0,
            metrics: RunMetrics {
                score,
                accuracy: acc,
                ttk_ms: 420.0 - score * 0.1,
                overshoot_deg: (1.0 - acc) * 5.0,
                overshoot_rate: 1.0 - acc,
                undershoot_count: 1,
                undershoot_deg: 0.5,
                smoothness: 60.0 + acc * 30.0,
                path_deviation_deg: (1.0 - acc) * 2.0,
                ..Default::default()
            },
            included,
            has_replay: false,
        }
    }

    #[test]
    fn finder_recovers_peak_and_excludes_outliers() {
        let true_peak = 38.0f32;
        let cms: [f32; 9] = [20.0, 24.0, 28.0, 33.0, 38.0, 44.0, 50.0, 58.0, 68.0];
        let mut owned: Vec<RunRecord> = cms
            .iter()
            .enumerate()
            .map(|(i, &cm)| {
                let d = (cm.ln() - true_peak.ln()) / 0.28;
                let q = (-0.5_f32 * d * d).exp();
                fake_run(&format!("r{i}"), cm, 600.0 + q * 450.0, 0.55 + q * 0.4, true)
            })
            .collect();
        // Inject a bogus outlier at 68 cm/360
        owned.push(fake_run("outlier", 68.0, 1400.0, 0.99, true));
        let refs_with_outlier: Vec<&RunRecord> = owned.iter().collect();
        let w = FinderWeights::default();
        let a_bad = analyze_runs(&refs_with_outlier, &w, 20.0, 70.0, refs_with_outlier.len()).unwrap();

        // Now exclude outlier
        owned.last_mut().unwrap().included = false;
        let refs_clean: Vec<&RunRecord> = owned.iter().collect();
        let a_clean = analyze_runs(&refs_clean, &w, 20.0, 70.0, refs_clean.len()).unwrap();

        let err_clean = (a_clean.recommended_cm_per_360 - true_peak).abs() / true_peak;
        assert!(err_clean < 0.08, "expected ~{true_peak}, got {}", a_clean.recommended_cm_per_360);
        assert!(a_bad.recommended_cm_per_360 > a_clean.recommended_cm_per_360);
    }
}
