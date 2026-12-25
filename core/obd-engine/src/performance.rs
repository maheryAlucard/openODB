//! Performance acceleration timers, virtual dyno power/torque estimation,
//! and high-rate tuner logging profile presets.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use crate::scheduler::{AdaptiveScheduler, PollPriority};

const MPH_TO_KMH: f64 = 1.609_344;
const EIGHTH_MILE_M: f64 = 201.168;
const QUARTER_MILE_M: f64 = 402.336;
const GRAVITY_M_S2: f64 = 9.806_65;
const WATTS_PER_HP: f64 = 745.699_872;
const DYNO_EMA_ALPHA: f64 = 0.35;
const MIN_DYNO_PULL_POINTS: usize = 3;

// ---------------------------------------------------------------------------
// 1. PerformanceTracker (Acceleration & Distance Timers)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AccelMetric {
    ZeroTo60Kmh,
    ZeroTo100Kmh,
    HundredTo200Kmh,
    ZeroTo60Mph,
    SixtyTo130Mph,
    EighthMile,
    QuarterMile,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccelRunResult {
    pub metric: AccelMetric,
    pub elapsed_ms: u64,
    pub start_speed_kmh: f64,
    pub end_speed_kmh: f64,
    pub completed_at_ms: u64,
}

#[derive(Debug, Clone, Default)]
struct StandingRun {
    launch_ms: u64,
    distance_m: f64,
    hit_60_kmh: bool,
    hit_100_kmh: bool,
    hit_60_mph: bool,
    hit_eighth: bool,
    hit_quarter: bool,
}

#[derive(Debug, Clone)]
struct RollingTracker {
    metric: AccelMetric,
    start_kmh: f64,
    end_kmh: f64,
    abort_kmh: f64,
    armed: bool,
    active_start_ms: Option<u64>,
}

impl RollingTracker {
    fn new(metric: AccelMetric, start_kmh: f64, end_kmh: f64, abort_kmh: f64) -> Self {
        Self {
            metric,
            start_kmh,
            end_kmh,
            abort_kmh,
            armed: false,
            active_start_ms: None,
        }
    }

    fn reset(&mut self) {
        self.armed = false;
        self.active_start_ms = None;
    }

    fn update(
        &mut self,
        prev: Option<(u64, f64)>,
        curr_ms: u64,
        curr_kmh: f64,
    ) -> Option<AccelRunResult> {
        if let Some(start_ms) = self.active_start_ms {
            if curr_kmh < self.abort_kmh {
                self.active_start_ms = None;
                self.armed = true;
                return None;
            }
            if curr_kmh >= self.end_kmh {
                let (t0, v0) = prev.unwrap_or((start_ms, self.start_kmh));
                let cross_ms = interpolate_crossing_ms(t0, v0, curr_ms, curr_kmh, self.end_kmh);
                self.active_start_ms = None;
                self.armed = false;
                return Some(AccelRunResult {
                    metric: self.metric,
                    elapsed_ms: cross_ms.saturating_sub(start_ms),
                    start_speed_kmh: self.start_kmh,
                    end_speed_kmh: self.end_kmh,
                    completed_at_ms: cross_ms,
                });
            }
            return None;
        }

        if curr_kmh < self.start_kmh {
            self.armed = true;
            return None;
        }

        if self.armed && curr_kmh >= self.start_kmh {
            let start_ms = match prev {
                Some((t0, v0)) if v0 < self.start_kmh => {
                    interpolate_crossing_ms(t0, v0, curr_ms, curr_kmh, self.start_kmh)
                }
                _ => curr_ms,
            };
            self.armed = false;
            if curr_kmh >= self.end_kmh {
                let (t0, v0) = prev.unwrap_or((start_ms, self.start_kmh));
                let cross_ms = interpolate_crossing_ms(t0, v0, curr_ms, curr_kmh, self.end_kmh);
                return Some(AccelRunResult {
                    metric: self.metric,
                    elapsed_ms: cross_ms.saturating_sub(start_ms),
                    start_speed_kmh: self.start_kmh,
                    end_speed_kmh: self.end_kmh,
                    completed_at_ms: cross_ms,
                });
            }
            self.active_start_ms = Some(start_ms);
        }

        None
    }
}

/// Tracks standing-start and rolling-start acceleration benchmarks and best runs.
#[derive(Debug, Clone)]
pub struct PerformanceTracker {
    last_sample: Option<(u64, f64)>,
    last_stationary_ms: Option<u64>,
    standing_armed: bool,
    standing_run: Option<StandingRun>,
    rolling_100_200: RollingTracker,
    rolling_60_130: RollingTracker,
    best_results: BTreeMap<AccelMetric, AccelRunResult>,
}

impl Default for PerformanceTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl PerformanceTracker {
    pub fn new() -> Self {
        Self {
            last_sample: None,
            last_stationary_ms: None,
            standing_armed: false,
            standing_run: None,
            rolling_100_200: RollingTracker::new(AccelMetric::HundredTo200Kmh, 100.0, 200.0, 95.0),
            rolling_60_130: RollingTracker::new(
                AccelMetric::SixtyTo130Mph,
                60.0 * MPH_TO_KMH,
                130.0 * MPH_TO_KMH,
                90.0,
            ),
            best_results: BTreeMap::new(),
        }
    }

    /// Clears in-progress runs while preserving recorded best results.
    pub fn reset_active(&mut self) {
        self.last_sample = None;
        self.last_stationary_ms = None;
        self.standing_armed = false;
        self.standing_run = None;
        self.rolling_100_200.reset();
        self.rolling_60_130.reset();
    }

    /// Clears both active runs and all recorded best results.
    pub fn clear_all(&mut self) {
        self.reset_active();
        self.best_results.clear();
    }

    pub fn is_armed(&self) -> bool {
        self.standing_armed
    }

    pub fn is_running(&self) -> bool {
        self.standing_run.is_some()
            || self.rolling_100_200.active_start_ms.is_some()
            || self.rolling_60_130.active_start_ms.is_some()
    }

    pub fn current_distance_m(&self) -> f64 {
        self.standing_run
            .as_ref()
            .map(|r| r.distance_m)
            .unwrap_or(0.0)
    }

    /// Returns best (lowest elapsed time) result per completed metric in `AccelMetric` order.
    pub fn best_results(&self) -> Vec<AccelRunResult> {
        self.best_results.values().cloned().collect()
    }

    /// Feeds a timestamped speed sample (km/h) and returns any metrics completed on this sample.
    pub fn update(&mut self, timestamp_ms: u64, speed_kmh: f64) -> Vec<AccelRunResult> {
        let speed = speed_kmh.max(0.0);
        if let Some((last_ts, _)) = self.last_sample {
            if timestamp_ms <= last_ts {
                return Vec::new();
            }
        }

        let prev = self.last_sample;
        let mut completed = Vec::new();

        // --- Standing-start tracking ---
        if speed <= 1.0 {
            self.standing_armed = true;
            self.standing_run = None;
            self.last_stationary_ms = Some(timestamp_ms);
        } else {
            if self.standing_armed && self.standing_run.is_none() && speed > 1.5 {
                let launch_ms = self
                    .last_stationary_ms
                    .or_else(|| prev.map(|(t, _)| t))
                    .unwrap_or(timestamp_ms);
                self.standing_armed = false;
                self.standing_run = Some(StandingRun {
                    launch_ms,
                    ..StandingRun::default()
                });
            }

            if let Some(run) = self.standing_run.as_mut() {
                let (t0, v0) = prev.unwrap_or((run.launch_ms, 0.0));
                let dt_s = timestamp_ms.saturating_sub(t0) as f64 / 1000.0;
                let prev_dist = run.distance_m;
                let v0_mps = v0 / 3.6;
                let v1_mps = speed / 3.6;
                run.distance_m += 0.5 * (v0_mps + v1_mps) * dt_s;

                let speed_targets = [
                    (AccelMetric::ZeroTo60Kmh, 60.0, &mut run.hit_60_kmh),
                    (AccelMetric::ZeroTo100Kmh, 100.0, &mut run.hit_100_kmh),
                    (
                        AccelMetric::ZeroTo60Mph,
                        60.0 * MPH_TO_KMH,
                        &mut run.hit_60_mph,
                    ),
                ];

                for (metric, target_kmh, hit) in speed_targets {
                    if !*hit && speed >= target_kmh {
                        *hit = true;
                        let cross_ms =
                            interpolate_crossing_ms(t0, v0, timestamp_ms, speed, target_kmh);
                        completed.push(AccelRunResult {
                            metric,
                            elapsed_ms: cross_ms.saturating_sub(run.launch_ms),
                            start_speed_kmh: 0.0,
                            end_speed_kmh: target_kmh,
                            completed_at_ms: cross_ms,
                        });
                    }
                }

                let distance_targets = [
                    (AccelMetric::EighthMile, EIGHTH_MILE_M, &mut run.hit_eighth),
                    (
                        AccelMetric::QuarterMile,
                        QUARTER_MILE_M,
                        &mut run.hit_quarter,
                    ),
                ];

                for (metric, target_m, hit) in distance_targets {
                    if !*hit && run.distance_m >= target_m {
                        *hit = true;
                        let (cross_ms, trap_kmh) = interpolate_distance_crossing(
                            t0,
                            v0,
                            prev_dist,
                            timestamp_ms,
                            speed,
                            run.distance_m,
                            target_m,
                        );
                        completed.push(AccelRunResult {
                            metric,
                            elapsed_ms: cross_ms.saturating_sub(run.launch_ms),
                            start_speed_kmh: 0.0,
                            end_speed_kmh: trap_kmh,
                            completed_at_ms: cross_ms,
                        });
                    }
                }
            }
        }

        // --- Rolling-start tracking ---
        if let Some(res) = self.rolling_100_200.update(prev, timestamp_ms, speed) {
            completed.push(res);
        }
        if let Some(res) = self.rolling_60_130.update(prev, timestamp_ms, speed) {
            completed.push(res);
        }

        for res in &completed {
            self.best_results
                .entry(res.metric)
                .and_modify(|best| {
                    if res.elapsed_ms < best.elapsed_ms {
                        *best = res.clone();
                    }
                })
                .or_insert_with(|| res.clone());
        }

        self.last_sample = Some((timestamp_ms, speed));
        completed
    }
}

fn interpolate_crossing_ms(t0: u64, v0: f64, t1: u64, v1: f64, target: f64) -> u64 {
    let dv = v1 - v0;
    if dv <= f64::EPSILON {
        return t1;
    }
    let frac = ((target - v0) / dv).clamp(0.0, 1.0);
    t0 + ((t1.saturating_sub(t0)) as f64 * frac).round() as u64
}

fn interpolate_distance_crossing(
    t0: u64,
    v0_kmh: f64,
    d0: f64,
    t1: u64,
    v1_kmh: f64,
    d1: f64,
    target_d: f64,
) -> (u64, f64) {
    let dd = d1 - d0;
    if dd <= f64::EPSILON {
        return (t1, v1_kmh);
    }
    let frac = ((target_d - d0) / dd).clamp(0.0, 1.0);
    let cross_ms = t0 + ((t1.saturating_sub(t0)) as f64 * frac).round() as u64;
    let trap_kmh = v0_kmh + (v1_kmh - v0_kmh) * frac;
    (cross_ms, trap_kmh)
}

// ---------------------------------------------------------------------------
// 2. VirtualDyno (WHP & Torque Curve Estimator)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleDynamics {
    pub curb_weight_kg: f64,
    pub drag_coefficient: f64,
    pub frontal_area_m2: f64,
    pub rolling_resistance: f64,
    pub drivetrain_loss_pct: f64,
    pub air_density_kg_m3: f64,
    pub wot_throttle_threshold_pct: f64,
}

impl Default for VehicleDynamics {
    fn default() -> Self {
        Self {
            curb_weight_kg: 1500.0,
            drag_coefficient: 0.30,
            frontal_area_m2: 2.20,
            rolling_resistance: 0.015,
            drivetrain_loss_pct: 15.0,
            air_density_kg_m3: 1.225,
            wot_throttle_threshold_pct: 75.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynoPoint {
    pub timestamp_ms: u64,
    pub rpm: f64,
    pub speed_kmh: f64,
    pub wheel_hp: f64,
    pub crank_hp: f64,
    pub wheel_torque_nm: f64,
    pub crank_torque_nm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynoPullSummary {
    pub peak_wheel_hp: f64,
    pub peak_wheel_hp_rpm: f64,
    pub peak_crank_hp: f64,
    pub peak_wheel_torque_nm: f64,
    pub peak_torque_rpm: f64,
    pub peak_crank_torque_nm: f64,
    pub points: Vec<DynoPoint>,
}

/// Estimates wheel/crank horsepower and torque curves during wide-open-throttle pulls.
#[derive(Debug, Clone)]
pub struct VirtualDyno {
    dynamics: VehicleDynamics,
    prev_wot: Option<(u64, f64)>,
    smoothed_whp: Option<f64>,
    points: Vec<DynoPoint>,
    last_pull: Option<DynoPullSummary>,
}

impl Default for VirtualDyno {
    fn default() -> Self {
        Self::new(VehicleDynamics::default())
    }
}

impl VirtualDyno {
    pub fn new(dynamics: VehicleDynamics) -> Self {
        Self {
            dynamics,
            prev_wot: None,
            smoothed_whp: None,
            points: Vec::new(),
            last_pull: None,
        }
    }

    pub fn set_dynamics(&mut self, dynamics: VehicleDynamics) {
        self.dynamics = dynamics;
    }

    pub fn dynamics(&self) -> VehicleDynamics {
        self.dynamics
    }

    pub fn is_recording(&self) -> bool {
        self.prev_wot.is_some() || !self.points.is_empty()
    }

    pub fn last_pull(&self) -> Option<&DynoPullSummary> {
        self.last_pull.as_ref()
    }

    /// Feeds a telemetry sample. Automatically starts on WOT and returns a completed
    /// `DynoPullSummary` when throttle lifts below threshold hysteresis.
    pub fn update(
        &mut self,
        timestamp_ms: u64,
        speed_kmh: f64,
        rpm: f64,
        throttle_pct: f64,
    ) -> Option<DynoPullSummary> {
        let speed = speed_kmh.max(0.0);
        let is_wot = throttle_pct >= self.dynamics.wot_throttle_threshold_pct && rpm > 1000.0;

        if is_wot {
            if let Some((prev_ts, prev_speed)) = self.prev_wot {
                let dt_s = timestamp_ms.saturating_sub(prev_ts) as f64 / 1000.0;
                if (0.01..=2.0).contains(&dt_s) {
                    let v0 = prev_speed / 3.6;
                    let v1 = speed / 3.6;
                    let v_avg = 0.5 * (v0 + v1);
                    let accel = (v1 - v0) / dt_s;

                    let d = self.dynamics;
                    let f_accel = d.curb_weight_kg * accel;
                    let f_aero = 0.5
                        * d.air_density_kg_m3
                        * d.drag_coefficient
                        * d.frontal_area_m2
                        * v_avg
                        * v_avg;
                    let f_roll = d.curb_weight_kg * GRAVITY_M_S2 * d.rolling_resistance;
                    let f_total = (f_accel + f_aero + f_roll).max(0.0);

                    let raw_whp = (f_total * v_avg) / WATTS_PER_HP;
                    let wheel_hp = match self.smoothed_whp {
                        Some(prev_ema) => {
                            DYNO_EMA_ALPHA * raw_whp + (1.0 - DYNO_EMA_ALPHA) * prev_ema
                        }
                        None => raw_whp,
                    };
                    self.smoothed_whp = Some(wheel_hp);

                    let loss_factor =
                        (1.0 - (d.drivetrain_loss_pct / 100.0).clamp(0.0, 0.5)).max(0.5);
                    let crank_hp = wheel_hp / loss_factor;

                    let omega = rpm * 2.0 * PI / 60.0;
                    let wheel_torque_nm = (wheel_hp * WATTS_PER_HP) / omega;
                    let crank_torque_nm = (crank_hp * WATTS_PER_HP) / omega;

                    self.points.push(DynoPoint {
                        timestamp_ms,
                        rpm,
                        speed_kmh: speed,
                        wheel_hp,
                        crank_hp,
                        wheel_torque_nm,
                        crank_torque_nm,
                    });
                }
            }
            self.prev_wot = Some((timestamp_ms, speed));
            return None;
        }

        let release_threshold = (self.dynamics.wot_throttle_threshold_pct - 10.0).max(0.0);
        if throttle_pct < release_threshold && self.is_recording() {
            return self.finish_pull();
        }

        None
    }

    /// Manually finalizes the active pull and stores it as `last_pull` if it has enough samples.
    pub fn finish_pull(&mut self) -> Option<DynoPullSummary> {
        self.prev_wot = None;
        self.smoothed_whp = None;
        let points = std::mem::take(&mut self.points);
        if points.len() < MIN_DYNO_PULL_POINTS {
            return None;
        }

        let mut peak_wheel_hp = 0.0;
        let mut peak_wheel_hp_rpm = 0.0;
        let mut peak_crank_hp = 0.0;
        let mut peak_wheel_torque_nm = 0.0;
        let mut peak_torque_rpm = 0.0;
        let mut peak_crank_torque_nm = 0.0;

        for p in &points {
            if p.wheel_hp >= peak_wheel_hp {
                peak_wheel_hp = p.wheel_hp;
                peak_wheel_hp_rpm = p.rpm;
                peak_crank_hp = p.crank_hp;
            }
            if p.wheel_torque_nm >= peak_wheel_torque_nm {
                peak_wheel_torque_nm = p.wheel_torque_nm;
                peak_torque_rpm = p.rpm;
                peak_crank_torque_nm = p.crank_torque_nm;
            }
        }

        let summary = DynoPullSummary {
            peak_wheel_hp,
            peak_wheel_hp_rpm,
            peak_crank_hp,
            peak_wheel_torque_nm,
            peak_torque_rpm,
            peak_crank_torque_nm,
            points,
        };
        self.last_pull = Some(summary.clone());
        Some(summary)
    }
}

// ---------------------------------------------------------------------------
// 3. TunerLogProfile (High-Rate Tuning PID Presets)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TunerProfileId {
    TurboStagePull,
    NaTimingFuel,
    KnockFuelTrimHealth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TunerLogProfile {
    pub id: TunerProfileId,
    pub name: &'static str,
    pub description: &'static str,
    pub pids: &'static [(u8, PollPriority)],
}

const TURBO_STAGE_PULL_PIDS: &[(u8, PollPriority)] = &[
    // Fast: RPM, Speed, MAP/Boost, Throttle, Timing, Commanded AFR
    (0x0C, PollPriority::Fast),
    (0x0D, PollPriority::Fast),
    (0x0B, PollPriority::Fast),
    (0x11, PollPriority::Fast),
    (0x0E, PollPriority::Fast),
    (0x44, PollPriority::Fast),
    // Medium: Load, STFT B1, LTFT B1, MAF, Fuel Rail Pressure
    (0x04, PollPriority::Medium),
    (0x06, PollPriority::Medium),
    (0x07, PollPriority::Medium),
    (0x10, PollPriority::Medium),
    (0x23, PollPriority::Medium),
    // Slow: Coolant, IAT, Baro, Module Voltage
    (0x05, PollPriority::Slow),
    (0x0F, PollPriority::Slow),
    (0x33, PollPriority::Slow),
    (0x42, PollPriority::Slow),
];

const NA_TIMING_FUEL_PIDS: &[(u8, PollPriority)] = &[
    // Fast: RPM, Speed, Throttle, Timing, MAF, Commanded AFR
    (0x0C, PollPriority::Fast),
    (0x0D, PollPriority::Fast),
    (0x11, PollPriority::Fast),
    (0x0E, PollPriority::Fast),
    (0x10, PollPriority::Fast),
    (0x44, PollPriority::Fast),
    // Medium: Load, STFT B1, LTFT B1, MAP
    (0x04, PollPriority::Medium),
    (0x06, PollPriority::Medium),
    (0x07, PollPriority::Medium),
    (0x0B, PollPriority::Medium),
    // Slow: Coolant, IAT, Module Voltage
    (0x05, PollPriority::Slow),
    (0x0F, PollPriority::Slow),
    (0x42, PollPriority::Slow),
];

const KNOCK_FUEL_TRIM_HEALTH_PIDS: &[(u8, PollPriority)] = &[
    // Fast: RPM, Timing, STFT B1, Load, Throttle
    (0x0C, PollPriority::Fast),
    (0x0E, PollPriority::Fast),
    (0x06, PollPriority::Fast),
    (0x04, PollPriority::Fast),
    (0x11, PollPriority::Fast),
    // Medium: LTFT B1, STFT B2, LTFT B2, MAP, MAF
    (0x07, PollPriority::Medium),
    (0x08, PollPriority::Medium),
    (0x09, PollPriority::Medium),
    (0x0B, PollPriority::Medium),
    (0x10, PollPriority::Medium),
    // Slow: Coolant, IAT, Module Voltage
    (0x05, PollPriority::Slow),
    (0x0F, PollPriority::Slow),
    (0x42, PollPriority::Slow),
];

pub fn tuner_profile(id: TunerProfileId) -> TunerLogProfile {
    match id {
        TunerProfileId::TurboStagePull => TunerLogProfile {
            id: TunerProfileId::TurboStagePull,
            name: "Turbo Stage 1/2 Pull",
            description: "High-rate boost/MAP, RPM, timing, AFR, and fuel rail pressure logging for turbocharged pulls.",
            pids: TURBO_STAGE_PULL_PIDS,
        },
        TunerProfileId::NaTimingFuel => TunerLogProfile {
            id: TunerProfileId::NaTimingFuel,
            name: "NA Timing & Fueling",
            description: "Fast RPM, MAF, ignition advance, throttle, and commanded AFR logging for naturally aspirated engines.",
            pids: NA_TIMING_FUEL_PIDS,
        },
        TunerProfileId::KnockFuelTrimHealth => TunerLogProfile {
            id: TunerProfileId::KnockFuelTrimHealth,
            name: "Knock & Fuel Trim Health",
            description: "Tracks timing stability alongside Bank 1/2 short- and long-term fuel trims for pre-/post-tune checks.",
            pids: KNOCK_FUEL_TRIM_HEALTH_PIDS,
        },
    }
}

pub fn all_tuner_profiles() -> Vec<TunerLogProfile> {
    vec![
        tuner_profile(TunerProfileId::TurboStagePull),
        tuner_profile(TunerProfileId::NaTimingFuel),
        tuner_profile(TunerProfileId::KnockFuelTrimHealth),
    ]
}

/// Replaces all current scheduler subscriptions with the given tuner logging profile.
pub fn apply_tuner_profile(
    scheduler: &mut AdaptiveScheduler,
    id: TunerProfileId,
) -> TunerLogProfile {
    let profile = tuner_profile(id);
    scheduler.clear();
    for &(pid, priority) in profile.pids {
        scheduler.subscribe(pid, priority);
    }
    profile
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_start_interpolates_speeds_distances_and_tracks_best() {
        let mut tracker = PerformanceTracker::new();

        // Constant acceleration: 20 km/h per second -> 0-60 in 3000ms, 0-100 in 5000ms.
        // Stationary at t=0.
        assert!(tracker.update(0, 0.0).is_empty());
        assert!(tracker.is_armed());

        // Non-monotonic timestamp is ignored.
        assert!(tracker.update(0, 50.0).is_empty());

        let mut all = Vec::new();
        for sec in 1..=13u64 {
            let t_ms = sec * 1000;
            let v_kmh = (sec as f64) * 20.0;
            all.extend(tracker.update(t_ms, v_kmh));
        }
        assert!(tracker.is_running());

        let z60 = all
            .iter()
            .find(|r| r.metric == AccelMetric::ZeroTo60Kmh)
            .unwrap();
        assert_eq!(z60.elapsed_ms, 3000);

        let z60mph = all
            .iter()
            .find(|r| r.metric == AccelMetric::ZeroTo60Mph)
            .unwrap();
        // 60 mph = 96.56064 km/h -> 4828 ms at 20 km/h/s
        assert!((z60mph.elapsed_ms as i64 - 4828).abs() <= 5);

        let z100 = all
            .iter()
            .find(|r| r.metric == AccelMetric::ZeroTo100Kmh)
            .unwrap();
        assert_eq!(z100.elapsed_ms, 5000);

        let eighth = all
            .iter()
            .find(|r| r.metric == AccelMetric::EighthMile)
            .unwrap();
        let quarter = all
            .iter()
            .find(|r| r.metric == AccelMetric::QuarterMile)
            .unwrap();
        assert!(eighth.elapsed_ms < quarter.elapsed_ms);
        assert!(quarter.end_speed_kmh > eighth.end_speed_kmh);

        // Second faster run updates best for 0-60 km/h (2000ms vs 3000ms).
        assert!(tracker.update(14_000, 0.0).is_empty());
        assert!(tracker.is_armed());
        let faster = tracker.update(16_000, 60.0);
        let z60_fast = faster
            .iter()
            .find(|r| r.metric == AccelMetric::ZeroTo60Kmh)
            .unwrap();
        assert_eq!(z60_fast.elapsed_ms, 2000);

        let bests = tracker.best_results();
        assert_eq!(
            bests
                .iter()
                .find(|r| r.metric == AccelMetric::ZeroTo60Kmh)
                .unwrap()
                .elapsed_ms,
            2000
        );
    }

    #[test]
    fn rolling_timers_detect_100_200_kmh_and_60_130_mph() {
        let mut tracker = PerformanceTracker::new();

        let mut results = Vec::new();
        // Ramp from 80 km/h to 220 km/h in steps of 20 km/h per 1000ms.
        for i in 0..=7u64 {
            let t_ms = i * 1000;
            let v_kmh = 80.0 + (i as f64) * 20.0;
            results.extend(tracker.update(t_ms, v_kmh));
        }

        let r100_200 = results
            .iter()
            .find(|r| r.metric == AccelMetric::HundredTo200Kmh)
            .unwrap();
        assert_eq!(r100_200.elapsed_ms, 5000);

        let r60_130 = results
            .iter()
            .find(|r| r.metric == AccelMetric::SixtyTo130Mph)
            .unwrap();
        // 70 mph = 112.65408 km/h -> 5633 ms at 20 km/h/s
        assert!((r60_130.elapsed_ms as i64 - 5633).abs() <= 5);
    }

    #[test]
    fn rolling_timer_aborts_when_speed_drops_below_threshold() {
        let mut tracker = PerformanceTracker::new();
        assert!(tracker.update(0, 90.0).is_empty());
        assert!(tracker.update(1000, 110.0).is_empty());
        assert!(tracker.is_running());

        // Drop below 95 km/h aborts active 100-200 run; 60-130 mph stays active until < 90 km/h.
        assert!(tracker.update(2000, 92.0).is_empty());
        assert!(tracker.rolling_100_200.active_start_ms.is_none());
        assert!(tracker.rolling_60_130.active_start_ms.is_some());

        // Drop below 90 km/h aborts 60-130 mph as well.
        assert!(tracker.update(3000, 89.0).is_empty());
        assert!(!tracker.is_running());
    }

    #[test]
    fn virtual_dyno_estimates_hp_and_torque_and_finishes_on_liftoff() {
        let mut dyno = VirtualDyno::new(VehicleDynamics::default());

        // WOT pull from 60 to 120 km/h over 4 seconds (constant 15 km/h/s)
        assert!(dyno.update(0, 60.0, 3000.0, 95.0).is_none());
        assert!(dyno.is_recording());
        assert!(dyno.update(1000, 75.0, 3800.0, 98.0).is_none());
        assert!(dyno.update(2000, 90.0, 4600.0, 100.0).is_none());
        assert!(dyno.update(3000, 105.0, 5400.0, 100.0).is_none());
        assert!(dyno.update(4000, 120.0, 6200.0, 100.0).is_none());

        // Throttle lifts off -> pull completes automatically.
        let summary = dyno
            .update(4500, 118.0, 6000.0, 10.0)
            .expect("expected completed dyno summary");

        assert!(!dyno.is_recording());
        assert_eq!(summary.points.len(), 4);
        assert!(summary.peak_wheel_hp > 100.0 && summary.peak_wheel_hp < 600.0);
        assert!(summary.peak_crank_hp > summary.peak_wheel_hp);
        assert!(summary.peak_wheel_torque_nm > 100.0);
        assert!(summary.peak_crank_torque_nm > summary.peak_wheel_torque_nm);
        assert!(dyno.last_pull().is_some());
    }

    #[test]
    fn virtual_dyno_discards_short_pulls() {
        let mut dyno = VirtualDyno::new(VehicleDynamics::default());
        assert!(dyno.update(0, 60.0, 3000.0, 90.0).is_none());
        assert!(dyno.update(500, 68.0, 3400.0, 90.0).is_none());
        assert!(dyno.finish_pull().is_none());
        assert!(dyno.last_pull().is_none());
    }

    #[test]
    fn tuner_log_profile_configures_scheduler_priorities() {
        let mut sched = AdaptiveScheduler::new();
        sched.subscribe(0x2F, PollPriority::Slow);

        let profile = apply_tuner_profile(&mut sched, TunerProfileId::TurboStagePull);
        assert_eq!(profile.id, TunerProfileId::TurboStagePull);
        assert!(profile.pids.iter().any(|&(p, _)| p == 0x0B));

        let batch = sched.next_due_batch(0, 6);
        assert_eq!(batch.len(), 6);
        assert!(batch.contains(&0x0B));
        assert!(batch.contains(&0x0C));
        assert!(batch.contains(&0x44));
        assert!(!batch.contains(&0x2F));

        assert_eq!(all_tuner_profiles().len(), 3);
    }
}
