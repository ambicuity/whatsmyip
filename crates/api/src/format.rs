// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Output formats: negotiation (`?format=` > `Accept` > CLI user agent > json), the
//! `fields` filter, and rendering one JSON value as json, text, yaml or csv.

use crate::ApiError;
use axum::extract::{FromRequestParts, Query, Request};
use axum::http::{HeaderValue, header, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value};
use std::collections::HashMap;

const NOT_AVAILABLE: &str = "not available";
/// User agents that get plain text unless they ask for something else.
const CLI_AGENTS: [&str; 3] = ["curl/", "wget/", "httpie/"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Text,
    Yaml,
    Csv,
}

impl Format {
    /// `?format=` wins over `Accept`, which wins over a CLI user agent; json otherwise.
    pub fn negotiate(
        query: Option<&str>,
        accept: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<Format, ApiError> {
        if let Some(q) = query {
            return Self::named(q).ok_or_else(|| {
                ApiError::InvalidInput("format must be json, text, yaml or csv".into())
            });
        }
        if let Some(f) = accept.and_then(Self::from_accept) {
            return Ok(f);
        }
        let ua = user_agent.unwrap_or_default().to_ascii_lowercase();
        let cli = CLI_AGENTS.iter().any(|a| ua.starts_with(a));
        Ok(if cli { Format::Text } else { Format::Json })
    }

    fn named(name: &str) -> Option<Format> {
        match name.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Format::Json),
            "text" | "txt" | "plain" => Some(Format::Text),
            "yaml" | "yml" => Some(Format::Yaml),
            "csv" => Some(Format::Csv),
            _ => None,
        }
    }

    fn from_accept(accept: &str) -> Option<Format> {
        let a = accept.to_ascii_lowercase();
        [
            ("application/json", Format::Json),
            ("yaml", Format::Yaml),
            ("text/csv", Format::Csv),
            ("text/plain", Format::Text),
        ]
        .into_iter()
        .find(|(m, _)| a.contains(m))
        .map(|(_, f)| f)
    }

    fn from_parts(parts: &Parts) -> Result<(Format, Option<String>), ApiError> {
        let query = Query::<HashMap<String, String>>::try_from_uri(&parts.uri)
            .map(|q| q.0)
            .unwrap_or_default();
        let header = |name| parts.headers.get(name).and_then(|v| v.to_str().ok());
        let format = Self::negotiate(
            query.get("format").map(String::as_str),
            header(header::ACCEPT),
            header(header::USER_AGENT),
        )?;
        Ok((format, query.get("fields").cloned()))
    }
}

/// Keeps only the listed top-level keys of an object, or of each object in an array.
pub fn filter_fields(v: Value, fields: Option<&str>) -> Value {
    let Some(list) = fields else { return v };
    let keep: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .collect();
    if keep.is_empty() {
        return v;
    }
    let pick = |m: Map<String, Value>| -> Value {
        Value::Object(
            m.into_iter()
                .filter(|(k, _)| keep.contains(&k.as_str()))
                .collect(),
        )
    };
    match v {
        Value::Object(m) => pick(m),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|i| match i {
                    Value::Object(m) => pick(m),
                    other => other,
                })
                .collect(),
        ),
        other => other,
    }
}

/// Content type and body for `v` in format `f`.
pub fn render(v: &Value, f: Format) -> (&'static str, String) {
    match f {
        Format::Json => (
            "application/json",
            serde_json::to_string_pretty(v)
                .map(|s| s + "\n")
                .unwrap_or_default(),
        ),
        Format::Text => ("text/plain; charset=utf-8", text(v)),
        Format::Yaml => ("application/yaml", yaml(v)),
        Format::Csv => ("text/csv; charset=utf-8", csv(v)),
    }
}

/// `v` as a response in format `f`.
pub fn respond(v: &Value, f: Format) -> Response {
    let (ct, body) = render(v, f);
    ([(header::CONTENT_TYPE, ct)], body).into_response()
}

/// Flattens nested objects to dotted keys; arrays of scalars stay as arrays.
fn flatten(v: &Value, prefix: &str, out: &mut Vec<(String, Value)>) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            for (k, val) in m {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(val, &key, out);
            }
        }
        other => out.push((prefix.to_string(), other.clone())),
    }
}

/// One value on one line: no line breaks, `null` as "not available".
/// One-line, terminal-safe text: newlines become spaces and other control
/// characters (except tab) become `\xNN`, so third-party data (TXT records,
/// registry names) cannot move the cursor or fake output.
fn terminal_safe(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\r' | '\n' => " ".to_string(),
            '\t' => "\t".to_string(),
            c if c.is_control() => format!("\\x{:02x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}

fn scalar_text(v: &Value, list_sep: &str) -> String {
    let one = |v: &Value| match v {
        Value::String(s) => terminal_safe(s),
        Value::Null => NOT_AVAILABLE.to_string(),
        other => other.to_string(),
    };
    match v {
        Value::Array(items) => items.iter().map(one).collect::<Vec<_>>().join(list_sep),
        other => one(other),
    }
}

fn text_object(v: &Value) -> String {
    let mut rows = Vec::new();
    flatten(v, "", &mut rows);
    rows.iter()
        .map(|(k, val)| format!("{k}: {}\n", scalar_text(val, ", ")))
        .collect()
}

fn text(v: &Value) -> String {
    match v {
        Value::Object(_) => text_object(v),
        Value::Array(items) if items.iter().all(Value::is_object) => {
            items.iter().map(text_object).collect::<Vec<_>>().join("\n")
        }
        Value::Array(items) => items.iter().map(|i| scalar_text(i, ", ") + "\n").collect(),
        other => scalar_text(other, ", ") + "\n",
    }
}

fn yaml_key(k: &str) -> String {
    let plain = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if plain {
        k.to_string()
    } else {
        yaml_scalar(&Value::String(k.into()))
    }
}

/// JSON scalars are valid YAML 1.2 flow scalars; strings are always double-quoted.
/// A JSON scalar is a valid YAML double-quoted scalar, except that serde_json
/// leaves DEL and C1 controls raw, which YAML forbids; escape those as `\xNN`.
fn yaml_scalar(v: &Value) -> String {
    let json = serde_json::to_string(v).unwrap_or_else(|_| "null".into());
    json.chars()
        .map(|c| match u32::from(c) {
            n @ 0x7f..=0x9f => format!("\\x{n:02x}"),
            _ => c.to_string(),
        })
        .collect()
}

/// Leading characters that make a spreadsheet treat a cell as a formula.
const FORMULA_START: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

fn yaml_lines(v: &Value, pad: &str) -> Vec<String> {
    match v {
        Value::Object(m) => m
            .iter()
            .flat_map(|(k, val)| yaml_entry(&yaml_key(k), val, pad))
            .collect(),
        Value::Array(items) => items.iter().flat_map(|i| yaml_item(i, pad)).collect(),
        other => vec![format!("{pad}{}", yaml_scalar(other))],
    }
}

fn yaml_entry(key: &str, v: &Value, pad: &str) -> Vec<String> {
    let nested = |v: &Value| {
        let mut out = vec![format!("{pad}{key}:")];
        out.extend(yaml_lines(v, &format!("{pad}  ")));
        out
    };
    match v {
        Value::Object(m) if !m.is_empty() => nested(v),
        Value::Array(a) if !a.is_empty() => nested(v),
        Value::Object(_) => vec![format!("{pad}{key}: {{}}")],
        Value::Array(_) => vec![format!("{pad}{key}: []")],
        other => vec![format!("{pad}{key}: {}", yaml_scalar(other))],
    }
}

fn yaml_item(v: &Value, pad: &str) -> Vec<String> {
    let inner = format!("{pad}  ");
    let lines = match v {
        Value::Object(m) if !m.is_empty() => yaml_lines(v, &inner),
        Value::Array(a) if !a.is_empty() => yaml_lines(v, &inner),
        other => vec![format!("{inner}{}", yaml_scalar(other))],
    };
    lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                format!("{pad}- {}", &l[inner.len()..])
            } else {
                l
            }
        })
        .collect()
}

fn yaml(v: &Value) -> String {
    yaml_lines(v, "").into_iter().map(|l| l + "\n").collect()
}

fn csv_cell(v: &Value) -> String {
    let raw = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|i| match i {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join("; "),
        other => other.to_string(),
    };
    // Text from third parties must not run as a formula when the file is opened.
    let is_text = matches!(v, Value::String(_) | Value::Array(_));
    let raw = if is_text && raw.starts_with(FORMULA_START) {
        format!("'{raw}")
    } else {
        raw
    };
    if raw.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw
    }
}

fn csv(v: &Value) -> String {
    let rows: Vec<Vec<(String, Value)>> = match v {
        Value::Array(items) => items.iter().map(csv_row).collect(),
        other => vec![csv_row(other)],
    };
    let mut header: Vec<String> = Vec::new();
    for (k, _) in rows.iter().flatten() {
        if !header.contains(k) {
            header.push(k.clone());
        }
    }
    let line = |cells: Vec<String>| cells.join(",") + "\r\n";
    let head = line(
        header
            .iter()
            .map(|h| csv_cell(&Value::String(h.clone())))
            .collect(),
    );
    let body = rows.iter().map(|r| {
        line(
            header
                .iter()
                .map(|h| {
                    r.iter()
                        .find(|(k, _)| k == h)
                        .map(|(_, v)| csv_cell(v))
                        .unwrap_or_default()
                })
                .collect(),
        )
    });
    std::iter::once(head).chain(body).collect()
}

fn csv_row(v: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    flatten(v, "", &mut out);
    out.into_iter()
        .map(|(k, val)| (if k.is_empty() { "value".into() } else { k }, val))
        .collect()
}

/// The negotiated format and `fields` filter of a request. Handlers end with `out.send(..)`.
#[derive(Debug, Clone)]
pub struct Out {
    pub format: Format,
    pub fields: Option<String>,
}

impl Out {
    pub fn send(&self, v: Value) -> Response {
        respond(&filter_fields(v, self.fields.as_deref()), self.format)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Out {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let (format, fields) = Format::from_parts(parts)?;
        Ok(Out { format, fields })
    }
}

/// Marks a response body as an `ApiError` body so `format_errors` can re-render it.
#[derive(Clone)]
pub struct ErrorBody(pub Value);

/// Renders error bodies in the format the request asked for (json when it asked for none
/// or for an unknown one). Text is one line: `error: <code>: <message>`.
pub async fn format_errors(req: Request, next: Next) -> Response {
    let (parts, body) = req.into_parts();
    let format = Format::from_parts(&parts)
        .map(|(f, _)| f)
        .unwrap_or(Format::Json);
    let res = next.run(Request::from_parts(parts, body)).await;
    let Some(ErrorBody(err)) = res.extensions().get::<ErrorBody>().cloned() else {
        return res;
    };
    if format == Format::Json {
        return res;
    }
    let (ct, text) = match format {
        Format::Text => (
            "text/plain; charset=utf-8",
            format!(
                "error: {}: {}\n",
                scalar_text(&err["error"]["code"], ""),
                scalar_text(&err["error"]["message"], "")
            ),
        ),
        other => render(&err, other),
    };
    let (mut parts, _) = res.into_parts();
    parts
        .headers
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, text.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CURL: Option<&str> = Some("curl/8.7.1");

    #[test]
    fn format_query_beats_accept_beats_agent() {
        let neg = |q, a, ua| Format::negotiate(q, a, ua).unwrap();
        assert_eq!(
            neg(Some("yaml"), Some("application/json"), CURL),
            Format::Yaml
        );
        assert_eq!(neg(None, Some("application/json"), CURL), Format::Json);
        assert_eq!(neg(None, Some("*/*"), CURL), Format::Text);
        assert_eq!(neg(None, None, Some("Wget/1.21.4")), Format::Text);
        assert_eq!(neg(None, None, Some("HTTPie/3.2.2")), Format::Text);
        assert_eq!(neg(None, Some("text/csv"), None), Format::Csv);
        let browser = Some("Mozilla/5.0 (Macintosh) Chrome/158");
        assert_eq!(
            neg(None, Some("text/html,*/*;q=0.8"), browser),
            Format::Json
        );
        assert_eq!(neg(Some("TEXT"), None, None), Format::Text);
    }

    #[test]
    fn unknown_format_is_invalid_input() {
        let err = Format::negotiate(Some("xml"), None, None).unwrap_err();
        assert_eq!(err.code(), "invalid_input");
    }

    #[test]
    fn fields_keep_only_listed_keys() {
        let v = json!({"ip": "1.1.1.1", "asn": "AS13335", "city": null});
        assert_eq!(
            filter_fields(v.clone(), Some("ip, asn")),
            json!({"ip": "1.1.1.1", "asn": "AS13335"})
        );
        assert_eq!(filter_fields(v.clone(), None), v);
        let arr = json!([{"ip": "a", "country": "AU"}, {"ip": "b", "country": "US"}]);
        assert_eq!(
            filter_fields(arr, Some("ip")),
            json!([{"ip": "a"}, {"ip": "b"}])
        );
    }

    #[test]
    fn text_flattens_and_says_not_available() {
        let v = json!({"ip": "1.1.1.1", "privacy": {"vpn": false}, "lat": null, "A": ["x", "y"], "note": "a\nb"});
        let (ct, body) = render(&v, Format::Text);
        assert!(ct.starts_with("text/plain"));
        assert_eq!(
            body,
            "ip: 1.1.1.1\nprivacy.vpn: false\nlat: not available\nA: x, y\nnote: a b\n"
        );
        assert_eq!(render(&json!("1.1.1.1"), Format::Text).1, "1.1.1.1\n");
    }

    #[test]
    fn csv_quotes_commas_quotes_and_newlines() {
        let v =
            json!({"org": "Google, LLC", "say": "say \"hi\"", "multi": "a\nb", "n": 1, "z": null});
        let (ct, body) = render(&v, Format::Csv);
        assert!(ct.starts_with("text/csv"));
        assert_eq!(
            body,
            "org,say,multi,n,z\r\n\"Google, LLC\",\"say \"\"hi\"\"\",\"a\nb\",1,\r\n"
        );
    }

    #[test]
    fn array_of_objects_renders_one_row_each() {
        let v = json!([{"ip": "1.1.1.1", "country": "AU"}, {"ip": "8.8.8.8", "country": "US", "error": "x"}]);
        assert_eq!(
            render(&v, Format::Csv).1,
            "ip,country,error\r\n1.1.1.1,AU,\r\n8.8.8.8,US,x\r\n"
        );
        assert_eq!(
            render(&v, Format::Text).1,
            "ip: 1.1.1.1\ncountry: AU\n\nip: 8.8.8.8\ncountry: US\nerror: x\n"
        );
    }

    #[test]
    fn yaml_quotes_every_string() {
        let v = json!({"name": "a: b # c", "n": 2, "ok": true, "none": null, "list": ["x"], "empty": [], "sub": {"k": "v"}});
        let (ct, body) = render(&v, Format::Yaml);
        assert_eq!(ct, "application/yaml");
        assert_eq!(
            body,
            "name: \"a: b # c\"\nn: 2\nok: true\nnone: null\nlist:\n  - \"x\"\nempty: []\nsub:\n  k: \"v\"\n"
        );
        let arr = json!([{"ip": "1.1.1.1", "country": "AU"}]);
        assert_eq!(
            render(&arr, Format::Yaml).1,
            "- ip: \"1.1.1.1\"\n  country: \"AU\"\n"
        );
    }

    #[test]
    fn json_is_pretty_with_trailing_newline() {
        let (ct, body) = render(&json!({"a": 1}), Format::Json);
        assert_eq!(ct, "application/json");
        assert_eq!(body, "{\n  \"a\": 1\n}\n");
    }

    #[test]
    fn text_escapes_control_characters() {
        let v = serde_json::json!({"TXT": ["\u{1b}[1A\u{1b}[2KA: 1.2.3.4\tok\u{7f}\u{9b}"]});
        let (_, out) = render(&v, Format::Text);
        assert_eq!(out, "TXT: \\x1b[1A\\x1b[2KA: 1.2.3.4\tok\\x7f\\x9b\n");
    }

    #[test]
    fn yaml_escapes_del_and_c1_controls() {
        let v = serde_json::json!({"a": "x\u{7f}\u{85}y\u{1b}"});
        let (_, out) = render(&v, Format::Yaml);
        assert_eq!(out, "a: \"x\\x7f\\x85y\\u001b\"\n");
    }

    #[test]
    fn csv_neutralises_formula_cells() {
        let v = serde_json::json!({"a": "=1+1", "b": -0.09, "c": ["@x", "y"], "d": "+cmd", "e": "-x", "f": "ok"});
        let (_, out) = render(&v, Format::Csv);
        assert_eq!(out, "a,b,c,d,e,f\r\n'=1+1,-0.09,'@x; y,'+cmd,'-x,ok\r\n");
    }
}
