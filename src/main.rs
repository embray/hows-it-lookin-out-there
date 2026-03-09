use std::env;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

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
        "~"
    }
}

fn format_output(data: &WttrResponse) -> Option<String> {
    let cond = data.current_condition.first()?;
    let condition = cond.weather_desc.first().map(|d| d.value.as_str()).unwrap_or("Unknown");
    let symbol = condition_symbol(condition);

    let rain_pct: u32 = data
        .weather
        .first()
        .map(|w| {
            w.hourly
                .iter()
                .filter_map(|h| h.chanceofrain.parse::<u32>().ok())
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);

    let text = if rain_pct > 5 {
        format!("{}{}% {}°C", symbol, rain_pct, cond.temp_c)
    } else {
        format!("{} {}°C", symbol, cond.temp_c)
    };

    let location = data.nearest_area.first().map(|a| {
        let city    = a.area_name.first().map(|v| v.value.as_str()).unwrap_or("");
        let region  = a.region.first().map(|v| v.value.as_str()).unwrap_or("");
        let country = a.country.first().map(|v| v.value.as_str()).unwrap_or("");
        [city, region, country]
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    });

    let tooltip = format!(
        "{} | feels like {}°C | humidity {}% | rain {}mm ({}%){}",
        condition, cond.feels_like_c, cond.humidity, cond.precip_mm, rain_pct,
        location.map(|l| format!(" | {l}")).unwrap_or_default()
    );

    Some(json!({"text": text, "tooltip": tooltip}).to_string())
}

const MAX_RETRIES: u32 = 3;
const REQUEST_TIMEOUT_SECS: u64 = 8;

#[tokio::main]
async fn main() {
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
            Err(e) => { last_error = e.to_string(); continue; }
            Ok(r) => r,
        };

        match resp.json::<WttrResponse>().await {
            Err(e) => { last_error = e.to_string(); continue; }
            Ok(data) => match format_output(&data) {
                None => { last_error = "unexpected response structure".into(); continue; }
                Some(out) => { println!("{out}"); return; }
            }
        }
    }

    eprintln!("weather fetch failed after {MAX_RETRIES} attempts: {last_error}");
    println!(r#"{{"text": "? --°C", "tooltip": "weather unavailable"}}"#);
}
