// Copyright © 2026 AetherCast Contributors
// SPDX-License-Identifier: MIT

//! Open-Meteo API adapter.
//!
//! Fully free, no API key required. Primary provider.
//!
//! Documentation: https://open-meteo.com/

use crate::models::weather::{
    WeatherCondition, WeatherData, Temperature, condition_to_icon,
    wmo_code_to_condition, wmo_code_to_description, wind_direction_from_angle,
};
use crate::services::weather_service::{WeatherService, WeatherError};
use chrono::NaiveDate;
use serde::Deserialize;
use std::collections::HashMap;

pub struct OpenMeteoProvider {
    client: reqwest::Client,
}

impl OpenMeteoProvider {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }
}

#[async_trait::async_trait]
impl WeatherService for OpenMeteoProvider {
    fn name(&self) -> &str {
        "Open-Meteo"
    }

    async fn fetch(
        &self,
        lat: f64,
        lon: f64,
    ) -> Result<(WeatherData, WeatherData, Vec<WeatherData>), WeatherError> {
        let today = chrono::Local::now().date_naive();
        let tomorrow = today + chrono::Duration::days(1);

        // Build URL for daily + hourly forecast
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,precipitation,rain,showers,snowfall,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m,wind_gusts_10m,uv_index,visibility&daily=weather_code,temperature_2m_max,temperature_2m_min,apparent_temperature_max,apparent_temperature_min,precipitation_sum,wind_speed_10m_max,wind_direction_10m_dominant,uv_index_max&hourly=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation_probability,weather_code,wind_speed_10m,wind_direction_10m,pressure_msl,visibility&timezone=auto&forecast_days=16",
            lat, lon
        );

        tracing::debug!(url = %url, "Fetching weather from Open-Meteo");

        let response = self.client.get(&url).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(WeatherError::ProviderError(
                format!("Open-Meteo returned status {}", status),
            ));
        }

        let body: OpenMeteoResponse = response.json().await?;

        // Parse current weather
        let current = parse_current(&body)?;

        // Open-Meteo doesn't provide visibility, pressure or humidity in the
        // daily block; use hourly noon values as daily representatives.
        let daily_visibility: HashMap<NaiveDate, f32> =
            noon_values(&body.hourly.time, &body.hourly.visibility)
                .into_iter()
                .map(|(date, meters)| (date, meters / 1000.0))
                .collect();
        let daily_humidity = noon_values(&body.hourly.time, &body.hourly.relative_humidity_2m);
        let daily_pressure = noon_values(&body.hourly.time, &body.hourly.pressure_msl);

        // Parse daily forecast (skip today index 0, start from tomorrow)
        let daily = &body.daily;
        let mut today_weather: Option<WeatherData> = None;
        let mut tomorrow_weather: Option<WeatherData> = None;
        let mut weekly: Vec<WeatherData> = Vec::new();

        for i in 0..daily.time.len() {
            let date = daily.time[i].parse::<NaiveDate>()
                .map_err(|e| WeatherError::InvalidResponse(format!("Invalid date: {}", e)))?;

            // Days whose core fields are null (missing model slots, e.g. the
            // last forecast day) are skipped instead of poisoning the whole
            // response decode.
            let (Some(code), Some(tmax), Some(tmin)) = (
                daily.weather_code.get(i).copied().flatten(),
                daily.temperature_2m_max.get(i).copied().flatten(),
                daily.temperature_2m_min.get(i).copied().flatten(),
            ) else {
                continue;
            };

            let weather = WeatherData {
                date,
                temperature: Temperature {
                    current: tmax,
                    min: tmin,
                    max: tmax,
                    unit: crate::models::weather::TemperatureUnit::Celsius,
                },
                pressure: daily_pressure.get(&date).copied().unwrap_or(1013.0),
                wind_speed: daily.wind_speed_10m_max.get(i).copied().flatten().unwrap_or(0.0),
                wind_direction: wind_direction_from_angle(
                    daily.wind_direction_10m_dominant.get(i).copied().flatten().unwrap_or(0.0),
                ),
                humidity: daily_humidity.get(&date).copied().unwrap_or(50.0).round() as u8,
                condition: wmo_code_to_condition(code),
                description: wmo_code_to_description(code).to_string(),
                icon_code: condition_to_icon(&wmo_code_to_condition(code)).to_string(),
                feels_like: daily.apparent_temperature_max.get(i).copied().flatten().unwrap_or(tmax),
                uv_index: daily.uv_index_max.get(i).copied().flatten(),
                precipitation: daily.precipitation_sum.get(i).copied().flatten().unwrap_or(0.0),
                visibility: daily_visibility.get(&date).copied(),
            };

            if date == today {
                today_weather = Some(weather);
            } else if date == tomorrow {
                tomorrow_weather = Some(weather);
            } else if date > today {
                weekly.push(weather);
            }
        }

        // Use current data for today if daily didn't have it
        let mut today = today_weather.unwrap_or_else(|| current.clone());
        // Current conditions are authoritative for today; the daily values
        // above are midday hourly representatives
        today.pressure = current.pressure;
        today.humidity = current.humidity;
        if today.visibility.is_none() {
            today.visibility = current.visibility;
        }
        let tomorrow = tomorrow_weather.unwrap_or_else(|| {
            // Generate tomorrow from weekly if available
            weekly.first().cloned().unwrap_or_else(|| WeatherData {
                date: tomorrow,
                temperature: Temperature { current: 15.0, min: 8.0, max: 20.0, unit: crate::models::weather::TemperatureUnit::Celsius },
                pressure: 1013.0,
                wind_speed: 10.0,
                wind_direction: "N".to_string(),
                humidity: 60,
                condition: WeatherCondition::PartlyCloudy,
                description: "Partly cloudy".to_string(),
                icon_code: "partly-cloudy".to_string(),
                feels_like: 14.0,
                uv_index: None,
                precipitation: 0.0,
                visibility: None,
            })
        });

        tracing::info!(provider = "open_meteo", "Successfully fetched weather data");

        Ok((today, tomorrow, weekly))
    }
}

fn parse_current(body: &OpenMeteoResponse) -> Result<WeatherData, WeatherError> {
    let current = &body.current;
    let today = chrono::Local::now().date_naive();

    Ok(WeatherData {
        date: today,
        temperature: Temperature {
            current: current.temperature_2m,
            min: current.temperature_2m - 3.0,
            max: current.temperature_2m + 3.0,
            unit: crate::models::weather::TemperatureUnit::Celsius,
        },
        pressure: current.surface_pressure,
        wind_speed: current.wind_speed_10m,
        wind_direction: wind_direction_from_angle(current.wind_direction_10m),
        humidity: current.relative_humidity_2m as u8,
        condition: wmo_code_to_condition(current.weather_code),
        description: wmo_code_to_description(current.weather_code).to_string(),
        icon_code: condition_to_icon(&wmo_code_to_condition(current.weather_code)).to_string(),
        feels_like: current.apparent_temperature,
        uv_index: Some(current.uv_index),
        precipitation: current.precipitation,
        visibility: Some(current.visibility / 1000.0), // API returns meters
    })
}

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    current: CurrentWeather,
    daily: DailyWeather,
    hourly: HourlyWeather,
}

#[derive(Debug, Deserialize)]
struct CurrentWeather {
    temperature_2m: f32,
    relative_humidity_2m: u8,
    apparent_temperature: f32,
    precipitation: f32,
    weather_code: i32,
    surface_pressure: f32,
    wind_speed_10m: f32,
    wind_direction_10m: f32,
    wind_gusts_10m: f32,
    uv_index: f32,
    visibility: f32, // meters
}

// Array fields are `Option` per element: Open-Meteo inserts JSON nulls for
// missing model slots (e.g. all daily fields of the last forecast day).
// `Option` keeps every array index-aligned with `time`; the parse loops skip
// `None`. Filtering nulls out of the value arrays would desync them from
// `time`, so alignment must be preserved instead.
#[derive(Debug, Deserialize)]
struct DailyWeather {
    time: Vec<String>,
    weather_code: Vec<Option<i32>>,
    temperature_2m_max: Vec<Option<f32>>,
    temperature_2m_min: Vec<Option<f32>>,
    apparent_temperature_max: Vec<Option<f32>>,
    apparent_temperature_min: Vec<Option<f32>>,
    precipitation_sum: Vec<Option<f32>>,
    wind_speed_10m_max: Vec<Option<f32>>,
    wind_direction_10m_dominant: Vec<Option<f32>>,
    uv_index_max: Vec<Option<f32>>,
}

#[derive(Debug, Deserialize)]
struct HourlyWeather {
    time: Vec<String>,
    visibility: Vec<Option<f32>>, // meters
    relative_humidity_2m: Vec<Option<f32>>,
    pressure_msl: Vec<Option<f32>>, // hPa
}

/// Extract the noon (12:00) value per day from hourly data.
/// Open-Meteo doesn't provide visibility, pressure or humidity in the
/// daily block, so midday hourly values serve as daily representatives.
fn noon_values(times: &[String], values: &[Option<f32>]) -> HashMap<NaiveDate, f32> {
    let mut map = HashMap::new();
    for (i, t) in times.iter().enumerate() {
        let Some((date_str, hour)) = t.split_once('T') else { continue };
        if !hour.starts_with("12") {
            continue;
        }
        if let (Ok(date), Some(&Some(v))) = (date_str.parse::<NaiveDate>(), values.get(i)) {
            map.insert(date, v);
        }
    }
    map
}
