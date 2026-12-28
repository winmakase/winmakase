//! How warm the PC is and how fast its processor runs, from Windows' counters.

use std::collections::HashMap;

use crate::counters::Counters;

/// A place where the firmware measures. Which one is up to the maker: often it is the
/// processor, and nothing says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub celsius: f64,
}

pub struct Hardware {
    counters: Counters,
    zones: Zones,
}

// SAFETY: Windows' handles for counters belong to no thread, and only one at a time has them.
unsafe impl Send for Hardware {}

/// The zones, each with what it said first.
///
/// Many desktop PCs have one that says 27.85 degrees for ever, as there is no sensor
/// behind it. So one counts from the moment that it has changed.
#[derive(Default)]
struct Zones(HashMap<String, (f64, bool)>);

impl Zones {
    fn tell(&mut self, said: Vec<(String, f64)>) -> Vec<Zone> {
        let mut found = Vec::new();
        for (name, tenths_of_a_kelvin) in said {
            let (first, moved) = self
                .0
                .entry(name.clone())
                .or_insert((tenths_of_a_kelvin, false));
            *moved |= *first != tenths_of_a_kelvin;
            let celsius = tenths_of_a_kelvin / 10.0 - 273.15;
            if *moved && celsius > 0.0 && celsius < 150.0 {
                found.push(Zone { name, celsius });
            }
        }
        found
    }
}

impl Hardware {
    pub fn open() -> Option<Self> {
        let counters = Counters::open(&[
            r"\Thermal Zone Information(*)\High Precision Temperature",
            r"\Processor Information(_Total)\% Processor Performance",
        ]);
        Some(Self {
            counters: counters.ok()?,
            zones: Zones::default(),
        })
    }

    pub fn look(&mut self) {
        self.counters.look();
    }

    pub fn zones(&mut self) -> Vec<Zone> {
        self.zones.tell(self.counters.values(0))
    }

    /// Percent of the speed that the processor is sold with. More than 100 in a boost.
    pub fn speed(&self) -> Option<f64> {
        self.counters.values(1).first().map(|(_, percent)| *percent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_without_a_sensor_is_no_temperature() {
        let mut zones = Zones::default();
        let mut tell = |dummy: f64, real: f64| {
            zones.tell(vec![
                (r"\_TZ.TZ00".into(), dummy),
                (r"\_TZ.THRM".into(), real),
            ])
        };
        assert_eq!(tell(3010.0, 3250.0), []);
        let told = tell(3010.0, 3252.0);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].name, r"\_TZ.THRM");
        assert!((told[0].celsius - 52.05).abs() < 0.001);
        // Back where it began it is still a sensor.
        assert_eq!(tell(3010.0, 3250.0).len(), 1);
    }
}
