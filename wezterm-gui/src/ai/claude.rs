//! Claude API Provider for CX Terminal
//!
//! Implements the AIProvider trait for Anthropic's Claude API.
//! Supports both streaming and non-streaming completions.

use super::provider::{AIError, AIProvider, AIProviderConfig, AIResponse, AIResponseStream};
use super::{ChatMessage, ChatRole};
use std::future::Future;
use std::pin::Pin;

// CX Terminal: Claude API implementation

/// Default hosted model. Override with `CX_CLAUDE_MODEL`.
/// Keep in sync with `DEFAULT_CLAUDE_MODEL` in `wezterm/src/cli/ai_http.rs`.
pub const DEFAULT_CLAUDE_MODEL: &str = "claude-sonnet-5-6";

/// Thinking tokens count against the limit, so a small value can end a reply before
/// any text is produced. The shared default (2048) suits local models only.
const MIN_MAX_TOKENS: u32 = 16_000;

/// Model for the Claude provider: `CX_CLAUDE_MODEL`, or the default.
pub fn claude_model() -> String {
    std::env::var("CX_CLAUDE_MODEL")
        .ok()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| DEFAULT_CLAUDE_MODEL.to_string())
}

/// Claude API Provider
pub struct ClaudeProvider {
    config: AIProviderConfig,
    client: reqwest::Client,
}

impl ClaudeProvider {
    /// Create a new Claude provider
    pub fn new(config: AIProviderConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .expect("Failed to create HTTP client");

        Self { config, client }
    }

    /// Build the request body for Claude API
    fn build_request_body(
        &self,
        messages: &[ChatMessage],
        system_prompt: Option<&str>,
        stream: bool,
    ) -> serde_json::Value {
        let api_messages: Vec<serde_json::Value> = messages
            .iter()
            .filter(|m| m.role != ChatRole::System)
            .map(|m| {
                serde_json::json!({
                    "role": match m.role {
                        ChatRole::User => "user",
                        ChatRole::Assistant => "assistant",
                        ChatRole::System => "user", // Filtered above
                    },
                    "content": m.content
                })
            })
            .collect();

        // `temperature` is left out: current models reject sampling parameters.
        let mut body = serde_json::json!({
            "model": self.config.model,
            "max_tokens": self.config.max_tokens.max(MIN_MAX_TOKENS),
            "messages": api_messages,
            "stream": stream,
        });

        if let Some(sys) = system_prompt {
            body["system"] = serde_json::Value::String(sys.to_string());
        }

        body
    }

    /// Parse a non-streaming response
    fn parse_response(&self, json: serde_json::Value) -> Result<AIResponse, AIError> {
        // Claude API response format:
        // {
        //   "content": [{ "type": "text", "text": "..." }],
        //   "stop_reason": "end_turn",
        //   "usage": { "input_tokens": N, "output_tokens": M }
        // }

        let finish_reason = json["stop_reason"].as_str().map(String::from);

        // A reply can open with thinking blocks, so collect text wherever it appears.
        let content: String = json["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect();
        check_reply(&content, finish_reason.as_deref())?;

        let tokens_used = json["usage"]["output_tokens"].as_u64().map(|n| n as u32);

        Ok(AIResponse {
            content,
            finish_reason,
            tokens_used,
        })
    }

    /// Parse error response
    fn parse_error(&self, status: u16, json: serde_json::Value) -> AIError {
        let error_msg = json["error"]["message"]
            .as_str()
            .or_else(|| json["error"]["type"].as_str())
            .unwrap_or("Unknown error")
            .to_string();

        match status {
            401 => AIError::AuthError,
            429 => AIError::RateLimited,
            400 if error_msg.contains("context") || error_msg.contains("tokens") => {
                AIError::ContextTooLong
            }
            404 => AIError::ModelNotFound,
            _ => AIError::ApiError(error_msg),
        }
    }
}

impl AIProvider for ClaudeProvider {
    fn chat_completion(
        &self,
        messages: Vec<ChatMessage>,
        system_prompt: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<AIResponse, AIError>> + Send + '_>> {
        let system = system_prompt;

        Box::pin(async move {
            let api_key = self.config.api_key.as_ref().ok_or(AIError::NotConfigured)?;

            let body = self.build_request_body(&messages, system.as_deref(), false);

            let response = self
                .client
                .post(&self.config.endpoint)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| AIError::NetworkError(e.to_string()))?;

            let status = response.status().as_u16();

            let json: serde_json::Value = response
                .json()
                .await
                .map_err(|e| AIError::InvalidResponse(e.to_string()))?;

            if status >= 400 {
                return Err(self.parse_error(status, json));
            }

            self.parse_response(json)
        })
    }

    fn chat_completion_stream(
        &self,
        messages: Vec<ChatMessage>,
        system_prompt: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<AIResponseStream, AIError>> + Send + '_>> {
        let system = system_prompt;

        Box::pin(async move {
            let api_key = self.config.api_key.as_ref().ok_or(AIError::NotConfigured)?;

            let body = self.build_request_body(&messages, system.as_deref(), true);

            let response = self
                .client
                .post(&self.config.endpoint)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| AIError::NetworkError(e.to_string()))?;

            let status = response.status().as_u16();

            if status >= 400 {
                let json: serde_json::Value = response
                    .json()
                    .await
                    .map_err(|e| AIError::InvalidResponse(e.to_string()))?;
                return Err(self.parse_error(status, json));
            }

            // Parse SSE stream
            // Claude sends: data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"..."}}
            let text = response
                .text()
                .await
                .map_err(|e| AIError::NetworkError(e.to_string()))?;

            let chunks = parse_sse_stream(&text)?;
            Ok(AIResponseStream::new(chunks))
        })
    }

    fn is_available(&self) -> bool {
        self.config.api_key.is_some() && !self.config.endpoint.is_empty()
    }

    fn name(&self) -> &str {
        "Claude"
    }
}

/// Turn a declined or empty reply into an error, so the panel never shows a blank answer.
fn check_reply(text: &str, stop_reason: Option<&str>) -> Result<(), AIError> {
    if stop_reason == Some("refusal") {
        return Err(AIError::ApiError(
            "Claude declined to answer this request".to_string(),
        ));
    }
    if text.trim().is_empty() {
        return Err(AIError::InvalidResponse(format!(
            "the reply had no text (stop reason: {})",
            stop_reason.unwrap_or("unknown")
        )));
    }
    Ok(())
}

/// Parse Server-Sent Events stream from Claude
fn parse_sse_stream(data: &str) -> Result<Vec<String>, AIError> {
    let mut chunks = Vec::new();
    let mut stop_reason = None;

    for line in data.lines() {
        let Some(json_str) = line.strip_prefix("data:") else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(json_str.trim_start()) else {
            continue;
        };
        match json["type"].as_str() {
            Some("content_block_delta") => {
                if let Some(text) = json["delta"]["text"].as_str() {
                    chunks.push(text.to_string());
                }
            }
            Some("message_delta") => {
                if let Some(reason) = json["delta"]["stop_reason"].as_str() {
                    stop_reason = Some(reason.to_string());
                }
            }
            // Errors can arrive after the 200 response has started.
            Some("error") => {
                return Err(AIError::ApiError(
                    json["error"]["message"]
                        .as_str()
                        .unwrap_or("Unknown error")
                        .to_string(),
                ));
            }
            _ => {}
        }
    }

    check_reply(&chunks.concat(), stop_reason.as_deref())?;
    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AIProviderType;

    #[test]
    fn test_build_request_body() {
        let config = AIProviderConfig {
            provider_type: AIProviderType::Claude,
            endpoint: "https://api.anthropic.com/v1/messages".to_string(),
            api_key: Some("test-key".to_string()),
            model: DEFAULT_CLAUDE_MODEL.to_string(),
            max_tokens: 1024,
            temperature: 0.7,
        };

        let provider = ClaudeProvider::new(config);

        let messages = vec![ChatMessage::user("Hello")];

        let body = provider.build_request_body(&messages, Some("Be helpful"), false);

        assert_eq!(body["model"], DEFAULT_CLAUDE_MODEL);
        assert_eq!(body["max_tokens"], MIN_MAX_TOKENS);
        assert!(body.get("temperature").is_none());
        assert_eq!(body["system"], "Be helpful");
        assert_eq!(body["stream"], false);
        assert!(body["messages"].is_array());
    }

    #[test]
    fn test_parse_response() {
        let config = AIProviderConfig {
            provider_type: AIProviderType::Claude,
            endpoint: "test".to_string(),
            api_key: Some("test".to_string()),
            model: "test".to_string(),
            max_tokens: 1024,
            temperature: 0.7,
        };

        let provider = ClaudeProvider::new(config);

        let json = serde_json::json!({
            "content": [
                { "type": "thinking", "thinking": "" },
                { "type": "text", "text": "Hello there!" }
            ],
            "stop_reason": "end_turn",
            "usage": { "input_tokens": 10, "output_tokens": 5 }
        });

        let response = provider.parse_response(json).unwrap();
        assert_eq!(response.content, "Hello there!");
        assert_eq!(response.finish_reason, Some("end_turn".to_string()));
        assert_eq!(response.tokens_used, Some(5));
    }

    #[test]
    fn test_is_available() {
        let mut config = AIProviderConfig {
            provider_type: AIProviderType::Claude,
            endpoint: "https://api.anthropic.com/v1/messages".to_string(),
            api_key: None,
            model: "test".to_string(),
            max_tokens: 1024,
            temperature: 0.7,
        };

        let provider = ClaudeProvider::new(config.clone());
        assert!(!provider.is_available());

        config.api_key = Some("test-key".to_string());
        let provider = ClaudeProvider::new(config);
        assert!(provider.is_available());
    }

    #[test]
    fn test_parse_sse_stream() {
        let data = r#"event: message_start
data: {"type":"message_start"}

event: content_block_delta
data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"Hello"}}

event: content_block_delta
data: {"type":"content_block_delta","delta":{"type":"text_delta","text":" world"}}

event: message_stop
data: {"type":"message_stop"}
"#;

        let chunks = parse_sse_stream(data).unwrap();
        assert_eq!(chunks, vec!["Hello", " world"]);
    }

    #[test]
    fn stream_failures_are_reported() {
        let refused = r#"data: {"type":"message_delta","delta":{"stop_reason":"refusal"}}"#;
        assert!(parse_sse_stream(refused).is_err());

        let failed = r#"data: {"type":"error","error":{"message":"Overloaded"}}"#;
        assert!(parse_sse_stream(failed)
            .unwrap_err()
            .to_string()
            .contains("Overloaded"));

        assert!(parse_sse_stream("").is_err());
    }
}
