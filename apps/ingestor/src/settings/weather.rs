use serde::Deserialize;

/// `Weather` section: hourly air temperature forecasts per segment (Open-Meteo, no key).
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct WeatherOptions {
    pub base_url: String,
    /// Days before today to include, so a departure earlier today still finds values.
    pub past_days: u32,
    pub forecast_days: u32,
}

impl Default for WeatherOptions {
    fn default() -> Self {
        Self {
            base_url: "https://api.open-meteo.com/v1/forecast".to_string(),
            past_days: 1,
            forecast_days: 3,
        }
    }
}

impl WeatherOptions {
    pub fn validate(&self) -> Result<(), String> {
        if !self.base_url.starts_with("https://") {
            return Err("Weather:BaseUrl must be an https URL".to_string());
        }
        if self.past_days > 7 || !(1..=16).contains(&self.forecast_days) {
            return Err("Weather:PastDays must be <= 7 and ForecastDays 1..=16".to_string());
        }
        Ok(())
    }
}
