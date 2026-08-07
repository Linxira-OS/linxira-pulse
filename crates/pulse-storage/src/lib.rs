use std::{fs, path::Path};

use pulse_protocol::{
    CompanionRecord, ConversationSummary, CreateConversationRequest, CreateMemoryRequest,
    CreateMessageRequest, CreateProviderConfigRequest, LocalModelRecord, MemoryLevel, MemoryRecord,
    MessageRecord, MessageRole, ProviderConfigRecord, UpdateMemoryRequest,
};
use rusqlite::{Connection, params};
use thiserror::Error;

const SCHEMA_VERSION: i64 = 5;

#[derive(Debug)]
pub struct Database {
    connection: Connection,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

impl Database {
    /// Opens the workspace database under `data_dir` and initializes the schema.
    ///
    /// # Errors
    ///
    /// Returns an error if the data directory cannot be created, the `SQLite`
    /// database cannot be opened, or schema initialization fails.
    pub fn open(data_dir: &Path) -> Result<Self, StorageError> {
        fs::create_dir_all(data_dir)?;
        let database_path = data_dir.join("pulse.db");
        let connection = Connection::open(database_path)?;
        let database = Self { connection };
        database.initialize()?;
        Ok(database)
    }

    fn initialize(&self) -> Result<(), StorageError> {
        self.connection.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY
            );
            CREATE TABLE IF NOT EXISTS provider_configs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                provider_id TEXT NOT NULL,
                label TEXT NOT NULL,
                base_url TEXT NOT NULL,
                model_id TEXT,
                api_key_ref TEXT,
                created_at_epoch_ms INTEGER NOT NULL,
                updated_at_epoch_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS conversations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                provider_config_id INTEGER,
                created_at_epoch_ms INTEGER NOT NULL,
                updated_at_epoch_ms INTEGER NOT NULL,
                FOREIGN KEY(provider_config_id) REFERENCES provider_configs(id)
            );
            CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                conversation_id INTEGER NOT NULL,
                role TEXT NOT NULL CHECK(role IN ('system', 'user', 'assistant', 'tool')),
                content TEXT NOT NULL,
                created_at_epoch_ms INTEGER NOT NULL,
                FOREIGN KEY(conversation_id) REFERENCES conversations(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_messages_conversation_created
                ON messages(conversation_id, created_at_epoch_ms, id);
            CREATE TABLE IF NOT EXISTS local_models (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                label TEXT NOT NULL,
                format TEXT NOT NULL,
                location_ref TEXT NOT NULL UNIQUE,
                created_at_epoch_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS memories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                level TEXT NOT NULL CHECK(level IN ('session_summary', 'core', 'journal', 'knowledge')),
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                source TEXT,
                created_at_epoch_ms INTEGER NOT NULL,
                updated_at_epoch_ms INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_memories_level_updated
                ON memories(level, updated_at_epoch_ms DESC, id DESC);
            CREATE TABLE IF NOT EXISTS companions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                label TEXT NOT NULL,
                format TEXT NOT NULL,
                spec_version TEXT NOT NULL,
                authors_json TEXT NOT NULL,
                generator TEXT,
                commercial_usage TEXT,
                allow_redistribution INTEGER,
                modification TEXT,
                location_ref TEXT NOT NULL UNIQUE,
                created_at_epoch_ms INTEGER NOT NULL
            );
            ",
        )?;
        self.connection.execute(
            "INSERT OR IGNORE INTO schema_migrations(version) VALUES (?1)",
            [SCHEMA_VERSION],
        )?;
        Ok(())
    }

    #[must_use]
    pub fn schema_version(&self) -> i64 {
        SCHEMA_VERSION
    }

    /// Lists persisted provider configuration records ordered by most recently
    /// updated first.
    ///
    /// # Errors
    ///
    /// Returns an error if the database query cannot be prepared or any row
    /// cannot be decoded from `SQLite`.
    pub fn list_provider_configs(&self) -> Result<Vec<ProviderConfigRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, provider_id, label, base_url, model_id, api_key_ref,
                    created_at_epoch_ms, updated_at_epoch_ms
             FROM provider_configs
             ORDER BY updated_at_epoch_ms DESC, id DESC",
        )?;

        let rows = statement.query_map([], |row| {
            Ok(ProviderConfigRecord {
                id: row.get(0)?,
                provider_id: row.get(1)?,
                label: row.get(2)?,
                base_url: row.get(3)?,
                model_id: row.get(4)?,
                api_key_ref: row.get(5)?,
                created_at_epoch_ms: row.get(6)?,
                updated_at_epoch_ms: row.get(7)?,
            })
        })?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Loads one provider configuration by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails. A missing ID returns `Ok(None)`.
    pub fn get_provider_config(
        &self,
        id: i64,
    ) -> Result<Option<ProviderConfigRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, provider_id, label, base_url, model_id, api_key_ref,
                    created_at_epoch_ms, updated_at_epoch_ms
             FROM provider_configs WHERE id = ?1",
        )?;
        let mut rows = statement.query([id])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(ProviderConfigRecord {
            id: row.get(0)?,
            provider_id: row.get(1)?,
            label: row.get(2)?,
            base_url: row.get(3)?,
            model_id: row.get(4)?,
            api_key_ref: row.get(5)?,
            created_at_epoch_ms: row.get(6)?,
            updated_at_epoch_ms: row.get(7)?,
        }))
    }

    /// Updates the opaque credential reference for a provider configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the update fails. The boolean indicates whether the
    /// provider configuration exists.
    pub fn set_provider_credential_ref(
        &self,
        id: i64,
        reference: Option<&str>,
        now_epoch_ms: i64,
    ) -> Result<bool, StorageError> {
        let changed = self.connection.execute(
            "UPDATE provider_configs
             SET api_key_ref = ?1, updated_at_epoch_ms = ?2
             WHERE id = ?3",
            params![reference, now_epoch_ms, id],
        )?;
        Ok(changed == 1)
    }

    /// Inserts a provider configuration record.
    ///
    /// # Errors
    ///
    /// Returns an error if `SQLite` rejects the insert or the database cannot
    /// persist the supplied values.
    pub fn create_provider_config(
        &self,
        request: &CreateProviderConfigRequest,
        now_epoch_ms: i64,
    ) -> Result<ProviderConfigRecord, StorageError> {
        self.connection.execute(
            "INSERT INTO provider_configs(
                provider_id, label, base_url, model_id, api_key_ref,
                created_at_epoch_ms, updated_at_epoch_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                request.provider_id,
                request.label,
                request.base_url,
                request.model_id,
                request.api_key_ref,
                now_epoch_ms,
            ],
        )?;

        let id = self.connection.last_insert_rowid();
        Ok(ProviderConfigRecord {
            id,
            provider_id: request.provider_id.clone(),
            label: request.label.clone(),
            base_url: request.base_url.clone(),
            model_id: request.model_id.clone(),
            api_key_ref: request.api_key_ref.clone(),
            created_at_epoch_ms: now_epoch_ms,
            updated_at_epoch_ms: now_epoch_ms,
        })
    }

    /// Lists persisted conversation summaries ordered by most recently updated
    /// first.
    ///
    /// # Errors
    ///
    /// Returns an error if the database query cannot be prepared or any row
    /// cannot be decoded from `SQLite`.
    pub fn list_conversations(&self) -> Result<Vec<ConversationSummary>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, title, provider_config_id, created_at_epoch_ms, updated_at_epoch_ms
             FROM conversations
             ORDER BY updated_at_epoch_ms DESC, id DESC",
        )?;

        let rows = statement.query_map([], |row| {
            Ok(ConversationSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                provider_config_id: row.get(2)?,
                created_at_epoch_ms: row.get(3)?,
                updated_at_epoch_ms: row.get(4)?,
            })
        })?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Inserts a conversation summary.
    ///
    /// # Errors
    ///
    /// Returns an error if `SQLite` rejects the insert or the optional provider
    /// reference violates database constraints.
    pub fn create_conversation(
        &self,
        request: &CreateConversationRequest,
        now_epoch_ms: i64,
    ) -> Result<ConversationSummary, StorageError> {
        self.connection.execute(
            "INSERT INTO conversations(title, provider_config_id, created_at_epoch_ms, updated_at_epoch_ms)
             VALUES (?1, ?2, ?3, ?3)",
            params![request.title, request.provider_config_id, now_epoch_ms],
        )?;

        Ok(ConversationSummary {
            id: self.connection.last_insert_rowid(),
            title: request.title.clone(),
            provider_config_id: request.provider_config_id,
            created_at_epoch_ms: now_epoch_ms,
            updated_at_epoch_ms: now_epoch_ms,
        })
    }

    /// Lists messages for a conversation in chronological order.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails or a stored role is invalid.
    pub fn list_messages(&self, conversation_id: i64) -> Result<Vec<MessageRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, conversation_id, role, content, created_at_epoch_ms
             FROM messages
             WHERE conversation_id = ?1
             ORDER BY created_at_epoch_ms ASC, id ASC",
        )?;

        let rows = statement.query_map([conversation_id], |row| {
            let role: String = row.get(2)?;
            Ok(MessageRecord {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: parse_role(&role)?,
                content: row.get(3)?,
                created_at_epoch_ms: row.get(4)?,
            })
        })?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Inserts a message and advances the conversation update timestamp.
    ///
    /// # Errors
    ///
    /// Returns an error if the conversation does not exist or the transaction
    /// cannot be committed.
    pub fn create_message(
        &mut self,
        conversation_id: i64,
        request: &CreateMessageRequest,
        now_epoch_ms: i64,
    ) -> Result<MessageRecord, StorageError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO messages(conversation_id, role, content, created_at_epoch_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                conversation_id,
                role_as_str(request.role),
                request.content,
                now_epoch_ms,
            ],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.execute(
            "UPDATE conversations SET updated_at_epoch_ms = ?1 WHERE id = ?2",
            params![now_epoch_ms, conversation_id],
        )?;
        transaction.commit()?;

        Ok(MessageRecord {
            id,
            conversation_id,
            role: request.role,
            content: request.content.clone(),
            created_at_epoch_ms: now_epoch_ms,
        })
    }

    /// Lists imported local model metadata without exposing stored locations.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails or a row cannot be decoded.
    pub fn list_local_models(&self) -> Result<Vec<LocalModelRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, label, format, created_at_epoch_ms
             FROM local_models ORDER BY created_at_epoch_ms DESC, id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(LocalModelRecord {
                id: row.get(0)?,
                label: row.get(1)?,
                format: row.get(2)?,
                created_at_epoch_ms: row.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Creates local model metadata and an opaque location reference.
    ///
    /// # Errors
    ///
    /// Returns an error if the transaction cannot be committed.
    pub fn create_local_model(
        &mut self,
        label: &str,
        format: &str,
        now_epoch_ms: i64,
    ) -> Result<(LocalModelRecord, String), StorageError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO local_models(label, format, location_ref, created_at_epoch_ms)
             VALUES (?1, ?2, '', ?3)",
            params![label, format, now_epoch_ms],
        )?;
        let id = transaction.last_insert_rowid();
        let location_ref = format!("local-model-{id}");
        transaction.execute(
            "UPDATE local_models SET location_ref = ?1 WHERE id = ?2",
            params![location_ref, id],
        )?;
        transaction.commit()?;
        Ok((
            LocalModelRecord {
                id,
                label: label.into(),
                format: format.into(),
                created_at_epoch_ms: now_epoch_ms,
            },
            location_ref,
        ))
    }

    /// Deletes local model metadata after credential storage failure.
    ///
    /// # Errors
    ///
    /// Returns an error if the delete operation fails.
    pub fn delete_local_model(&self, id: i64) -> Result<(), StorageError> {
        self.connection
            .execute("DELETE FROM local_models WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Lists companion metadata without exposing machine-specific model paths.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails or stored author metadata is invalid.
    pub fn list_companions(&self) -> Result<Vec<CompanionRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, label, format, spec_version, authors_json, generator,
                    commercial_usage, allow_redistribution, modification, created_at_epoch_ms
             FROM companions ORDER BY created_at_epoch_ms DESC, id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            let authors_json: String = row.get(4)?;
            let authors = serde_json::from_str(&authors_json).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(CompanionRecord {
                id: row.get(0)?,
                label: row.get(1)?,
                format: row.get(2)?,
                spec_version: row.get(3)?,
                authors,
                generator: row.get(5)?,
                commercial_usage: row.get(6)?,
                allow_redistribution: row.get(7)?,
                modification: row.get(8)?,
                created_at_epoch_ms: row.get(9)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Creates companion metadata and returns an opaque credential reference.
    ///
    /// # Errors
    ///
    /// Returns an error if metadata serialization or the transaction fails.
    pub fn create_companion(
        &mut self,
        record: &CompanionRecord,
    ) -> Result<(CompanionRecord, String), StorageError> {
        let authors_json = serde_json::to_string(&record.authors)?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO companions(
                label, format, spec_version, authors_json, generator, commercial_usage,
                allow_redistribution, modification, location_ref, created_at_epoch_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '', ?9)",
            params![
                record.label,
                record.format,
                record.spec_version,
                authors_json,
                record.generator,
                record.commercial_usage,
                record.allow_redistribution,
                record.modification,
                record.created_at_epoch_ms,
            ],
        )?;
        let id = transaction.last_insert_rowid();
        let location_ref = format!("companion-{id}");
        transaction.execute(
            "UPDATE companions SET location_ref = ?1 WHERE id = ?2",
            params![location_ref, id],
        )?;
        transaction.commit()?;
        let mut created = record.clone();
        created.id = id;
        Ok((created, location_ref))
    }

    /// Deletes companion metadata after credential storage failure.
    ///
    /// # Errors
    ///
    /// Returns an error if the delete operation fails.
    pub fn delete_companion(&self, id: i64) -> Result<(), StorageError> {
        self.connection
            .execute("DELETE FROM companions WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Lists memories, optionally filtered by level.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails or a stored level is invalid.
    pub fn list_memories(
        &self,
        level: Option<MemoryLevel>,
    ) -> Result<Vec<MemoryRecord>, StorageError> {
        let query = if level.is_some() {
            "SELECT id, level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms
             FROM memories WHERE level = ?1 ORDER BY updated_at_epoch_ms DESC, id DESC"
        } else {
            "SELECT id, level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms
             FROM memories ORDER BY updated_at_epoch_ms DESC, id DESC"
        };
        let mut statement = self.connection.prepare(query)?;
        let map_row = |row: &rusqlite::Row<'_>| {
            let stored_level: String = row.get(1)?;
            Ok(MemoryRecord {
                id: row.get(0)?,
                level: parse_memory_level(&stored_level)?,
                title: row.get(2)?,
                content: row.get(3)?,
                source: row.get(4)?,
                created_at_epoch_ms: row.get(5)?,
                updated_at_epoch_ms: row.get(6)?,
            })
        };
        let records = if let Some(level) = level {
            statement
                .query_map([memory_level_as_str(level)], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            statement
                .query_map([], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(records)
    }

    /// Searches memory titles and content using a bounded case-insensitive
    /// substring query, optionally restricted to one memory level.
    ///
    /// # Errors
    ///
    /// Returns an error if the query fails or a stored level is invalid.
    pub fn search_memories(
        &self,
        query: &str,
        level: Option<MemoryLevel>,
    ) -> Result<Vec<MemoryRecord>, StorageError> {
        let pattern = format!("%{}%", query.trim());
        if let Some(level) = level {
            let mut statement = self.connection.prepare(
                "SELECT id, level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms
                 FROM memories
                 WHERE level = ?1 AND (title LIKE ?2 OR content LIKE ?2)
                 ORDER BY updated_at_epoch_ms DESC, id DESC LIMIT 100",
            )?;
            let rows =
                statement.query_map(params![memory_level_as_str(level), pattern], memory_row)?;
            return rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(StorageError::from);
        }
        let mut statement = self.connection.prepare(
            "SELECT id, level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms
             FROM memories WHERE title LIKE ?1 OR content LIKE ?1
             ORDER BY updated_at_epoch_ms DESC, id DESC LIMIT 100",
        )?;
        let rows = statement.query_map([pattern], memory_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }

    /// Creates a memory record.
    ///
    /// # Errors
    ///
    /// Returns an error if the insert fails.
    pub fn create_memory(
        &self,
        request: &CreateMemoryRequest,
        now_epoch_ms: i64,
    ) -> Result<MemoryRecord, StorageError> {
        self.connection.execute(
            "INSERT INTO memories(level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![
                memory_level_as_str(request.level),
                request.title,
                request.content,
                request.source,
                now_epoch_ms,
            ],
        )?;
        Ok(MemoryRecord {
            id: self.connection.last_insert_rowid(),
            level: request.level,
            title: request.title.clone(),
            content: request.content.clone(),
            source: request.source.clone(),
            created_at_epoch_ms: now_epoch_ms,
            updated_at_epoch_ms: now_epoch_ms,
        })
    }

    /// Updates a memory record.
    ///
    /// # Errors
    ///
    /// Returns an error if the update fails. A missing ID returns `Ok(None)`.
    pub fn update_memory(
        &self,
        id: i64,
        request: &UpdateMemoryRequest,
        now_epoch_ms: i64,
    ) -> Result<Option<MemoryRecord>, StorageError> {
        if self.connection.execute(
            "UPDATE memories SET title = ?1, content = ?2, updated_at_epoch_ms = ?3 WHERE id = ?4",
            params![request.title, request.content, now_epoch_ms, id],
        )? == 0
        {
            return Ok(None);
        }
        let mut statement = self.connection.prepare(
            "SELECT id, level, title, content, source, created_at_epoch_ms, updated_at_epoch_ms
             FROM memories WHERE id = ?1",
        )?;
        let record = statement.query_row([id], |row| {
            let stored_level: String = row.get(1)?;
            Ok(MemoryRecord {
                id: row.get(0)?,
                level: parse_memory_level(&stored_level)?,
                title: row.get(2)?,
                content: row.get(3)?,
                source: row.get(4)?,
                created_at_epoch_ms: row.get(5)?,
                updated_at_epoch_ms: row.get(6)?,
            })
        })?;
        Ok(Some(record))
    }

    /// Deletes a memory by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if the delete fails.
    pub fn delete_memory(&self, id: i64) -> Result<bool, StorageError> {
        Ok(self
            .connection
            .execute("DELETE FROM memories WHERE id = ?1", [id])?
            == 1)
    }
}

fn memory_level_as_str(level: MemoryLevel) -> &'static str {
    match level {
        MemoryLevel::SessionSummary => "session_summary",
        MemoryLevel::Core => "core",
        MemoryLevel::Journal => "journal",
        MemoryLevel::Knowledge => "knowledge",
    }
}

fn parse_memory_level(level: &str) -> rusqlite::Result<MemoryLevel> {
    match level {
        "session_summary" => Ok(MemoryLevel::SessionSummary),
        "core" => Ok(MemoryLevel::Core),
        "journal" => Ok(MemoryLevel::Journal),
        "knowledge" => Ok(MemoryLevel::Knowledge),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

fn memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryRecord> {
    let stored_level: String = row.get(1)?;
    Ok(MemoryRecord {
        id: row.get(0)?,
        level: parse_memory_level(&stored_level)?,
        title: row.get(2)?,
        content: row.get(3)?,
        source: row.get(4)?,
        created_at_epoch_ms: row.get(5)?,
        updated_at_epoch_ms: row.get(6)?,
    })
}

fn role_as_str(role: MessageRole) -> &'static str {
    match role {
        MessageRole::System => "system",
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
        MessageRole::Tool => "tool",
    }
}

fn parse_role(role: &str) -> rusqlite::Result<MessageRole> {
    match role {
        "system" => Ok(MessageRole::System),
        "user" => Ok(MessageRole::User),
        "assistant" => Ok(MessageRole::Assistant),
        "tool" => Ok(MessageRole::Tool),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::Database;
    use pulse_protocol::{
        CreateConversationRequest, CreateMessageRequest, CreateProviderConfigRequest, MessageRole,
    };

    fn temp_data_dir() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("linxira-pulse-storage-{unique}"))
    }

    #[test]
    fn creates_schema_and_persists_provider_configs() {
        let data_dir = temp_data_dir();
        let database = Database::open(&data_dir).expect("database should open");

        let created = database
            .create_provider_config(
                &CreateProviderConfigRequest {
                    provider_id: "openai".into(),
                    label: "Primary".into(),
                    base_url: "https://api.openai.com/v1".into(),
                    model_id: Some("gpt-5".into()),
                    api_key_ref: Some("os-keychain://openai-primary".into()),
                },
                123,
            )
            .expect("provider config should be created");

        assert_eq!(database.schema_version(), 5);
        let listed = database
            .list_provider_configs()
            .expect("provider configs should load");
        assert_eq!(listed, vec![created]);
    }

    #[test]
    fn persists_conversations_with_optional_provider_link() {
        let data_dir = temp_data_dir();
        let database = Database::open(&data_dir).expect("database should open");

        let conversation = database
            .create_conversation(
                &CreateConversationRequest {
                    title: "First conversation".into(),
                    provider_config_id: None,
                },
                456,
            )
            .expect("conversation should be created");

        let listed = database
            .list_conversations()
            .expect("conversations should load");
        assert_eq!(listed, vec![conversation]);
    }

    #[test]
    fn persists_messages_in_chronological_order() {
        let data_dir = temp_data_dir();
        let mut database = Database::open(&data_dir).expect("database should open");
        let conversation = database
            .create_conversation(
                &CreateConversationRequest {
                    title: "Chat".into(),
                    provider_config_id: None,
                },
                100,
            )
            .expect("conversation should be created");

        let assistant = database
            .create_message(
                conversation.id,
                &CreateMessageRequest {
                    role: MessageRole::Assistant,
                    content: "Hello".into(),
                },
                102,
            )
            .expect("assistant message should persist");
        let user = database
            .create_message(
                conversation.id,
                &CreateMessageRequest {
                    role: MessageRole::User,
                    content: "Hi".into(),
                },
                101,
            )
            .expect("user message should persist");

        let messages = database
            .list_messages(conversation.id)
            .expect("messages should load");
        assert_eq!(messages, vec![user, assistant]);
    }
}
