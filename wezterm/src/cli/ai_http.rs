/*
Copyright (c) 2026 AI Venture Holdings LLC
Licensed under the Business Source License 1.1
You may not use this file except in compliance with the License.
*/
//! CX Terminal: HTTP calls to the hosted and Ollama backends used by `cx ask`.
//!
//! Requests go through `reqwest`, never a `curl` child process: command-line
//! arguments are visible to every local user in the process list, and the API key
//! was one of them. Every failure carries a reason the user can act on.

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::time::Duration;

pub const CLAUDE_API_BASE: &str = "https://api.anthropic.com";

/// Default hosted model. Override with `CX_CLAUDE_MODEL`.
/// Keep in sync with `DEFAULT_CLAUDE_MODEL` in `wezterm-gui/src/ai/claude.rs`.
pub const DEFAULT_CLAUDE_MODEL: &str = "claude-sonnet-5-6";

/// Thinking tokens count against this limit, so a small value can end a reply
/// before any text is produced.
const CLAUDE_MAX_TOKENS: u32 = 16_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Local models can take minutes to load and answer on a CPU.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

pub fn claude_model() -> String {
    std::env::var("CX_CLAUDE_MODEL")
        .ok()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| DEFAULT_CLAUDE_MODEL.to_string())
}

/// Ask Claude one question and return the reply text.
pub fn ask_claude(
    base: &str,
    api_key: &str,
    model: &str,
    system: &str,
    question: &str,
) -> Result<String> {
    let mut key = reqwest::header::HeaderValue::from_str(api_key.trim())
        .map_err(|_| anyhow!("ANTHROPIC_API_KEY contains characters that are not allowed"))?;
    key.set_sensitive(true);

    let body = json!({
        "model": model,
        "max_tokens": CLAUDE_MAX_TOKENS,
        "system": system,
        "messages": [{"role": "user", "content": question}],
    });
    let url = format!("{}/v1/messages", base.trim_end_matches('/'));
    let (status, reply) = post_json(&url, &body, |request| {
        request
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
    })?;
    claude_reply_text(status, &reply, model)
}

fn claude_reply_text(status: u16, reply: &Value, model: &str) -> Result<String> {
    if status >= 400 {
        let detail = reply["error"]["message"].as_str().unwrap_or("no details");
        match status {
            401 | 403 => bail!("the API key was rejected ({}): {}", status, detail),
            404 => bail!(
                "model '{}' is not available: {}. Set CX_CLAUDE_MODEL to choose another",
                model,
                detail
            ),
            429 => bail!("rate limited, try again shortly: {}", detail),
            _ => bail!("HTTP {}: {}", status, detail),
        }
    }

    let stop_reason = reply["stop_reason"].as_str();
    if stop_reason == Some("refusal") {
        bail!("Claude declined to answer this request");
    }

    // A reply can open with thinking blocks, so collect text wherever it appears.
    let text: String = reply["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    if text.trim().is_empty() {
        bail!(
            "the reply had no text (stop reason: {})",
            stop_reason.unwrap_or("unknown")
        );
    }
    Ok(text)
}

/// Ask an Ollama server one question and return the reply text.
pub fn ask_ollama(host: &str, model: &str, prompt: &str) -> Result<String> {
    let body = json!({ "model": model, "prompt": prompt, "stream": false });
    let url = format!("{}/api/generate", host.trim_end_matches('/'));
    let (status, reply) = post_json(&url, &body, |request| request)?;

    if status >= 400 {
        bail!(
            "HTTP {}: {}",
            status,
            reply["error"].as_str().unwrap_or("no details")
        );
    }
    match reply["response"].as_str() {
        Some(text) if !text.trim().is_empty() => Ok(text.to_string()),
        _ => bail!("the reply had no text"),
    }
}

/// POST `body` and return the HTTP status with the decoded JSON.
fn post_json(
    url: &str,
    body: &Value,
    prepare: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
) -> Result<(u16, Value)> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            // The question goes only to the host the user configured or agreed to.
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        // `without_url`: a configured host may carry credentials.
        let response = prepare(client.post(url).json(body))
            .send()
            .await
            .map_err(|e| describe(e.without_url()))?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            // Not followed, and its body is not an answer.
            bail!(
                "HTTP {}: the server answered with a redirect, which cx does not follow",
                status
            );
        }
        let text = response
            .text()
            .await
            .map_err(|e| describe(e.without_url()))?;
        match serde_json::from_str(&text) {
            Ok(value) => Ok((status, value)),
            Err(_) if status >= 400 => Ok((status, Value::Null)),
            Err(e) => Err(anyhow!("the reply was not valid JSON: {}", e)),
        }
    })
}

fn describe(error: reqwest::Error) -> anyhow::Error {
    if error.is_timeout() {
        anyhow!("timed out")
    } else if error.is_connect() {
        anyhow!("could not connect")
    } else {
        anyhow!("{}", error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Serve one canned HTTP response; the handle yields the raw request.
    fn serve_once(status: &'static str, body: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = stream.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&request);
                if let Some((head, sent)) = text.split_once("\r\n\r\n") {
                    let expected = head
                        .lines()
                        .filter_map(|l| l.split_once(':'))
                        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                        .map_or(0, |(_, v)| v.trim().parse::<usize>().unwrap());
                    if sent.len() >= expected {
                        break;
                    }
                }
                assert!(n > 0, "client closed early");
            }
            write!(
                stream,
                "HTTP/1.1 {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                status,
                body.len(),
                body
            )
            .unwrap();
            String::from_utf8(request).unwrap()
        });
        (base, handle)
    }

    #[test]
    fn claude_request_shape_and_text_after_thinking() {
        let (base, server) = serve_once(
            "200 OK",
            r#"{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"df "},{"type":"text","text":"-h"}],"stop_reason":"end_turn"}"#,
        );
        let text = ask_claude(&base, "sk-test\n", "some-model", "sys", "disk?").unwrap();
        assert_eq!(text, "df -h");

        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v1/messages "));
        assert!(request.contains("x-api-key: sk-test\r\n"));
        let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["model"], "some-model");
        assert_eq!(body["system"], "sys");
        assert_eq!(body["messages"][0]["content"], "disk?");
        // Current models reject sampling parameters.
        assert!(body.get("temperature").is_none());
    }

    #[test]
    fn a_redirect_is_an_error_not_an_answer() {
        let (base, server) = serve_once("307 Temporary Redirect", r#"{"response":"hi"}"#);
        let error = ask_ollama(&base, "m", "q").unwrap_err().to_string();
        assert!(
            error.contains("HTTP 307") && error.contains("redirect"),
            "{}",
            error
        );
        server.join().unwrap();
    }

    #[test]
    fn claude_errors_name_the_cause() {
        let cases = [
            (
                "401 Unauthorized",
                r#"{"error":{"message":"invalid x-api-key"}}"#,
                "API key was rejected",
            ),
            (
                "404 Not Found",
                r#"{"error":{"message":"model: old"}}"#,
                "CX_CLAUDE_MODEL",
            ),
            (
                "429 Too Many Requests",
                r#"{"error":{"message":"slow"}}"#,
                "rate limited",
            ),
            ("502 Bad Gateway", "<html>", "HTTP 502"),
            (
                "200 OK",
                r#"{"content":[],"stop_reason":"refusal"}"#,
                "declined",
            ),
            (
                "200 OK",
                r#"{"content":[],"stop_reason":"max_tokens"}"#,
                "max_tokens",
            ),
        ];
        for (status, body, expected) in cases {
            let (base, server) = serve_once(status, body);
            let error = ask_claude(&base, "sk-secret", "m", "s", "q")
                .unwrap_err()
                .to_string();
            assert!(error.contains(expected), "{}: {}", status, error);
            assert!(!error.contains("sk-secret"));
            server.join().unwrap();
        }
    }

    #[test]
    fn ollama_reply_and_errors() {
        let (base, server) = serve_once("200 OK", r#"{"response":"ls -la"}"#);
        // A trailing slash on OLLAMA_HOST must not produce `//api`.
        assert_eq!(
            ask_ollama(&format!("{}/", base), "llama3", "q").unwrap(),
            "ls -la"
        );
        assert!(server.join().unwrap().starts_with("POST /api/generate "));

        let (base, server) = serve_once("404 Not Found", r#"{"error":"model not found"}"#);
        let error = ask_ollama(&base, "llama3", "q").unwrap_err().to_string();
        assert!(error.contains("model not found"), "{}", error);
        server.join().unwrap();

        let error = ask_ollama("http://user:pw@127.0.0.1:1", "llama3", "q")
            .unwrap_err()
            .to_string();
        assert!(!error.contains("pw"), "{}", error);
    }
}
