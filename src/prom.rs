// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ltop contributors

//! Minimal Prometheus HTTP API client (instant and range queries).

use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

pub type Labels = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub labels: Labels,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub labels: Labels,
    pub points: Vec<(f64, f64)>,
}

pub trait Source: Send {
    fn query(&self, q: &str) -> Result<Vec<Sample>, String>;
    fn query_range(&self, q: &str, start: f64, end: f64, step: f64) -> Result<Vec<Series>, String>;
}

pub struct Prometheus {
    base: String,
    agent: ureq::Agent,
    token: Option<String>,
}

impl Prometheus {
    pub fn new(base: &str, timeout_ms: u64, token: Option<String>) -> Prometheus {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_millis(timeout_ms))
            .build();
        Prometheus {
            base: base.trim_end_matches('/').to_string(),
            agent,
            token,
        }
    }

    fn get(&self, path: &str, params: &[(&str, String)]) -> Result<Value, String> {
        let mut req = self.agent.get(&format!("{}{}", self.base, path));
        for (k, v) in params {
            req = req.query(k, v);
        }
        if let Some(t) = &self.token {
            req = req.set("Authorization", &format!("Bearer {t}"));
        }
        let body = match req.call() {
            Ok(resp) => resp.into_string().map_err(|e| e.to_string())?,
            // Prometheus answers bad queries with 400 and a JSON error body.
            Err(ureq::Error::Status(code, resp)) => {
                let text = resp.into_string().unwrap_or_default();
                let msg = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|v| v.get("error").and_then(Value::as_str).map(String::from))
                    .unwrap_or_else(|| format!("HTTP {code}"));
                return Err(msg);
            }
            Err(e) => return Err(e.to_string()),
        };
        let v: Value = serde_json::from_str(&body).map_err(|e| format!("bad JSON: {e}"))?;
        if v.get("status").and_then(Value::as_str) != Some("success") {
            return Err(v
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("query failed")
                .to_string());
        }
        Ok(v)
    }
}

impl Source for Prometheus {
    fn query(&self, q: &str) -> Result<Vec<Sample>, String> {
        let v = self.get("/api/v1/query", &[("query", q.to_string())])?;
        Ok(parse_vector(&v))
    }

    fn query_range(&self, q: &str, start: f64, end: f64, step: f64) -> Result<Vec<Series>, String> {
        let v = self.get(
            "/api/v1/query_range",
            &[
                ("query", q.to_string()),
                ("start", format!("{start:.3}")),
                ("end", format!("{end:.3}")),
                ("step", format!("{step:.3}")),
            ],
        )?;
        Ok(parse_matrix(&v))
    }
}

fn labels_of(item: &Value) -> Labels {
    item.get("metric")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn number(v: &Value) -> Option<f64> {
    let f: f64 = v.as_str()?.parse().ok()?;
    f.is_finite().then_some(f)
}

/// Instant vector or scalar result; NaN and infinite values are dropped.
pub fn parse_vector(v: &Value) -> Vec<Sample> {
    let data = &v["data"];
    match data["resultType"].as_str() {
        Some("vector") => data["result"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|item| {
                        Some(Sample {
                            labels: labels_of(item),
                            value: number(&item["value"][1])?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Some("scalar") => number(&data["result"][1])
            .map(|value| {
                vec![Sample {
                    labels: Labels::new(),
                    value,
                }]
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub fn parse_matrix(v: &Value) -> Vec<Series> {
    v["data"]["result"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|item| Series {
                    labels: labels_of(item),
                    points: item["values"]
                        .as_array()
                        .map(|p| {
                            p.iter()
                                .filter_map(|pt| Some((pt[0].as_f64()?, number(&pt[1])?)))
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_results_are_parsed() {
        let v: Value = serde_json::from_str(
            r#"{"status":"success","data":{"resultType":"vector","result":[
                {"metric":{"host":"a"},"value":[1.0,"12.5"]},
                {"metric":{"host":"b"},"value":[1.0,"NaN"]}]}}"#,
        )
        .unwrap();
        let s = parse_vector(&v);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].labels["host"], "a");
        assert_eq!(s[0].value, 12.5);
    }

    #[test]
    fn scalar_and_matrix_results_are_parsed() {
        let v: Value = serde_json::from_str(
            r#"{"status":"success","data":{"resultType":"scalar","result":[1.0,"3"]}}"#,
        )
        .unwrap();
        assert_eq!(parse_vector(&v)[0].value, 3.0);
        let m: Value = serde_json::from_str(
            r#"{"status":"success","data":{"resultType":"matrix","result":[
                {"metric":{"host":"a"},"values":[[10,"1"],[15,"2"]]}]}}"#,
        )
        .unwrap();
        let s = parse_matrix(&m);
        assert_eq!(s[0].points, vec![(10.0, 1.0), (15.0, 2.0)]);
    }
}
