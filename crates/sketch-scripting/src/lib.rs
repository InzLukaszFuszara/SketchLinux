// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON-RPC 2.0 host for Ruby scripts and BDD steps.
//!
//! Transport: one JSON object per line over stdio (`sketchlinux --headless --rpc=stdio`).
//! Every public method is listed in [`PUBLIC_METHODS`]; the host records which of them were
//! called so CI can fail on API methods that no scenario exercises (ROADMAP §6.1).

use std::collections::BTreeSet;
use std::io::{BufRead, Write};

use serde_json::{Value, json};
use sketch_core::Pov;
use sketch_doc::{DocError, Document, SetActivePlanePov};

/// Translates an English message id into the given locale (`"en"`, `"pl"`).
pub type Translator = Box<dyn Fn(&str, &str) -> String + Send>;

/// Public API methods (meta methods `rpc.*` are excluded from coverage).
pub const PUBLIC_METHODS: &[&str] = &[
    "version",
    "reset",
    "document.state_hash",
    "document.undo",
    "document.redo",
    "plane.active",
    "plane.set_pov",
    "i18n.translate",
];

/// JSON-RPC error code for domain errors (invalid geometry, nothing to undo, …).
pub const DOMAIN_ERROR: i64 = -32001;

/// The RPC host: one document, one locale.
pub struct Host {
    document: Document,
    locale: String,
    translate: Translator,
    called: BTreeSet<String>,
}

impl Host {
    /// Creates a host with a fresh document.
    pub fn new(locale: &str, translate: Translator) -> Self {
        Self {
            document: Document::new(),
            locale: locale.into(),
            translate,
            called: BTreeSet::new(),
        }
    }

    /// Handles one request object and returns the response (or `None` for notifications).
    pub fn handle(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id").cloned();
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        if PUBLIC_METHODS.contains(&method) {
            self.called.insert(method.to_owned());
        }
        let result = self.dispatch(method, &params);
        let id = id?;
        Some(match result {
            Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
            Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error}),
        })
    }

    /// Serves requests line by line until the input ends or `rpc.shutdown` is called.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(&line) {
                Ok(request) => {
                    let shutdown = request.get("method") == Some(&json!("rpc.shutdown"));
                    let response = self.handle(&request);
                    if shutdown {
                        if let Some(r) = response {
                            writeln!(output, "{r}")?;
                            output.flush()?;
                        }
                        return Ok(());
                    }
                    response
                }
                Err(e) => Some(json!({"jsonrpc": "2.0", "id": null,
                    "error": {"code": -32700, "message": format!("Parse error: {e}")}})),
            };
            if let Some(r) = response {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, Value> {
        match method {
            "version" => Ok(json!({"version": env!("CARGO_PKG_VERSION"), "protocol": 1})),
            "reset" => {
                if let Some(locale) = params.get("locale").and_then(Value::as_str) {
                    self.locale = locale.into();
                }
                self.document = Document::new();
                Ok(json!({"locale": self.locale}))
            }
            "document.state_hash" => Ok(json!(self.document.state_hash())),
            "document.undo" => self
                .document
                .undo()
                .map(|()| json!(true))
                .map_err(|e| self.domain(&e)),
            "document.redo" => self
                .document
                .redo()
                .map(|()| json!(true))
                .map_err(|e| self.domain(&e)),
            "plane.active" => Ok(self.active_plane_json()),
            "plane.set_pov" => {
                let pov = parse_pov(params)
                    .ok_or_else(|| invalid_params("expected {\"pov\": [x, y, z]}"))?;
                self.document
                    .execute(Box::new(SetActivePlanePov::new(pov)))
                    .map_err(|e| self.domain(&e))?;
                Ok(self.active_plane_json())
            }
            "i18n.translate" => {
                let id = params
                    .get("message_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                Ok(json!((self.translate)(&self.locale, id)))
            }
            "rpc.methods" => Ok(json!(PUBLIC_METHODS)),
            "rpc.coverage" => {
                let uncalled: Vec<&str> = PUBLIC_METHODS
                    .iter()
                    .copied()
                    .filter(|m| !self.called.contains(*m))
                    .collect();
                Ok(json!({"called": self.called, "uncalled": uncalled}))
            }
            "rpc.shutdown" => Ok(json!(true)),
            _ => Err(json!({"code": -32601, "message": format!("Method not found: {method}")})),
        }
    }

    fn domain(&self, error: &DocError) -> Value {
        let id = error.message_id();
        json!({"code": DOMAIN_ERROR, "message": (self.translate)(&self.locale, id),
               "data": {"message_id": id}})
    }

    fn active_plane_json(&self) -> Value {
        let plane = self.document.active_plane();
        let frame = plane.frame();
        let tilt = plane.pov.tilt().expect("valid plane");
        json!({
            "name": plane.name,
            "origin": plane.origin.to_array(),
            "pov": [plane.pov.x, plane.pov.y, plane.pov.z],
            "normal": frame.n.to_array(),
            "u": frame.u.to_array(),
            "w": frame.w.to_array(),
            "tilt": {
                "angle_deg": tilt.angle_deg,
                "rising_towards": tilt.rising_towards.map(|d| d.to_array()),
            },
        })
    }
}

fn parse_pov(params: &Value) -> Option<Pov> {
    let a = params.get("pov")?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some(Pov::new(a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?))
}

fn invalid_params(message: &str) -> Value {
    json!({"code": -32602, "message": message})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Host {
        Host::new(
            "en",
            Box::new(|locale, id| {
                if locale == "pl" && id == "The vector has zero length" {
                    "Wektor ma zerową długość".into()
                } else {
                    id.into()
                }
            }),
        )
    }

    #[test]
    fn set_pov_and_undo() {
        let mut h = host();
        let r = h.handle(&json!({"jsonrpc":"2.0","id":1,"method":"plane.set_pov","params":{"pov":[0,0,100]}})).unwrap();
        let n = r["result"]["normal"].as_array().unwrap();
        assert!((n[0].as_f64().unwrap() + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        let r = h
            .handle(&json!({"jsonrpc":"2.0","id":2,"method":"document.undo"}))
            .unwrap();
        assert_eq!(r["result"], json!(true));
    }

    #[test]
    fn degenerate_pov_gives_localised_domain_error() {
        let mut h = host();
        h.handle(&json!({"jsonrpc":"2.0","id":1,"method":"reset","params":{"locale":"pl"}}));
        let r = h.handle(&json!({"jsonrpc":"2.0","id":2,"method":"plane.set_pov","params":{"pov":[-100,0,0]}})).unwrap();
        assert_eq!(r["error"]["code"], json!(DOMAIN_ERROR));
        assert_eq!(r["error"]["message"], json!("Wektor ma zerową długość"));
        assert_eq!(
            r["error"]["data"]["message_id"],
            json!("The vector has zero length")
        );
    }

    #[test]
    fn serve_reads_lines_and_reports_coverage() {
        let mut h = host();
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"version\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"rpc.coverage\"}\n";
        let mut out = Vec::new();
        h.serve(&input[..], &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("\"called\":[\"version\"]"));
    }
}
