use std::time::Duration;

use pulse_protocol::{
    OllamaChatRequest, OllamaModel, OllamaModelList, OpenAiChatChunk, OpenAiChatRequest,
    OpenAiModel, OpenAiModelList, OpenAiStreamFrame, ProviderDescriptor, ProviderProtocol,
};
use reqwest::{Response, StatusCode};
use thiserror::Error;
use url::Url;

#[derive(Debug, Clone)]
pub struct ProviderRegistry {
    providers: Vec<ProviderDescriptor>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self {
            providers: built_in_providers(),
        }
    }
}

impl ProviderRegistry {
    #[must_use]
    pub fn all(&self) -> &[ProviderDescriptor] {
        &self.providers
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ProviderDescriptor> {
        self.providers.iter().find(|provider| provider.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenAiSseParseError {
    InvalidUtf8,
    InvalidJson(String),
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("invalid provider base URL: {0}")]
    InvalidBaseUrl(#[from] url::ParseError),
    #[error("provider request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("provider returned HTTP {status}: {message}")]
    Http { status: StatusCode, message: String },
}

#[derive(Debug, Clone)]
pub struct OpenAiCompatibleClient {
    client: reqwest::Client,
    base_url: Url,
    api_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OllamaClient {
    client: reqwest::Client,
    base_url: Url,
}

impl OpenAiCompatibleClient {
    /// Builds a client for an OpenAI-compatible endpoint.
    ///
    /// # Errors
    ///
    /// Returns an error if `base_url` is invalid or the HTTP client cannot be built.
    pub fn new(base_url: &str, api_key: Option<String>) -> Result<Self, ProviderError> {
        let base_url = normalize_base_url(base_url)?;
        let client = provider_http_client()?;
        Ok(Self {
            client,
            base_url,
            api_key,
        })
    }

    /// Discovers models from the OpenAI-compatible `/models` endpoint.
    ///
    /// # Errors
    ///
    /// Returns an error for transport failures, non-success status codes, or an
    /// invalid response body.
    pub async fn discover_models(&self) -> Result<Vec<OpenAiModel>, ProviderError> {
        let response = self
            .authorize(self.client.get(self.endpoint("models")?))
            .send()
            .await?;
        let response = require_success(response).await?;
        Ok(response.json::<OpenAiModelList>().await?.data)
    }

    /// Starts an OpenAI-compatible streaming chat request.
    ///
    /// The returned response body is an SSE byte stream and must be consumed
    /// incrementally by the caller.
    ///
    /// # Errors
    ///
    /// Returns an error for URL construction, transport failures, or a
    /// non-success provider response.
    pub async fn stream_chat(
        &self,
        request: &OpenAiChatRequest,
    ) -> Result<Response, ProviderError> {
        let response = self
            .authorize(self.client.post(self.endpoint("chat/completions")?))
            .json(request)
            .send()
            .await?;
        require_success(response).await
    }

    fn endpoint(&self, relative: &str) -> Result<Url, ProviderError> {
        Ok(self.base_url.join(relative)?)
    }

    fn authorize(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(api_key) => request.bearer_auth(api_key),
            None => request,
        }
    }
}

impl OllamaClient {
    /// Builds an Ollama Native client.
    ///
    /// # Errors
    ///
    /// Returns an error if `base_url` is invalid or the HTTP client cannot be built.
    pub fn new(base_url: &str) -> Result<Self, ProviderError> {
        Ok(Self {
            client: provider_http_client()?,
            base_url: normalize_base_url(base_url)?,
        })
    }

    /// Discovers locally available Ollama models.
    ///
    /// # Errors
    ///
    /// Returns an error for transport failures, non-success status codes or an
    /// invalid response body.
    pub async fn discover_models(&self) -> Result<Vec<OllamaModel>, ProviderError> {
        let response = self.client.get(self.endpoint("api/tags")?).send().await?;
        let response = require_success(response).await?;
        Ok(response.json::<OllamaModelList>().await?.models)
    }

    /// Starts an Ollama Native streaming chat request.
    ///
    /// The returned body contains newline-delimited JSON objects.
    ///
    /// # Errors
    ///
    /// Returns an error for URL construction, transport failures or a
    /// non-success provider response.
    pub async fn stream_chat(
        &self,
        request: &OllamaChatRequest,
    ) -> Result<Response, ProviderError> {
        let response = self
            .client
            .post(self.endpoint("api/chat")?)
            .json(request)
            .send()
            .await?;
        require_success(response).await
    }

    fn endpoint(&self, relative: &str) -> Result<Url, ProviderError> {
        Ok(self.base_url.join(relative)?)
    }
}

fn provider_http_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_mins(2))
        .build()
}

fn normalize_base_url(base_url: &str) -> Result<Url, url::ParseError> {
    let normalized = if base_url.ends_with('/') {
        base_url.to_owned()
    } else {
        format!("{base_url}/")
    };
    Url::parse(&normalized)
}

async fn require_success(response: Response) -> Result<Response, ProviderError> {
    if response.status().is_success() {
        return Ok(response);
    }

    let status = response.status();
    let message = response
        .text()
        .await
        .unwrap_or_else(|_| "provider response body unavailable".into());
    let message: String = message.chars().take(512).collect();
    Err(ProviderError::Http { status, message })
}

/// Parses a single server-sent event payload emitted by an OpenAI-compatible
/// streaming chat endpoint.
///
/// # Errors
///
/// Returns an error when the input is not valid UTF-8 or when a `data:` payload
/// is present but does not contain valid OpenAI-compatible JSON.
pub fn parse_openai_sse_event(
    bytes: &[u8],
) -> Result<Option<OpenAiStreamFrame>, OpenAiSseParseError> {
    let text = std::str::from_utf8(bytes).map_err(|_| OpenAiSseParseError::InvalidUtf8)?;
    let payload = text
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(str::trim)
        .find(|line| !line.is_empty());

    let Some(payload) = payload else {
        return Ok(None);
    };

    if payload == "[DONE]" {
        return Ok(Some(OpenAiStreamFrame::Done));
    }

    let chunk = serde_json::from_str::<OpenAiChatChunk>(payload)
        .map_err(|error| OpenAiSseParseError::InvalidJson(error.to_string()))?;
    Ok(Some(OpenAiStreamFrame::Chunk(chunk)))
}

fn built_in_providers() -> Vec<ProviderDescriptor> {
    vec![
        provider(
            "openai",
            "OpenAI-compatible",
            ProviderProtocol::OpenAiCompatible,
            "https://api.openai.com/v1",
            false,
        ),
        provider(
            "anthropic",
            "Anthropic",
            ProviderProtocol::AnthropicMessages,
            "https://api.anthropic.com/v1",
            false,
        ),
        provider(
            "gemini",
            "Google Gemini",
            ProviderProtocol::GeminiGenerateContent,
            "https://generativelanguage.googleapis.com/v1beta",
            false,
        ),
        provider(
            "dashscope",
            "DashScope / Qwen",
            ProviderProtocol::DashScopeGeneration,
            "https://dashscope.aliyuncs.com/api/v1",
            false,
        ),
        provider(
            "ollama",
            "Ollama",
            ProviderProtocol::OllamaNative,
            "http://127.0.0.1:11434",
            true,
        ),
        provider(
            "lmstudio",
            "LM Studio",
            ProviderProtocol::OpenAiCompatible,
            "http://127.0.0.1:1234/v1",
            true,
        ),
    ]
}

fn provider(
    id: &str,
    display_name: &str,
    protocol: ProviderProtocol,
    default_base_url: &str,
    local: bool,
) -> ProviderDescriptor {
    ProviderDescriptor {
        id: id.into(),
        display_name: display_name.into(),
        protocol,
        default_base_url: default_base_url.into(),
        local,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use pulse_protocol::{OpenAiStreamChoice, OpenAiStreamDelta};

    #[test]
    fn built_in_provider_ids_are_unique() {
        let registry = ProviderRegistry::default();
        let ids: HashSet<_> = registry.all().iter().map(|provider| &provider.id).collect();
        assert_eq!(ids.len(), registry.all().len());
    }

    #[test]
    fn local_providers_use_loopback_defaults() {
        let registry = ProviderRegistry::default();

        for provider in registry.all().iter().filter(|provider| provider.local) {
            assert!(provider.default_base_url.contains("127.0.0.1"));
        }
    }

    #[test]
    fn required_first_batch_providers_are_registered() {
        let registry = ProviderRegistry::default();

        for id in [
            "openai",
            "anthropic",
            "gemini",
            "dashscope",
            "ollama",
            "lmstudio",
        ] {
            assert!(registry.get(id).is_some(), "missing provider {id}");
        }
    }

    #[test]
    fn parses_openai_stream_chunk_events() {
        let frame = parse_openai_sse_event(
            br#"data: {"id":"chatcmpl-1","model":"gpt-5","choices":[{"delta":{"role":"assistant","content":"Hel"},"finish_reason":null}]}

"#,
        )
        .expect("event should parse");

        assert_eq!(
            frame,
            Some(OpenAiStreamFrame::Chunk(OpenAiChatChunk {
                id: Some("chatcmpl-1".into()),
                model: Some("gpt-5".into()),
                choices: vec![OpenAiStreamChoice {
                    delta: OpenAiStreamDelta {
                        content: Some("Hel".into()),
                        role: Some("assistant".into()),
                    },
                    finish_reason: None,
                }],
            }))
        );
    }

    #[test]
    fn parses_openai_done_events() {
        let frame = parse_openai_sse_event(b"data: [DONE]\n\n").expect("done should parse");
        assert_eq!(frame, Some(OpenAiStreamFrame::Done));
    }

    #[test]
    fn normalizes_base_urls_for_endpoint_joining() {
        let client = OpenAiCompatibleClient::new("http://127.0.0.1:1234/v1", None)
            .expect("client should build");
        assert_eq!(
            client
                .endpoint("models")
                .expect("endpoint should join")
                .as_str(),
            "http://127.0.0.1:1234/v1/models"
        );
    }

    #[test]
    fn builds_ollama_native_endpoints() {
        let client =
            OllamaClient::new("http://127.0.0.1:11434").expect("Ollama client should build");
        assert_eq!(
            client
                .endpoint("api/tags")
                .expect("endpoint should join")
                .as_str(),
            "http://127.0.0.1:11434/api/tags"
        );
        assert_eq!(
            client
                .endpoint("api/chat")
                .expect("endpoint should join")
                .as_str(),
            "http://127.0.0.1:11434/api/chat"
        );
    }
}
