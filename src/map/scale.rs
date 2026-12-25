const RAIN_MM_PER_HOUR: [f32; 2] = [0.025, 50.0];
const HEAT_CELSIUS: [f32; 2] = [-70.0, 60.0];
pub const WIND_METRES_PER_SECOND: f32 = 60.0;

const KMH_IN_A_METRE_PER_SECOND: f32 = 3.6;

pub fn kmh(metres_per_second: f32) -> f32 {
    metres_per_second * KMH_IN_A_METRE_PER_SECOND
}

pub fn rain_part(mm_per_hour: f32) -> f32 {
    let [driest, wettest] = RAIN_MM_PER_HOUR;
    (mm_per_hour.max(driest) / driest).ln() / (wettest / driest).ln()
}

pub fn heat_part(celsius: f32) -> f32 {
    let [coldest, hottest] = HEAT_CELSIUS;
    (celsius - coldest) / (hottest - coldest)
}

pub fn celsius(part: f32) -> f32 {
    let [coldest, hottest] = HEAT_CELSIUS;
    coldest + part * (hottest - coldest)
}

pub fn wind_part(kmh: f32) -> f32 {
    kmh / KMH_IN_A_METRE_PER_SECOND / WIND_METRES_PER_SECOND
}

pub fn wind_kmh(part: f32) -> f32 {
    kmh(part * WIND_METRES_PER_SECOND)
}

pub fn wind_component(part: f32) -> f32 {
    (part - 0.5) * 2.0 * WIND_METRES_PER_SECOND
}

pub fn speed_part(east_part: f32, north_part: f32) -> f32 {
    ((east_part - 0.5).hypot(north_part - 0.5) * 2.0).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_those_of_the_job_that_writes_the_pictures() {
        let job = include_str!("../../tools/map_weather/pyramid.py");
        let written = |line: String| assert!(job.lines().any(|known| known == line), "the job has no `{line}`");
        written(format!("RAIN_MM_PER_HOUR = ({}, {})", RAIN_MM_PER_HOUR[0], RAIN_MM_PER_HOUR[1]));
        written(format!("HEAT_CELSIUS = ({}, {})", HEAT_CELSIUS[0], HEAT_CELSIUS[1]));
        written(format!("WIND_METRES_PER_SECOND = {WIND_METRES_PER_SECOND}"));
    }
}
