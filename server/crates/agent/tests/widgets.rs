//! The widget tool against stand-ins for Open-Meteo and Alpha Vantage
//! (#469).

use agent::widgets::{run, Config};
use axum::{extract::Query, routing::get, Json, Router};
use serde_json::{json, Value};
use std::collections::HashMap;

async fn providers() -> String {
    let app = Router::new()
        .route(
            "/v1/search",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                if q.get("name").map(String::as_str) == Some("Chennai") {
                    Json(json!({"results": [{"name": "Chennai", "country": "India", "latitude": 13.08, "longitude": 80.27}]}))
                } else {
                    Json(json!({}))
                }
            }),
        )
        .route(
            "/v1/forecast",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(q["latitude"], "13.08");
                assert!(q["current"].contains("weather_code"));
                Json(json!({"current": {"temperature_2m": 31.2, "weather_code": 0}}))
            }),
        )
        .route(
            "/query",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(q["function"], "GLOBAL_QUOTE");
                assert_eq!(q["apikey"], "k3y");
                let body: Value = match q["symbol"].as_str() {
                    "IBM" => json!({"Global Quote": {"01. symbol": "IBM", "05. price": "251.4000", "10. change percent": "-0.7523%"}}),
                    "BUSY" => json!({"Note": "rate limited"}),
                    _ => json!({"Global Quote": {}}),
                };
                Json(body)
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

#[tokio::test]
async fn weather_and_stock_widgets_come_from_the_configured_providers() {
    let base = providers().await;
    let config = Config {
        weather: true,
        stock_key: Some("k3y".into()),
        geocode_url: base.clone(),
        forecast_url: base.clone(),
        stock_url: base,
    };

    let out = run(&config, &json!({"kind": "weather", "location": "Chennai"})).await;
    assert!(!out.is_error, "{}", out.output);
    assert_eq!(out.output, "Chennai, India: 31.2 °C, clear (Open-Meteo)");
    assert_eq!(
        out.meta.unwrap()["widget"],
        json!({"kind": "weather", "location": "Chennai, India", "temperature_c": 31.2, "condition": "clear"})
    );
    let out = run(&config, &json!({"kind": "weather", "location": "Atlantis"})).await;
    assert!(out.is_error && out.output.contains("no place called Atlantis"));

    let out = run(&config, &json!({"kind": "stock", "symbol": "IBM"})).await;
    assert!(!out.is_error, "{}", out.output);
    assert_eq!(out.output, "IBM: 251.4, -0.75% today (Alpha Vantage)");
    assert_eq!(out.meta.unwrap()["widget"]["price"], 251.4);
    assert!(
        run(&config, &json!({"kind": "stock", "symbol": "NOPE"}))
            .await
            .is_error
    );
    let busy = run(&config, &json!({"kind": "stock", "symbol": "BUSY"})).await;
    assert!(busy.is_error && busy.output.contains("refused"));
}
