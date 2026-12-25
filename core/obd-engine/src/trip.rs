//! Real-time trip computer and fuel economy estimator using MAF (with MAP/IAT speed-density fallback).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuelType {
    Gasoline,
    Diesel,
    E85,
}

impl FuelType {
    /// Stoichiometric air-fuel ratio by mass.
    pub fn stoich_afr(self) -> f64 {
        match self {
            FuelType::Gasoline => 14.7,
            FuelType::Diesel => 14.5,
            FuelType::E85 => 9.8,
        }
    }

    /// Fuel density in grams per liter.
    pub fn density_g_per_l(self) -> f64 {
        match self {
            FuelType::Gasoline => 745.0,
            FuelType::Diesel => 832.0,
            FuelType::E85 => 785.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TripConfig {
    pub fuel_type: FuelType,
    pub fuel_price_per_liter: f64,
    pub engine_displacement_l: f64,
    pub volumetric_efficiency: f64,
}

impl Default for TripConfig {
    fn default() -> Self {
        Self {
            fuel_type: FuelType::Gasoline,
            fuel_price_per_liter: 1.75,
            engine_displacement_l: 2.0,
            volumetric_efficiency: 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TripSampleInput {
    pub timestamp_ms: u64,
    pub speed_kmh: f64,
    pub maf_gs: Option<f64>,
    pub map_kpa: Option<f64>,
    pub iat_c: Option<f64>,
    pub rpm: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TripSnapshot {
    pub active: bool,
    pub distance_km: f64,
    pub duration_sec: f64,
    pub fuel_used_l: f64,
    pub instant_l_per_hour: f64,
    pub instant_l_per_100km: Option<f64>,
    pub avg_l_per_100km: Option<f64>,
    pub avg_mpg_us: Option<f64>,
    pub avg_speed_kmh: f64,
    pub trip_cost: f64,
    pub used_maf_fallback: bool,
}

impl Default for TripSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            distance_km: 0.0,
            duration_sec: 0.0,
            fuel_used_l: 0.0,
            instant_l_per_hour: 0.0,
            instant_l_per_100km: None,
            avg_l_per_100km: None,
            avg_mpg_us: None,
            avg_speed_kmh: 0.0,
            trip_cost: 0.0,
            used_maf_fallback: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompletedTripRecord {
    pub vin: String,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub distance_km: f64,
    pub duration_sec: f64,
    pub fuel_used_l: f64,
    pub avg_l_per_100km: Option<f64>,
    pub avg_mpg_us: Option<f64>,
    pub trip_cost: f64,
}

/// Accumulates trip distance, duration, fuel volume, and cost from live OBD-II telemetry.
#[derive(Debug, Clone)]
pub struct TripComputer {
    config: TripConfig,
    active: bool,
    last_timestamp_ms: Option<u64>,
    distance_km: f64,
    duration_sec: f64,
    fuel_used_l: f64,
    last_instant_lph: f64,
    last_speed_kmh: f64,
    used_maf_fallback: bool,
}

impl Default for TripComputer {
    fn default() -> Self {
        Self::new(TripConfig::default())
    }
}

impl TripComputer {
    pub fn new(config: TripConfig) -> Self {
        Self {
            config,
            active: false,
            last_timestamp_ms: None,
            distance_km: 0.0,
            duration_sec: 0.0,
            fuel_used_l: 0.0,
            last_instant_lph: 0.0,
            last_speed_kmh: 0.0,
            used_maf_fallback: false,
        }
    }

    pub fn config(&self) -> TripConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TripConfig) {
        self.config = config;
    }

    pub fn start(&mut self, now_ms: u64) {
        self.reset();
        self.active = true;
        self.last_timestamp_ms = Some(now_ms);
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.last_timestamp_ms = None;
        self.distance_km = 0.0;
        self.duration_sec = 0.0;
        self.fuel_used_l = 0.0;
        self.last_instant_lph = 0.0;
        self.last_speed_kmh = 0.0;
        self.used_maf_fallback = false;
    }

    fn estimate_maf_gs(&mut self, input: &TripSampleInput) -> Option<f64> {
        if let Some(maf) = input.maf_gs {
            if maf.is_finite() && maf > 0.0 {
                self.used_maf_fallback = false;
                return Some(maf);
            }
        }
        // Fallback: speed-density estimation from MAP (kPa), IAT (°C), and RPM.
        let rpm = input.rpm?;
        let map_kpa = input.map_kpa?;
        let iat_c = input.iat_c.unwrap_or(25.0);
        if rpm <= 0.0 || map_kpa <= 0.0 {
            return None;
        }
        let temp_k = (iat_c + 273.15).max(200.0);
        let maf_gs = (rpm * map_kpa / (temp_k * 120.0))
            * self.config.volumetric_efficiency
            * self.config.engine_displacement_l
            * (28.97 / 8.314);
        self.used_maf_fallback = true;
        Some(maf_gs.max(0.0))
    }

    pub fn update(&mut self, input: TripSampleInput) -> TripSnapshot {
        if !self.active {
            self.active = true;
        }
        let speed_kmh = if input.speed_kmh.is_finite() {
            input.speed_kmh.max(0.0)
        } else {
            0.0
        };
        let dt_sec = match self.last_timestamp_ms {
            Some(prev) => {
                ((input.timestamp_ms.saturating_sub(prev)) as f64 / 1000.0).clamp(0.0, 5.0)
            }
            None => 0.0,
        };
        self.last_timestamp_ms = Some(input.timestamp_ms);

        let instant_lph = if let Some(maf_gs) = self.estimate_maf_gs(&input) {
            let fuel_g_per_s = maf_gs / self.config.fuel_type.stoich_afr();
            (fuel_g_per_s / self.config.fuel_type.density_g_per_l()) * 3600.0
        } else {
            0.0
        };

        if dt_sec > 0.0 {
            self.duration_sec += dt_sec;
            self.distance_km += speed_kmh * (dt_sec / 3600.0);
            self.fuel_used_l += instant_lph * (dt_sec / 3600.0);
        }

        self.last_instant_lph = instant_lph;
        self.last_speed_kmh = speed_kmh;
        self.snapshot()
    }

    pub fn snapshot(&self) -> TripSnapshot {
        let instant_l_per_100km = if self.last_speed_kmh >= 3.0 {
            Some((self.last_instant_lph / self.last_speed_kmh) * 100.0)
        } else {
            None
        };
        let avg_l_per_100km = if self.distance_km >= 0.05 && self.fuel_used_l > 0.0 {
            Some((self.fuel_used_l / self.distance_km) * 100.0)
        } else {
            None
        };
        let avg_mpg_us = avg_l_per_100km
            .filter(|&v| v > 0.0)
            .map(|l100| 235.214_583 / l100);
        let avg_speed_kmh = if self.duration_sec > 0.0 {
            self.distance_km / (self.duration_sec / 3600.0)
        } else {
            0.0
        };
        TripSnapshot {
            active: self.active,
            distance_km: self.distance_km,
            duration_sec: self.duration_sec,
            fuel_used_l: self.fuel_used_l,
            instant_l_per_hour: self.last_instant_lph,
            instant_l_per_100km,
            avg_l_per_100km,
            avg_mpg_us,
            avg_speed_kmh,
            trip_cost: self.fuel_used_l * self.config.fuel_price_per_liter.max(0.0),
            used_maf_fallback: self.used_maf_fallback,
        }
    }
}

/// Formats completed trip records as an RFC 4180 CSV document.
pub fn export_trips_csv(trips: &[CompletedTripRecord]) -> String {
    let mut out = String::from(
        "vin,started_at_ms,ended_at_ms,distance_km,duration_sec,fuel_used_l,avg_l_per_100km,avg_mpg_us,trip_cost\n",
    );
    for t in trips {
        let l100 = t
            .avg_l_per_100km
            .map(|v| format!("{v:.2}"))
            .unwrap_or_default();
        let mpg = t.avg_mpg_us.map(|v| format!("{v:.2}")).unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{:.3},{:.1},{:.3},{},{},{:.2}\n",
            t.vin,
            t.started_at_ms,
            t.ended_at_ms,
            t.distance_km,
            t.duration_sec,
            t.fuel_used_l,
            l100,
            mpg,
            t.trip_cost
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_cruise_fuel_economy_from_maf() {
        let mut trip = TripComputer::new(TripConfig {
            fuel_type: FuelType::Gasoline,
            fuel_price_per_liter: 2.0,
            ..Default::default()
        });
        trip.start(0);
        // Simulate 10 minutes at 100 km/h with constant 20 g/s MAF.
        for step in 1..=120 {
            trip.update(TripSampleInput {
                timestamp_ms: step * 5_000,
                speed_kmh: 100.0,
                maf_gs: Some(20.0),
                map_kpa: None,
                iat_c: None,
                rpm: Some(2500.0),
            });
        }
        let s = trip.snapshot();
        assert!(!s.used_maf_fallback);
        assert!((s.distance_km - 16.666).abs() < 0.1);
        // 20 / 14.7 / 745 * 3600 ≈ 6.57 L/h -> L/100km at 100 km/h
        assert!((s.instant_l_per_hour - 6.57).abs() < 0.1);
        assert!((s.avg_l_per_100km.unwrap() - 6.57).abs() < 0.1);
        assert!((s.avg_mpg_us.unwrap() - 35.8).abs() < 0.5);
        assert!((s.trip_cost - s.fuel_used_l * 2.0).abs() < 1e-6);
    }

    #[test]
    fn falls_back_to_map_iat_speed_density_when_maf_missing() {
        let mut trip = TripComputer::new(TripConfig {
            fuel_type: FuelType::Gasoline,
            engine_displacement_l: 2.0,
            volumetric_efficiency: 0.85,
            ..Default::default()
        });
        trip.start(0);
        let s = trip.update(TripSampleInput {
            timestamp_ms: 2_000,
            speed_kmh: 60.0,
            maf_gs: None,
            map_kpa: Some(55.0),
            iat_c: Some(30.0),
            rpm: Some(2400.0),
        });
        assert!(s.used_maf_fallback);
        assert!(s.instant_l_per_hour > 2.0 && s.instant_l_per_hour < 12.0);
        assert!(s.instant_l_per_100km.is_some());
    }

    #[test]
    fn hides_l_per_100km_at_idle_and_supports_diesel_and_e85_constants() {
        let mut diesel = TripComputer::new(TripConfig {
            fuel_type: FuelType::Diesel,
            ..Default::default()
        });
        diesel.start(0);
        let s_diesel = diesel.update(TripSampleInput {
            timestamp_ms: 1_000,
            speed_kmh: 0.0,
            maf_gs: Some(10.0),
            map_kpa: None,
            iat_c: None,
            rpm: Some(800.0),
        });
        assert!(s_diesel.instant_l_per_100km.is_none());

        let mut e85 = TripComputer::new(TripConfig {
            fuel_type: FuelType::E85,
            ..Default::default()
        });
        e85.start(0);
        let s_e85 = e85.update(TripSampleInput {
            timestamp_ms: 1_000,
            speed_kmh: 0.0,
            maf_gs: Some(10.0),
            map_kpa: None,
            iat_c: None,
            rpm: Some(800.0),
        });
        // E85 uses much more volume per gram of air than diesel.
        assert!(s_e85.instant_l_per_hour > s_diesel.instant_l_per_hour);
    }

    #[test]
    fn exports_trips_csv() {
        let csv = export_trips_csv(&[CompletedTripRecord {
            vin: "1HGCM82633A004352".to_string(),
            started_at_ms: 1000,
            ended_at_ms: 61000,
            distance_km: 1.5,
            duration_sec: 60.0,
            fuel_used_l: 0.12,
            avg_l_per_100km: Some(8.0),
            avg_mpg_us: Some(29.4),
            trip_cost: 0.21,
        }]);
        assert!(csv.starts_with("vin,started_at_ms,ended_at_ms,distance_km"));
        assert!(csv.contains("1HGCM82633A004352,1000,61000,1.500,60.0,0.120,8.00,29.40,0.21"));
    }
}
