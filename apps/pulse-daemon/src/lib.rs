use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path as RoutePath, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use bytes::Bytes;
use futures_util::TryStreamExt;
use pulse_credentials::{CredentialError, CredentialStore, SystemCredentialStore};
use pulse_protocol::{
    API_VERSION, ApiErrorBody, CompanionRecord, ConversationSummary, CreateConversationRequest,
    CreateMemoryRequest, CreateMessageRequest, CreateProviderConfigRequest, CredentialStatus,
    DeleteResult, HealthResponse, ImportCompanionRequest, ImportLocalModelRequest,
    LocalModelRecord, MemoryLevel, MemoryRecord, MessageRecord, OllamaChatChunk, OllamaChatRequest,
    OpenAiChatChunk, OpenAiChatRequest, OpenAiModel, OpenAiStreamChoice, OpenAiStreamDelta,
    ProviderConfigRecord, ProviderDescriptor, ProviderProtocol, RendererEvent,
    SetProviderCredentialRequest, StreamChatRequest, UpdateMemoryRequest,
};
use pulse_providers::{OllamaClient, OpenAiCompatibleClient, ProviderError, ProviderRegistry};
use pulse_renderer::inspect_vrm_glb;
use pulse_storage::{Database, StorageError};
use serde::Deserialize;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_util::io::StreamReader;

#[derive(Clone)]
struct AppState {
    providers: ProviderRegistry,
    database: Arc<Mutex<Database>>,
    credentials: Arc<dyn CredentialStore>,
}

#[derive(Debug, Error)]
enum ApiError {
    #[error("invalid request: {0}")]
    Validation(String),
    #[error("storage operation failed")]
    Storage(#[from] StorageError),
    #[error("runtime state is unavailable")]
    StateUnavailable,
    #[error("resource was not found")]
    NotFound,
    #[error("provider protocol is not supported by this endpoint")]
    UnsupportedProvider,
    #[error("provider credentials are not available")]
    CredentialsUnavailable,
    #[error("provider request failed")]
    Provider(#[from] ProviderError),
    #[error("credential operation failed")]
    Credential(#[from] CredentialError),
    #[error("system clock is before the Unix epoch")]
    InvalidSystemClock,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Validation(message) => (StatusCode::BAD_REQUEST, "invalid_request", message),
            Self::Storage(error) => {
                tracing::error!(%error, "storage operation failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "storage_error",
                    "The local database operation failed.".into(),
                )
            }
            Self::StateUnavailable => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "state_unavailable",
                "The runtime state is temporarily unavailable.".into(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "The requested resource was not found.".into(),
            ),
            Self::UnsupportedProvider => (
                StatusCode::BAD_REQUEST,
                "unsupported_provider",
                "This provider protocol is not supported by the requested operation.".into(),
            ),
            Self::CredentialsUnavailable => (
                StatusCode::PRECONDITION_FAILED,
                "credentials_unavailable",
                "Provider credentials must be configured in the operating system credential store."
                    .into(),
            ),
            Self::Provider(error) => {
                tracing::warn!(%error, "provider request failed");
                (
                    StatusCode::BAD_GATEWAY,
                    "provider_error",
                    "The provider request failed.".into(),
                )
            }
            Self::Credential(error) => {
                tracing::error!(%error, "credential operation failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "credential_error",
                    "The operating system credential operation failed.".into(),
                )
            }
            Self::InvalidSystemClock => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "invalid_system_clock",
                "The system clock is invalid.".into(),
            ),
        };

        (
            status,
            Json(ApiErrorBody {
                code: code.into(),
                message,
            }),
        )
            .into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

/// Builds the local daemon router and initializes its database.
///
/// # Errors
///
/// Returns an error if the data directory or database schema cannot be initialized.
pub fn build_app(data_dir: &Path) -> Result<Router, StorageError> {
    build_app_with_credentials(data_dir, Arc::new(SystemCredentialStore))
}

fn build_app_with_credentials(
    data_dir: &Path,
    credentials: Arc<dyn CredentialStore>,
) -> Result<Router, StorageError> {
    let state = AppState {
        providers: ProviderRegistry::default(),
        database: Arc::new(Mutex::new(Database::open(data_dir)?)),
        credentials,
    };

    Ok(Router::new()
        .route("/health", get(health))
        .route("/api/v1/providers", get(list_providers))
        .route(
            "/api/v1/provider-configs",
            get(list_provider_configs).post(create_provider_config),
        )
        .route(
            "/api/v1/provider-configs/{provider_config_id}/models",
            get(discover_models),
        )
        .route(
            "/api/v1/provider-configs/{provider_config_id}/credential",
            axum::routing::put(set_provider_credential).delete(delete_provider_credential),
        )
        .route("/api/v1/chat/stream", axum::routing::post(stream_chat))
        .route(
            "/api/v1/renderer/events",
            axum::routing::post(renderer_event),
        )
        .route(
            "/api/v1/local-models",
            get(list_local_models).post(import_local_model),
        )
        .route(
            "/api/v1/companions",
            get(list_companions).post(import_companion),
        )
        .route("/api/v1/memories", get(list_memories).post(create_memory))
        .route(
            "/api/v1/memories/{memory_id}",
            axum::routing::patch(update_memory).delete(delete_memory),
        )
        .route(
            "/api/v1/conversations",
            get(list_conversations).post(create_conversation),
        )
        .route(
            "/api/v1/conversations/{conversation_id}/messages",
            get(list_messages).post(create_message),
        )
        .with_state(state))
}

#[derive(Debug, Deserialize)]
struct MemoryQuery {
    query: Option<String>,
    level: Option<MemoryLevel>,
}

async fn list_memories(
    State(state): State<AppState>,
    Query(query): Query<MemoryQuery>,
) -> ApiResult<Vec<MemoryRecord>> {
    let database = lock_database(&state)?;
    let records = match query.query.as_deref().map(str::trim) {
        Some(search) if !search.is_empty() => database.search_memories(search, query.level)?,
        _ => database.list_memories(query.level)?,
    };
    Ok(Json(records))
}

async fn create_memory(
    State(state): State<AppState>,
    Json(request): Json<CreateMemoryRequest>,
) -> ApiResult<MemoryRecord> {
    validate_memory_content(&request.title, &request.content)?;
    let database = lock_database(&state)?;
    Ok(Json(database.create_memory(&request, now_epoch_ms()?)?))
}

async fn update_memory(
    State(state): State<AppState>,
    RoutePath(memory_id): RoutePath<i64>,
    Json(request): Json<UpdateMemoryRequest>,
) -> ApiResult<MemoryRecord> {
    validate_memory_content(&request.title, &request.content)?;
    let database = lock_database(&state)?;
    Ok(Json(
        database
            .update_memory(memory_id, &request, now_epoch_ms()?)?
            .ok_or(ApiError::NotFound)?,
    ))
}

async fn delete_memory(
    State(state): State<AppState>,
    RoutePath(memory_id): RoutePath<i64>,
) -> ApiResult<DeleteResult> {
    let database = lock_database(&state)?;
    Ok(Json(DeleteResult {
        deleted: database.delete_memory(memory_id)?,
    }))
}

fn validate_memory_content(title: &str, content: &str) -> Result<(), ApiError> {
    if title.trim().is_empty() || content.trim().is_empty() {
        return Err(ApiError::Validation(
            "Memory title and content cannot be empty.".into(),
        ));
    }
    Ok(())
}

async fn set_provider_credential(
    State(state): State<AppState>,
    RoutePath(provider_config_id): RoutePath<i64>,
    Json(request): Json<SetProviderCredentialRequest>,
) -> ApiResult<CredentialStatus> {
    if request.secret.trim().is_empty() {
        return Err(ApiError::Validation("Credential cannot be empty.".into()));
    }
    let reference = credential_reference(provider_config_id);
    state.credentials.set(&reference, &request.secret)?;
    let database = lock_database(&state)?;
    if !database.set_provider_credential_ref(
        provider_config_id,
        Some(&reference),
        now_epoch_ms()?,
    )? {
        drop(database);
        state.credentials.delete(&reference)?;
        return Err(ApiError::NotFound);
    }
    Ok(Json(CredentialStatus { configured: true }))
}

async fn delete_provider_credential(
    State(state): State<AppState>,
    RoutePath(provider_config_id): RoutePath<i64>,
) -> ApiResult<CredentialStatus> {
    let reference = credential_reference(provider_config_id);
    state.credentials.delete(&reference)?;
    let database = lock_database(&state)?;
    if !database.set_provider_credential_ref(provider_config_id, None, now_epoch_ms()?)? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(CredentialStatus { configured: false }))
}

async fn list_local_models(State(state): State<AppState>) -> ApiResult<Vec<LocalModelRecord>> {
    let database = lock_database(&state)?;
    Ok(Json(database.list_local_models()?))
}

async fn import_local_model(
    State(state): State<AppState>,
    Json(request): Json<ImportLocalModelRequest>,
) -> ApiResult<LocalModelRecord> {
    let path = PathBuf::from(&request.path);
    let (label, format) = validate_local_model_path(&path)?;
    let (record, location_ref) = {
        let mut database = lock_database(&state)?;
        database.create_local_model(&label, &format, now_epoch_ms()?)?
    };
    if let Err(error) = state.credentials.set(&location_ref, &request.path) {
        let database = lock_database(&state)?;
        database.delete_local_model(record.id)?;
        return Err(error.into());
    }
    Ok(Json(record))
}

async fn list_companions(State(state): State<AppState>) -> ApiResult<Vec<CompanionRecord>> {
    let database = lock_database(&state)?;
    Ok(Json(database.list_companions()?))
}

async fn import_companion(
    State(state): State<AppState>,
    Json(request): Json<ImportCompanionRequest>,
) -> ApiResult<CompanionRecord> {
    let path = PathBuf::from(&request.path);
    let label = validate_companion_path(&path)?;
    let bytes = std::fs::read(&path)
        .map_err(|_| ApiError::Validation("The selected companion file is unavailable.".into()))?;
    let metadata = inspect_vrm_glb(&bytes).map_err(|_| {
        ApiError::Validation("The selected file is not a supported VRM 1.0 model.".into())
    })?;
    let pending = CompanionRecord {
        id: 0,
        label,
        format: "vrm".into(),
        spec_version: metadata.spec_version,
        authors: metadata.authors,
        generator: metadata.generator,
        commercial_usage: metadata.commercial_usage,
        allow_redistribution: metadata.allow_redistribution,
        modification: metadata.modification,
        created_at_epoch_ms: now_epoch_ms()?,
    };
    let (record, location_ref) = {
        let mut database = lock_database(&state)?;
        database.create_companion(&pending)?
    };
    if let Err(error) = state.credentials.set(&location_ref, &request.path) {
        let database = lock_database(&state)?;
        database.delete_companion(record.id)?;
        return Err(error.into());
    }
    Ok(Json(record))
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        service: "pulse-daemon".into(),
        api_version: API_VERSION.into(),
    })
}

async fn renderer_event(Json(event): Json<RendererEvent>) -> ApiResult<RendererEvent> {
    validate_renderer_event(&event)?;
    Ok(Json(event))
}

fn validate_renderer_event(event: &RendererEvent) -> Result<(), ApiError> {
    match event {
        RendererEvent::SpeechLevel { level, .. }
        | RendererEvent::ExpressionRequested { weight: level, .. }
        | RendererEvent::EmotionChanged {
            intensity: level, ..
        } if !level.is_finite() || !(0.0..=1.0).contains(level) => Err(ApiError::Validation(
            "Renderer intensity values must be finite and between 0 and 1.".into(),
        )),
        RendererEvent::GazeChanged { x, y, .. }
            if !x.is_finite() || !y.is_finite() || x.abs() > 1.0 || y.abs() > 1.0 =>
        {
            Err(ApiError::Validation(
                "Renderer gaze coordinates must be finite and between -1 and 1.".into(),
            ))
        }
        _ => Ok(()),
    }
}

async fn list_providers(State(state): State<AppState>) -> Json<Vec<ProviderDescriptor>> {
    Json(state.providers.all().to_vec())
}

async fn list_provider_configs(
    State(state): State<AppState>,
) -> ApiResult<Vec<ProviderConfigRecord>> {
    let database = lock_database(&state)?;
    Ok(Json(database.list_provider_configs()?))
}

async fn create_provider_config(
    State(state): State<AppState>,
    Json(request): Json<CreateProviderConfigRequest>,
) -> ApiResult<ProviderConfigRecord> {
    validate_provider_config(&request)?;
    let database = lock_database(&state)?;
    Ok(Json(
        database.create_provider_config(&request, now_epoch_ms()?)?,
    ))
}

async fn discover_models(
    State(state): State<AppState>,
    RoutePath(provider_config_id): RoutePath<i64>,
) -> ApiResult<Vec<OpenAiModel>> {
    let config = {
        let database = lock_database(&state)?;
        database
            .get_provider_config(provider_config_id)?
            .ok_or(ApiError::NotFound)?
    };
    let protocol = provider_protocol(&state, &config)?;
    let models = match protocol {
        ProviderProtocol::OpenAiCompatible => {
            openai_client_for_config(&state, &config)?
                .discover_models()
                .await?
        }
        ProviderProtocol::OllamaNative => OllamaClient::new(&config.base_url)?
            .discover_models()
            .await?
            .into_iter()
            .map(|model| OpenAiModel {
                id: model.name,
                owned_by: Some("ollama".into()),
            })
            .collect(),
        _ => return Err(ApiError::UnsupportedProvider),
    };
    Ok(Json(models))
}

async fn stream_chat(
    State(state): State<AppState>,
    Json(request): Json<StreamChatRequest>,
) -> Result<Response, ApiError> {
    if request.model.trim().is_empty() || request.messages.is_empty() {
        return Err(ApiError::Validation(
            "A model and at least one message are required.".into(),
        ));
    }
    let config = {
        let database = lock_database(&state)?;
        database
            .get_provider_config(request.provider_config_id)?
            .ok_or(ApiError::NotFound)?
    };
    let protocol = provider_protocol(&state, &config)?;
    let body = match protocol {
        ProviderProtocol::OpenAiCompatible => {
            let response = openai_client_for_config(&state, &config)?
                .stream_chat(&OpenAiChatRequest {
                    model: request.model,
                    messages: request.messages,
                    stream: true,
                })
                .await?;
            Body::from_stream(response.bytes_stream())
        }
        ProviderProtocol::OllamaNative => {
            let response = OllamaClient::new(&config.base_url)?
                .stream_chat(&OllamaChatRequest {
                    model: request.model,
                    messages: request.messages,
                    stream: true,
                })
                .await?;
            ollama_response_as_sse(response)
        }
        _ => return Err(ApiError::UnsupportedProvider),
    };
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream")
        .header("cache-control", "no-cache")
        .body(body)
        .map_err(|_| ApiError::StateUnavailable)
}

async fn list_conversations(State(state): State<AppState>) -> ApiResult<Vec<ConversationSummary>> {
    let database = lock_database(&state)?;
    Ok(Json(database.list_conversations()?))
}

async fn create_conversation(
    State(state): State<AppState>,
    Json(request): Json<CreateConversationRequest>,
) -> ApiResult<ConversationSummary> {
    if request.title.trim().is_empty() {
        return Err(ApiError::Validation(
            "Conversation title cannot be empty.".into(),
        ));
    }
    let database = lock_database(&state)?;
    Ok(Json(
        database.create_conversation(&request, now_epoch_ms()?)?,
    ))
}

async fn list_messages(
    State(state): State<AppState>,
    RoutePath(conversation_id): RoutePath<i64>,
) -> ApiResult<Vec<MessageRecord>> {
    let database = lock_database(&state)?;
    Ok(Json(database.list_messages(conversation_id)?))
}

async fn create_message(
    State(state): State<AppState>,
    RoutePath(conversation_id): RoutePath<i64>,
    Json(request): Json<CreateMessageRequest>,
) -> ApiResult<MessageRecord> {
    if request.content.trim().is_empty() {
        return Err(ApiError::Validation(
            "Message content cannot be empty.".into(),
        ));
    }
    let mut database = lock_database(&state)?;
    Ok(Json(database.create_message(
        conversation_id,
        &request,
        now_epoch_ms()?,
    )?))
}

fn validate_local_model_path(path: &Path) -> Result<(String, String), ApiError> {
    if !path.is_file() {
        return Err(ApiError::Validation(
            "The selected local model file is unavailable.".into(),
        ));
    }
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| ApiError::Validation("The model file name is invalid.".into()))?;
    let format = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| ApiError::Validation("The model format is missing.".into()))?;
    if !matches!(format.as_str(), "gguf" | "onnx" | "safetensors") {
        return Err(ApiError::Validation(
            "Supported local model formats are GGUF, ONNX and SafeTensors.".into(),
        ));
    }
    Ok((label.into(), format))
}

fn validate_companion_path(path: &Path) -> Result<String, ApiError> {
    if !path.is_file() {
        return Err(ApiError::Validation(
            "The selected companion file is unavailable.".into(),
        ));
    }
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("vrm"))
    {
        return Err(ApiError::Validation(
            "The selected companion must use the VRM file extension.".into(),
        ));
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ApiError::Validation("The companion file name is invalid.".into()))
}

fn validate_provider_config(request: &CreateProviderConfigRequest) -> Result<(), ApiError> {
    if request.provider_id.trim().is_empty() || request.label.trim().is_empty() {
        return Err(ApiError::Validation(
            "Provider ID and label cannot be empty.".into(),
        ));
    }
    let url = url::Url::parse(&request.base_url)
        .map_err(|_| ApiError::Validation("Provider base URL is invalid.".into()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ApiError::Validation(
            "Provider base URL must use HTTP or HTTPS.".into(),
        ));
    }
    Ok(())
}

fn provider_protocol(
    state: &AppState,
    config: &ProviderConfigRecord,
) -> Result<ProviderProtocol, ApiError> {
    let provider = state
        .providers
        .get(&config.provider_id)
        .ok_or(ApiError::UnsupportedProvider)?;
    Ok(provider.protocol)
}

fn openai_client_for_config(
    state: &AppState,
    config: &ProviderConfigRecord,
) -> Result<OpenAiCompatibleClient, ApiError> {
    let api_key = config
        .api_key_ref
        .as_deref()
        .map(|reference| state.credentials.get(reference))
        .transpose()?
        .flatten();
    if config.api_key_ref.is_some() && api_key.is_none() {
        return Err(ApiError::CredentialsUnavailable);
    }
    Ok(OpenAiCompatibleClient::new(&config.base_url, api_key)?)
}

fn credential_reference(provider_config_id: i64) -> String {
    format!("provider-{provider_config_id}")
}

fn ollama_response_as_sse(response: reqwest::Response) -> Body {
    let byte_stream = response.bytes_stream().map_err(io::Error::other);
    let mut lines = BufReader::new(StreamReader::new(byte_stream)).lines();
    let stream = async_stream::stream! {
        loop {
            let line = match lines.next_line().await {
                Ok(Some(line)) => line,
                Ok(None) => break,
                Err(error) => {
                    yield Err::<Bytes, io::Error>(error);
                    break;
                }
            };
            if line.trim().is_empty() {
                continue;
            }
            let frames = match translate_ollama_line(&line) {
                Ok(frames) => frames,
                Err(error) => {
                    yield Err::<Bytes, io::Error>(error);
                    break;
                }
            };
            let done = frames.iter().any(|frame| frame.as_ref() == b"data: [DONE]\n\n");
            for frame in frames {
                yield Ok::<Bytes, io::Error>(frame);
            }
            if done {
                break;
            }
        }
    };
    Body::from_stream(stream)
}

fn translate_ollama_line(line: &str) -> Result<Vec<Bytes>, io::Error> {
    let chunk: OllamaChatChunk = serde_json::from_str(line).map_err(io::Error::other)?;
    let mut frames = Vec::with_capacity(2);
    if let Some(message) = chunk.message.filter(|message| !message.content.is_empty()) {
        let translated = OpenAiChatChunk {
            id: None,
            model: chunk.model,
            choices: vec![OpenAiStreamChoice {
                delta: OpenAiStreamDelta {
                    content: Some(message.content),
                    role: Some(message.role),
                },
                finish_reason: None,
            }],
        };
        let json = serde_json::to_string(&translated).map_err(io::Error::other)?;
        frames.push(Bytes::from(format!("data: {json}\n\n")));
    }
    if chunk.done {
        frames.push(Bytes::from_static(b"data: [DONE]\n\n"));
    }
    Ok(frames)
}

fn lock_database(state: &AppState) -> Result<MutexGuard<'_, Database>, ApiError> {
    state
        .database
        .lock()
        .map_err(|_| ApiError::StateUnavailable)
}

fn now_epoch_ms() -> Result<i64, ApiError> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ApiError::InvalidSystemClock)?;
    i64::try_from(duration.as_millis()).map_err(|_| ApiError::InvalidSystemClock)
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use pulse_credentials::{CredentialStore, MemoryCredentialStore};

    use super::{build_app, build_app_with_credentials, translate_ollama_line};

    fn temp_data_dir() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("linxira-pulse-daemon-{unique}"))
    }

    #[tokio::test]
    async fn creates_conversations_and_messages_through_the_api() {
        let app = build_app(&temp_data_dir()).expect("app should build");
        let conversation_response = app
            .clone()
            .oneshot(json_request(
                "/api/v1/conversations",
                r#"{"title":"First chat","provider_config_id":null}"#,
            ))
            .await
            .expect("request should complete");
        assert_eq!(conversation_response.status(), StatusCode::OK);

        let message_response = app
            .oneshot(json_request(
                "/api/v1/conversations/1/messages",
                r#"{"role":"user","content":"Hello"}"#,
            ))
            .await
            .expect("request should complete");
        assert_eq!(message_response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn rejects_invalid_provider_urls_without_exposing_internal_errors() {
        let app = build_app(&temp_data_dir()).expect("app should build");
        let response = app
            .oneshot(json_request(
                "/api/v1/provider-configs",
                r#"{"provider_id":"openai","label":"Bad","base_url":"file:///tmp","model_id":null,"api_key_ref":null}"#,
            ))
            .await
            .expect("request should complete");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&body).expect("body should be JSON");
        assert_eq!(body["code"], "invalid_request");
    }

    #[test]
    fn translates_ollama_ndjson_to_sse() {
        let frames = translate_ollama_line(
            r#"{"model":"qwen3","message":{"role":"assistant","content":"Hello"},"done":false}"#,
        )
        .expect("Ollama line should translate");
        let text = std::str::from_utf8(&frames[0]).expect("frame should be UTF-8");
        assert!(text.starts_with("data: "));
        assert!(text.contains("\"content\":\"Hello\""));

        let done = translate_ollama_line(r#"{"model":"qwen3","done":true}"#)
            .expect("done line should translate");
        assert_eq!(done, vec![bytes::Bytes::from_static(b"data: [DONE]\n\n")]);
    }

    #[tokio::test]
    async fn stores_provider_secrets_outside_sqlite() {
        let credentials = std::sync::Arc::new(MemoryCredentialStore::default());
        let app = build_app_with_credentials(&temp_data_dir(), credentials.clone())
            .expect("app should build");
        let config = app
            .clone()
            .oneshot(json_request(
                "/api/v1/provider-configs",
                r#"{"provider_id":"openai","label":"Remote","base_url":"https://api.openai.com/v1","model_id":null,"api_key_ref":null}"#,
            ))
            .await
            .expect("config request should complete");
        assert_eq!(config.status(), StatusCode::OK);

        let credential = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/provider-configs/1/credential")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"secret":"test-secret"}"#))
                    .expect("request should build"),
            )
            .await
            .expect("credential request should complete");
        assert_eq!(credential.status(), StatusCode::OK);
        assert_eq!(
            credentials
                .get("provider-1")
                .expect("credential should load"),
            Some("test-secret".into())
        );
    }

    #[tokio::test]
    async fn imports_local_models_without_returning_machine_paths() {
        let data_dir = temp_data_dir();
        std::fs::create_dir_all(&data_dir).expect("temporary directory should exist");
        let model_path = data_dir.join("private-test-model.gguf");
        std::fs::write(&model_path, b"test").expect("test model should be written");
        let credentials = std::sync::Arc::new(MemoryCredentialStore::default());
        let app =
            build_app_with_credentials(&data_dir, credentials.clone()).expect("app should build");
        let request_body = serde_json::json!({ "path": model_path }).to_string();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/local-models")
                    .header("content-type", "application/json")
                    .body(Body::from(request_body))
                    .expect("request should build"),
            )
            .await
            .expect("import should complete");
        assert_eq!(response.status(), StatusCode::OK);
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let body = std::str::from_utf8(&body).expect("body should be UTF-8");
        assert!(!body.contains(&data_dir.to_string_lossy().to_string()));
        assert_eq!(
            credentials
                .get("local-model-1")
                .expect("location should load"),
            Some(model_path.to_string_lossy().into_owned())
        );
    }

    #[tokio::test]
    async fn imports_vrm_companions_without_returning_machine_paths() {
        let data_dir = temp_data_dir();
        std::fs::create_dir_all(&data_dir).expect("temporary directory should exist");
        let model_path = data_dir.join("private-lumi.vrm");
        std::fs::write(
            &model_path,
            glb_with_json(
                r#"{"asset":{"version":"2.0","generator":"VRoid Studio-2.4.1"},"extensions":{"VRMC_vrm":{"specVersion":"1.0","meta":{"name":"Lumi","authors":["Linxira"],"commercialUsage":"personalNonProfit","allowRedistribution":false,"modification":"prohibited"}}}}"#,
            ),
        )
        .expect("test companion should be written");
        let credentials = std::sync::Arc::new(MemoryCredentialStore::default());
        let app =
            build_app_with_credentials(&data_dir, credentials.clone()).expect("app should build");
        let request_body = serde_json::json!({ "path": model_path }).to_string();
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/companions")
                    .header("content-type", "application/json")
                    .body(Body::from(request_body))
                    .expect("request should build"),
            )
            .await
            .expect("companion import should complete");
        assert_eq!(response.status(), StatusCode::OK);
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let body = std::str::from_utf8(&body).expect("body should be UTF-8");
        assert!(!body.contains(&data_dir.to_string_lossy().to_string()));
        assert!(body.contains("VRoid Studio-2.4.1"));
        assert_eq!(
            credentials
                .get("companion-1")
                .expect("location should load"),
            Some(model_path.to_string_lossy().into_owned())
        );
    }

    #[tokio::test]
    async fn creates_and_filters_four_level_memories() {
        let app = build_app_with_credentials(
            &temp_data_dir(),
            std::sync::Arc::new(MemoryCredentialStore::default()),
        )
        .expect("app should build");
        let created = app
            .clone()
            .oneshot(json_request(
                "/api/v1/memories",
                r#"{"level":"core","title":"Preference","content":"Prefers concise answers","source":"manual"}"#,
            ))
            .await
            .expect("memory should be created");
        assert_eq!(created.status(), StatusCode::OK);

        let listed = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/memories?level=core")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("memory query should complete");
        assert_eq!(listed.status(), StatusCode::OK);
        let body = listed
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let records: serde_json::Value =
            serde_json::from_slice(&body).expect("body should be JSON");
        assert_eq!(
            records
                .as_array()
                .expect("records should be an array")
                .len(),
            1
        );
        assert_eq!(records[0]["level"], "core");

        let searched = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/memories?query=concise")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("memory search should complete");
        assert_eq!(searched.status(), StatusCode::OK);
        let body = searched
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let records: serde_json::Value =
            serde_json::from_slice(&body).expect("search body should be JSON");
        assert_eq!(
            records
                .as_array()
                .expect("records should be an array")
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn accepts_renderer_events_and_rejects_invalid_intensity() {
        let app = build_app(&temp_data_dir()).expect("app should build");
        let accepted = app
            .clone()
            .oneshot(json_request(
                "/api/v1/renderer/events",
                r#"{"type":"emotion_changed","payload":{"emotion":"happy","intensity":0.75}}"#,
            ))
            .await
            .expect("renderer request should complete");
        assert_eq!(accepted.status(), StatusCode::OK);

        let rejected = app
            .oneshot(json_request(
                "/api/v1/renderer/events",
                r#"{"type":"speech_level","payload":{"utterance_id":"u1","level":2.0}}"#,
            ))
            .await
            .expect("renderer validation should complete");
        assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    }

    fn json_request(uri: &str, body: &'static str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("request should build")
    }

    fn glb_with_json(document: &str) -> Vec<u8> {
        let mut json = document.as_bytes().to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let length = 12 + 8 + json.len();
        let mut glb = Vec::with_capacity(length);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(
            &u32::try_from(length)
                .expect("test GLB should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(
            &u32::try_from(json.len())
                .expect("test JSON should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
        glb.extend_from_slice(&json);
        glb
    }
}
