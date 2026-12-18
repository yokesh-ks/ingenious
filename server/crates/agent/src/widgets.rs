//! The `widget` tool (PRD 2.0 §7, #469): a small card above an answer for
//! a calculation, the weather or a stock price. Calculations are worked out
//! here; weather comes from Open-Meteo and stock prices from Alpha Vantage,
//! once the user turns them on in Settings.

use std::time::Duration;

use api_types::Widget;
use serde_json::{json, Value};

use crate::tools::ToolOutcome;

/// The longest expression the calculator takes.
const MAX_EXPRESSION: usize = 200;
/// How deeply brackets and signs may nest.
const MAX_DEPTH: usize = 64;
/// How long a provider may take to answer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Where weather and stock prices come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Whether weather comes from Open-Meteo.
    pub weather: bool,
    /// The Alpha Vantage key, when stock prices are on.
    pub stock_key: Option<String>,
    pub geocode_url: String,
    pub forecast_url: String,
    pub stock_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            weather: false,
            stock_key: None,
            geocode_url: "https://geocoding-api.open-meteo.com".into(),
            forecast_url: "https://api.open-meteo.com".into(),
            stock_url: "https://www.alphavantage.co".into(),
        }
    }
}

/// Runs the `widget` tool.
pub async fn run(config: &Config, input: &Value) -> ToolOutcome {
    match input["kind"].as_str() {
        Some("calculator") => {
            let Some(expression) = text(input, "expression") else {
                return ToolOutcome::error("missing string argument: expression");
            };
            match calculate(expression) {
                Ok(value) => {
                    let result = format_number(value);
                    shown(
                        format!("{expression} = {result}"),
                        Widget::Calculator {
                            expression: expression.to_string(),
                            result,
                        },
                    )
                }
                Err(why) => ToolOutcome::error(format!("cannot work out {expression}: {why}")),
            }
        }
        Some("weather") => {
            let Some(location) = text(input, "location") else {
                return ToolOutcome::error("missing string argument: location");
            };
            if !config.weather {
                return unavailable("weather");
            }
            match weather(config, location).await {
                Ok(widget) => {
                    let Widget::Weather {
                        location,
                        temperature_c,
                        condition,
                    } = &widget
                    else {
                        unreachable!("weather() answers a weather widget");
                    };
                    shown(
                        format!("{location}: {temperature_c:.1} °C, {condition} (Open-Meteo)"),
                        widget.clone(),
                    )
                }
                Err(why) => ToolOutcome::error(format!("cannot get the weather: {why}")),
            }
        }
        Some("stock") => {
            let Some(symbol) = text(input, "symbol") else {
                return ToolOutcome::error("missing string argument: symbol");
            };
            let Some(key) = &config.stock_key else {
                return unavailable("stock");
            };
            match stock(config, key, symbol).await {
                Ok(widget) => {
                    let Widget::Stock {
                        symbol,
                        price,
                        change_percent,
                    } = &widget
                    else {
                        unreachable!("stock() answers a stock widget");
                    };
                    let change = change_percent
                        .map(|c| format!(", {c:+.2}% today"))
                        .unwrap_or_default();
                    shown(
                        format!("{symbol}: {price}{change} (Alpha Vantage)"),
                        widget.clone(),
                    )
                }
                Err(why) => ToolOutcome::error(format!("cannot get the price: {why}")),
            }
        }
        _ => ToolOutcome::error("kind must be calculator, weather or stock"),
    }
}

fn text<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input[key].as_str().map(str::trim).filter(|t| !t.is_empty())
}

fn shown(output: String, widget: Widget) -> ToolOutcome {
    ToolOutcome {
        output,
        is_error: false,
        meta: Some(json!({ "widget": widget })),
    }
}

/// No provider is set: the agent says so, and the card offers Settings.
fn unavailable(widget: &str) -> ToolOutcome {
    let name = if widget == "weather" {
        "weather provider"
    } else {
        "stock price provider"
    };
    ToolOutcome {
        output: format!(
            "No {name} is set, so there is no {widget} widget. The user can set one in Settings → Widgets."
        ),
        is_error: false,
        meta: Some(json!({ "widget": Widget::Unavailable { widget: widget.into() } })),
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())
}

/// `base` with `params` as its query.
fn url(base: &str, params: &[(&str, &str)]) -> Result<reqwest::Url, String> {
    reqwest::Url::parse_with_params(base, params).map_err(|e| e.to_string())
}

async fn get_json(request: reqwest::RequestBuilder) -> Result<Value, String> {
    let response = request.send().await.map_err(|e| e.to_string())?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("the provider answered {status}"));
    }
    response.json().await.map_err(|e| e.to_string())
}

/// The weather now at `location`, from Open-Meteo.
async fn weather(config: &Config, location: &str) -> Result<Widget, String> {
    let http = client()?;
    let found = get_json(http.get(url(
        &format!("{}/v1/search", config.geocode_url.trim_end_matches('/')),
        &[("name", location), ("count", "1"), ("format", "json")],
    )?))
    .await?;
    let place = &found["results"][0];
    let (Some(lat), Some(lon)) = (place["latitude"].as_f64(), place["longitude"].as_f64()) else {
        return Err(format!("Open-Meteo knows no place called {location}"));
    };
    let name = [place["name"].as_str(), place["country"].as_str()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
    let now = get_json(http.get(url(
        &format!("{}/v1/forecast", config.forecast_url.trim_end_matches('/')),
        &[
            ("latitude", lat.to_string().as_str()),
            ("longitude", lon.to_string().as_str()),
            ("current", "temperature_2m,weather_code"),
        ],
    )?))
    .await?;
    let Some(temperature_c) = now["current"]["temperature_2m"].as_f64() else {
        return Err("Open-Meteo sent no temperature".into());
    };
    let code = now["current"]["weather_code"].as_u64();
    Ok(Widget::Weather {
        location: if name.is_empty() {
            location.to_string()
        } else {
            name
        },
        temperature_c,
        condition: condition(code).into(),
    })
}

/// What a WMO weather code means, in a word the UI translates.
pub fn condition(code: Option<u64>) -> &'static str {
    match code {
        Some(0) => "clear",
        Some(1..=3) => "cloudy",
        Some(45 | 48) => "fog",
        Some(51..=57) => "drizzle",
        Some(61..=67) => "rain",
        Some(71..=77 | 85 | 86) => "snow",
        Some(80..=82) => "showers",
        Some(95..=99) => "thunderstorm",
        _ => "unknown",
    }
}

/// Symbol `symbol`'s latest price, from Alpha Vantage.
async fn stock(config: &Config, key: &str, symbol: &str) -> Result<Widget, String> {
    let quote = get_json(client()?.get(url(
        &format!("{}/query", config.stock_url.trim_end_matches('/')),
        &[
            ("function", "GLOBAL_QUOTE"),
            ("symbol", symbol),
            ("apikey", key),
        ],
    )?))
    .await?;
    if quote.get("Note").is_some() || quote.get("Information").is_some() {
        return Err(
            "Alpha Vantage refused the request; its free key allows only a few a day".into(),
        );
    }
    let q = &quote["Global Quote"];
    let Some(price) = q["05. price"].as_str().and_then(|p| p.parse::<f64>().ok()) else {
        return Err(format!("Alpha Vantage has no price for {symbol}"));
    };
    let change_percent = q["10. change percent"]
        .as_str()
        .and_then(|c| c.trim_end_matches('%').parse::<f64>().ok());
    Ok(Widget::Stock {
        symbol: q["01. symbol"].as_str().unwrap_or(symbol).to_string(),
        price,
        change_percent,
    })
}

/// A number as the calculator shows it.
pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    if value.abs() < 1e-6 || value.abs() >= 1e15 {
        return format!("{value:e}");
    }
    let text = format!("{value:.10}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Works out an arithmetic expression: numbers, `+ - * / % ^`, brackets,
/// `pi` and `e`, and `sqrt abs ln log sin cos tan round floor ceil`.
pub fn calculate(expression: &str) -> Result<f64, String> {
    if expression.chars().count() > MAX_EXPRESSION {
        return Err(format!("it is longer than {MAX_EXPRESSION} characters"));
    }
    let tokens = tokens(expression)?;
    let mut parser = Parser {
        tokens,
        at: 0,
        depth: 0,
    };
    let value = parser.sum()?;
    if parser.at != parser.tokens.len() {
        return Err("it has something extra at the end".into());
    }
    if !value.is_finite() {
        return Err("the result is not a finite number".into());
    }
    Ok(value)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Op(char),
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let mut number = String::new();
            while i < chars.len() {
                let d = chars[i];
                // A comma between digits separates thousands, as in 1,000.
                let separator = d == ','
                    && chars.get(i + 1).is_some_and(char::is_ascii_digit)
                    && !number.is_empty();
                if d.is_ascii_digit() || d == '.' {
                    number.push(d);
                } else if !separator {
                    break;
                }
                i += 1;
            }
            out.push(Token::Number(
                number
                    .parse()
                    .map_err(|_| format!("{number} is not a number"))?,
            ));
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphanumeric() {
                i += 1;
            }
            out.push(Token::Name(
                chars[start..i]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase(),
            ));
        } else {
            let op = match c {
                '×' => '*',
                '÷' => '/',
                '−' => '-',
                '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')' => c,
                _ => return Err(format!("it has {c}, which the calculator does not know")),
            };
            out.push(Token::Op(op));
            i += 1;
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Token::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("it nests too deeply".into());
        }
        Ok(())
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut value = self.product()?;
        loop {
            if self.eat('+') {
                value += self.product()?;
            } else if self.eat('-') {
                value -= self.product()?;
            } else {
                return Ok(value);
            }
        }
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        loop {
            if self.eat('*') {
                value *= self.unary()?;
            } else if self.eat('/') {
                let by = self.unary()?;
                if by == 0.0 {
                    return Err("it divides by zero".into());
                }
                value /= by;
            } else if self.eat('%') {
                let by = self.unary()?;
                if by == 0.0 {
                    return Err("it divides by zero".into());
                }
                value %= by;
            } else {
                return Ok(value);
            }
        }
    }

    fn unary(&mut self) -> Result<f64, String> {
        self.deeper()?;
        let value = if self.eat('-') {
            -self.unary()?
        } else if self.eat('+') {
            self.unary()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Ok(value)
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        if self.eat('^') {
            return Ok(base.powf(self.unary()?));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.peek().cloned() {
            Some(Token::Number(n)) => {
                self.at += 1;
                Ok(n)
            }
            Some(Token::Op('(')) => {
                self.at += 1;
                self.deeper()?;
                let value = self.sum()?;
                self.depth -= 1;
                if !self.eat(')') {
                    return Err("a bracket is not closed".into());
                }
                Ok(value)
            }
            Some(Token::Name(name)) => {
                self.at += 1;
                match name.as_str() {
                    "pi" => return Ok(std::f64::consts::PI),
                    "e" => return Ok(std::f64::consts::E),
                    _ => {}
                }
                let f: fn(f64) -> f64 = match name.as_str() {
                    "sqrt" => f64::sqrt,
                    "abs" => f64::abs,
                    "ln" => f64::ln,
                    "log" => f64::log10,
                    "sin" => f64::sin,
                    "cos" => f64::cos,
                    "tan" => f64::tan,
                    "round" => f64::round,
                    "floor" => f64::floor,
                    "ceil" => f64::ceil,
                    _ => return Err(format!("it has {name}, which the calculator does not know")),
                };
                if !self.eat('(') {
                    return Err(format!("{name} needs brackets, as in {name}(2)"));
                }
                self.deeper()?;
                let value = self.sum()?;
                self.depth -= 1;
                if !self.eat(')') {
                    return Err("a bracket is not closed".into());
                }
                Ok(f(value))
            }
            _ => Err("it ends too early or has two operators in a row".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calculator_follows_the_usual_order() {
        assert_eq!(calculate("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(calculate("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(calculate("-2 ^ 2").unwrap(), -4.0);
        assert_eq!(calculate("2 ^ 3 ^ 2").unwrap(), 512.0);
        assert_eq!(calculate("1,250 × 12 ÷ 100").unwrap(), 150.0);
        assert_eq!(calculate("17 % 5").unwrap(), 2.0);
        assert_eq!(calculate("sqrt(16) + abs(-2)").unwrap(), 6.0);
        assert!((calculate("2 * pi").unwrap() - std::f64::consts::TAU).abs() < 1e-12);
        assert_eq!(format_number(calculate("10 / 4").unwrap()), "2.5");
        assert_eq!(format_number(calculate("1 / 3").unwrap()), "0.3333333333");
        assert_eq!(format_number(84.0), "84");
    }

    #[test]
    fn the_calculator_refuses_what_it_cannot_work_out() {
        for bad in ["1 / 0", "2 +", "(1 + 2", "rm -rf", "2 $ 3", "sqrt 4", "1 2"] {
            assert!(calculate(bad).is_err(), "{bad}");
        }
        assert!(calculate(&"(".repeat(100)).is_err());
        assert!(calculate(&"1+".repeat(150)).is_err());
    }

    #[tokio::test]
    async fn weather_and_stocks_say_when_no_provider_is_set() {
        let config = Config::default();
        let out = run(&config, &json!({"kind": "weather", "location": "Chennai"})).await;
        assert!(!out.is_error);
        assert!(out.output.contains("Settings → Widgets"), "{}", out.output);
        assert_eq!(
            out.meta.unwrap()["widget"],
            json!({"kind": "unavailable", "widget": "weather"})
        );
        let out = run(&config, &json!({"kind": "stock", "symbol": "IBM"})).await;
        assert_eq!(out.meta.unwrap()["widget"]["widget"], "stock");
        let out = run(
            &config,
            &json!({"kind": "calculator", "expression": "12 * 7"}),
        )
        .await;
        assert_eq!(out.output, "12 * 7 = 84");
        assert_eq!(
            out.meta.unwrap()["widget"],
            json!({"kind": "calculator", "expression": "12 * 7", "result": "84"})
        );
        assert!(run(&config, &json!({"kind": "tides"})).await.is_error);
    }

    #[test]
    fn weather_codes_become_words() {
        assert_eq!(condition(Some(0)), "clear");
        assert_eq!(condition(Some(63)), "rain");
        assert_eq!(condition(Some(96)), "thunderstorm");
        assert_eq!(condition(None), "unknown");
    }
}
