use serde::{Deserialize, Serialize};

pub const API_VERSION: &str = "v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderProtocol {
    #[serde(rename = "openai_compatible")]
    OpenAiCompatible,
    AnthropicMessages,
    GeminiGenerateContent,
    #[serde(rename = "dashscope_generation")]
    DashScopeGeneration,
    OllamaNative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    Text,
    Streaming,
    Vision,
    ToolCalling,
    StructuredOutput,
    Reasoning,
    Embeddings,
    AudioInput,
    AudioOutput,
    Realtime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderDescriptor {
    pub id: String,
    pub display_name: String,
    pub protocol: ProviderProtocol,
    pub default_base_url: String,
    pub local: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub id: String,
    pub provider_id: String,
    pub display_name: String,
    pub capabilities: Vec<ModelCapability>,
    pub context_window: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub api_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfigRecord {
    pub id: i64,
    pub provider_id: String,
    pub label: String,
    pub base_url: String,
    pub model_id: Option<String>,
    pub api_key_ref: Option<String>,
    pub created_at_epoch_ms: i64,
    pub updated_at_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProviderConfigRequest {
    pub provider_id: String,
    pub label: String,
    pub base_url: String,
    pub model_id: Option<String>,
    pub api_key_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub id: i64,
    pub title: String,
    pub provider_config_id: Option<i64>,
    pub created_at_epoch_ms: i64,
    pub updated_at_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateConversationRequest {
    pub title: String,
    pub provider_config_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiChatRequest {
    pub model: String,
    pub messages: Vec<OpenAiChatMessage>,
    pub stream: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamChatRequest {
    pub provider_config_id: i64,
    pub model: String,
    pub messages: Vec<OpenAiChatMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiModelList {
    pub data: Vec<OpenAiModel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiModel {
    pub id: String,
    pub owned_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaModelList {
    pub models: Vec<OllamaModel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaModel {
    pub name: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaChatRequest {
    pub model: String,
    pub messages: Vec<OpenAiChatMessage>,
    pub stream: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaChatChunk {
    pub model: Option<String>,
    pub message: Option<OllamaChatMessage>,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiStreamDelta {
    pub content: Option<String>,
    pub role: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiStreamChoice {
    pub delta: OpenAiStreamDelta,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiChatChunk {
    pub id: Option<String>,
    pub model: Option<String>,
    pub choices: Vec<OpenAiStreamChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenAiStreamFrame {
    Chunk(OpenAiChatChunk),
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: i64,
    pub conversation_id: i64,
    pub role: MessageRole,
    pub content: String,
    pub created_at_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateMessageRequest {
    pub role: MessageRole,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetProviderCredentialRequest {
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportLocalModelRequest {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelRecord {
    pub id: i64,
    pub label: String,
    pub format: String,
    pub created_at_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportCompanionRequest {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionRecord {
    pub id: i64,
    pub label: String,
    pub format: String,
    pub spec_version: String,
    pub authors: Vec<String>,
    pub generator: Option<String>,
    pub commercial_usage: Option<String>,
    pub allow_redistribution: Option<bool>,
    pub modification: Option<String>,
    pub created_at_epoch_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryLevel {
    SessionSummary,
    Core,
    Journal,
    Knowledge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: i64,
    pub level: MemoryLevel,
    pub title: String,
    pub content: String,
    pub source: Option<String>,
    pub created_at_epoch_ms: i64,
    pub updated_at_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateMemoryRequest {
    pub level: MemoryLevel,
    pub title: String,
    pub content: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateMemoryRequest {
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySearchQuery {
    pub query: String,
    pub level: Option<MemoryLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteResult {
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum RendererEvent {
    SpeechStarted { utterance_id: String },
    SpeechLevel { utterance_id: String, level: f32 },
    SpeechEnded { utterance_id: String },
    EmotionChanged { emotion: String, intensity: f32 },
    GazeChanged { x: f32, y: f32, duration_ms: u32 },
    MotionRequested { motion: String, priority: u8 },
    ExpressionRequested { expression: String, weight: f32 },
    VisibilityChanged { visible: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum RuntimeEvent {
    TextDelta { text: String },
    MessageCompleted { message_id: String },
    EmotionChanged { emotion: String, intensity: f32 },
    GazeChanged { x: f32, y: f32 },
    MotionRequested { motion: String },
    ToolStarted { run_id: String, tool: String },
    ToolCompleted { run_id: String, success: bool },
}

#[cfg(test)]
mod tests {
    use super::{
        ModelCapability, ModelDescriptor, ProviderDescriptor, ProviderProtocol, RendererEvent,
        RuntimeEvent,
    };

    #[test]
    fn provider_descriptor_uses_stable_snake_case_protocol() {
        let descriptor = ProviderDescriptor {
            id: "local".into(),
            display_name: "Local".into(),
            protocol: ProviderProtocol::OpenAiCompatible,
            default_base_url: "http://127.0.0.1:1234/v1".into(),
            local: true,
        };

        let json = serde_json::to_string(&descriptor).expect("descriptor should serialize");
        assert!(json.contains("\"protocol\":\"openai_compatible\""));
    }

    #[test]
    fn runtime_event_has_a_stable_tag() {
        let event = RuntimeEvent::TextDelta {
            text: "hello".into(),
        };

        let json = serde_json::to_string(&event).expect("event should serialize");
        assert!(json.contains("\"type\":\"text_delta\""));
    }

    #[test]
    fn model_capabilities_are_declared_per_model() {
        let model = ModelDescriptor {
            id: "example-model".into(),
            provider_id: "example-provider".into(),
            display_name: "Example Model".into(),
            capabilities: vec![ModelCapability::Text, ModelCapability::Streaming],
            context_window: Some(128_000),
        };

        let json = serde_json::to_string(&model).expect("model should serialize");
        assert!(json.contains("\"streaming\""));
        assert!(json.contains("\"context_window\":128000"));
    }

    #[test]
    fn renderer_events_use_a_renderer_neutral_contract() {
        let event = RendererEvent::GazeChanged {
            x: 0.25,
            y: -0.5,
            duration_ms: 240,
        };
        let json = serde_json::to_string(&event).expect("renderer event should serialize");
        assert!(json.contains("\"type\":\"gaze_changed\""));
        assert!(json.contains("\"duration_ms\":240"));
    }
}
