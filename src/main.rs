use std::env;
use std::fmt::Display;
use std::time::Duration;

use serde::Deserialize;
use serde::Serialize;
use serde_json::to_string;

#[derive(Deserialize)]
struct WeatherDesc {
    value: String,
}

#[derive(Deserialize)]
struct CurrentCondition {
    #[serde(rename = "weatherDesc")]
    weather_desc: Vec<WeatherDesc>,
    #[serde(rename = "temp_C")]
    temp_c: String,
    #[serde(rename = "FeelsLikeC")]
    feels_like_c: String,
    humidity: String,
    #[serde(rename = "precipMM")]
    precip_mm: String,
}

#[derive(Deserialize)]
struct Hourly {
    chanceofrain: String,
}

#[derive(Deserialize)]
struct WeatherDay {
    hourly: Vec<Hourly>,
}

#[derive(Deserialize)]
struct NearestArea {
    #[serde(rename = "areaName")]
    area_name: Vec<WeatherDesc>,
    region: Vec<WeatherDesc>,
    country: Vec<WeatherDesc>,
}


#[derive(Deserialize)]
struct WttrResponse {
    current_condition: Vec<CurrentCondition>,
    weather: Vec<WeatherDay>,
    nearest_area: Vec<NearestArea>,
}


#[derive(Serialize)]
struct Waybar {
    text: String,
    tooltip: String,
}


#[derive(Default)]
struct Area {
    area_name: Option<String>,
    region: Option<String>,
    country: Option<String>,
}


#[derive(Default)]
struct HowItLooks {
    available: bool,
    cond: String,
    temp_c: Option<i16>,
    feels_like_c: Option<i16>,
    rain_pct: Option<u8>,
    precip_mm: Option<u16>,
    humidity: Option<u8>,
    area: Option<Area>,
}


trait OptionFormat {
    fn fmt_or(self, fallback: &str) -> String;
}


impl<T: Display> OptionFormat for Option<T> {
    fn fmt_or(self, fallback: &str) -> String {
        self.map(|v| v.to_string())
            .unwrap_or_else(|| fallback.into())
    }
}


impl HowItLooks {
    fn to_waybar(&self) -> Waybar {
        let symbol = condition_symbol(self.cond.as_str());
        let text = if self.rain_pct.unwrap_or(0) > 5 {
            format!("{}{}% {}°C", symbol, self.rain_pct.fmt_or("--"),
                    self.temp_c.fmt_or("--"))
        } else {
            format!("{} {}°C", symbol, self.temp_c.fmt_or("--"))
        };

        if !self.available {
            return Waybar {
                text: text.into(),
                tooltip: "weather unavailable".into()
            };
        }

        let location = self.area.as_ref().map(|area| {
            [
                area.area_name.as_deref(),
                area.region.as_deref(),
                area.country.as_deref(),
            ]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
        });

        let tooltip = format!(
            "{} | feels like {}°C | humidity {}% | rain {}mm ({}%){}",
            self.cond, self.feels_like_c.fmt_or("--"),
            self.humidity.fmt_or("--"),
            self.precip_mm.fmt_or("--"),
            self.rain_pct.fmt_or("--"),
            location.map(|l| format!(" | {l}")).unwrap_or_default()
        );

        Waybar { text, tooltip }
    }
}


fn condition_symbol(condition: &str) -> &'static str {
    let lower = condition.to_lowercase();
    if lower.contains("sun") || lower.contains("clear") {
        "☀"
    } else if lower.contains("cloud") || lower.contains("overcast") {
        "☁"
    } else if lower.contains("rain") || lower.contains("drizzle") {
        "☂"
    } else if lower.contains("snow") || lower.contains("blizzard") {
        "❄"
    } else if lower.contains("thunder") || lower.contains("storm") {
        "⚡"
    } else if lower.contains("fog") || lower.contains("mist") {
        "≋"
    } else {
        "?"
    }
}


fn parse_wttr_response(data: &WttrResponse) -> HowItLooks {
    let current_cond = data.current_condition.first();
    let cond = current_cond
        .and_then(|c| c.weather_desc.first())
        .map(|d| d.value.as_str())
        .unwrap_or_else(|| "Unknown".into());

    let rain_pct: u8 = data
        .weather
        .first()
        .map(|w| {
            w.hourly
                .iter()
                .filter_map(|h| h.chanceofrain.parse::<u8>().ok())
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);

    let area = data.nearest_area.first().map(|a| {
        Area {
            area_name: a.area_name.first().map(|v| v.value.clone()),
            region: a.region.first().map(|v| v.value.clone()),
            country: a.country.first().map(|v| v.value.clone()),
        }
    });

    HowItLooks {
        available: true,
        cond: cond.to_string(),
        temp_c: current_cond.unwrap().temp_c.parse::<i16>().ok(),
        feels_like_c: current_cond.unwrap().feels_like_c.parse::<i16>().ok(),
        rain_pct: Some(rain_pct),
        precip_mm: current_cond.unwrap().precip_mm.parse::<u16>().ok(),
        humidity: current_cond.unwrap().humidity.parse::<u8>().ok(),
        area: area,
    }
}

const MAX_RETRIES: u32 = 3;
const REQUEST_TIMEOUT_SECS: u64 = 8;


async fn fetch_from_wttr() -> HowItLooks {
    let location = env::var("WEATHER_LOCATION").unwrap_or_default();
    let url = format!("https://wttr.in/{}?format=j1", location);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .expect("failed to build HTTP client");

    let mut last_error = String::new();
    let mut backoff = Duration::from_secs(2);

    for attempt in 0..MAX_RETRIES {
        if attempt > 0 {
            tokio::time::sleep(backoff).await;
            backoff *= 2;
        }

        let resp = match client.get(&url).send().await {
            Err(e) => {
                last_error = e.to_string();
                continue;
            }
            Ok(r) => r,
        };

        match resp.json::<WttrResponse>().await {
            Err(e) => {
                last_error = e.to_string();
                continue;
            }
            Ok(data) => {
                return parse_wttr_response(&data);
            }
        }
    }

    eprintln!("weather fetch failed after {MAX_RETRIES} attempts: {last_error}");
    HowItLooks::default()
}


#[tokio::main]
async fn main() {
    let hil = fetch_from_wttr().await;
    let waybar = hil.to_waybar();
    println!("{}", to_string(&waybar).unwrap());
}
