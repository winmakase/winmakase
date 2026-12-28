//! The weather in Omarchy's bar, which tells services outside where this PC is.

use crate::omarchy;
use crate::place::Place;

const NAME: &str = "weather";

/// For setup and the first start.
pub fn about(place: &Place) -> &'static str {
    match is_on(place) {
        Ok(false) => {
            "The weather is off, and winmakase weather on turns it on. The world clock still looks its cities up at open-meteo.com when you open it."
        }
        // One that can't be asked may well be on.
        _ => {
            "The weather is on: at every start and every 15 minutes Omarchy asks geo.omarchy.org, wttr.in and open-meteo.com where this PC roughly is, by its internet address, and for the forecast. winmakase weather off ends that."
        }
    }
}

pub fn is_on(place: &Place) -> Result<bool, String> {
    omarchy::is_on(place, NAME)
}

/// At once, also in a session that is running.
pub fn turn(place: &Place, on: bool) -> Result<(), String> {
    omarchy::turn(place, NAME, on)
}
