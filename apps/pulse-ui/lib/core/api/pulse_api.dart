import 'dart:convert';

import 'package:http/http.dart' as http;

class RuntimeHealth {
  const RuntimeHealth({
    required this.status,
    required this.service,
    required this.apiVersion,
  });

  factory RuntimeHealth.fromJson(Map<String, Object?> json) {
    return RuntimeHealth(
      status: json['status']! as String,
      service: json['service']! as String,
      apiVersion: json['api_version']! as String,
    );
  }

  final String status;
  final String service;
  final String apiVersion;
}

class ProviderInfo {
  const ProviderInfo({
    required this.id,
    required this.displayName,
    required this.protocol,
    required this.baseUrl,
    required this.local,
  });

  factory ProviderInfo.fromJson(Map<String, Object?> json) {
    return ProviderInfo(
      id: json['id']! as String,
      displayName: json['display_name']! as String,
      protocol: json['protocol']! as String,
      baseUrl: json['default_base_url']! as String,
      local: json['local']! as bool,
    );
  }

  final String id;
  final String displayName;
  final String protocol;
  final String baseUrl;
  final bool local;
}

class ConversationInfo {
  const ConversationInfo({required this.id, required this.title});

  factory ConversationInfo.fromJson(Map<String, Object?> json) {
    return ConversationInfo(
      id: json['id']! as int,
      title: json['title']! as String,
    );
  }

  final int id;
  final String title;
}

class ProviderConfigInfo {
  const ProviderConfigInfo({
    required this.id,
    required this.providerId,
    required this.label,
    required this.baseUrl,
    required this.modelId,
  });

  factory ProviderConfigInfo.fromJson(Map<String, Object?> json) {
    return ProviderConfigInfo(
      id: json['id']! as int,
      providerId: json['provider_id']! as String,
      label: json['label']! as String,
      baseUrl: json['base_url']! as String,
      modelId: json['model_id'] as String?,
    );
  }

  final int id;
  final String providerId;
  final String label;
  final String baseUrl;
  final String? modelId;
}

class ModelInfo {
  const ModelInfo({required this.id});

  factory ModelInfo.fromJson(Map<String, Object?> json) {
    return ModelInfo(id: json['id']! as String);
  }

  final String id;
}

class MessageInfo {
  const MessageInfo({
    required this.id,
    required this.conversationId,
    required this.role,
    required this.content,
  });

  factory MessageInfo.fromJson(Map<String, Object?> json) {
    return MessageInfo(
      id: json['id']! as int,
      conversationId: json['conversation_id']! as int,
      role: json['role']! as String,
      content: json['content']! as String,
    );
  }

  final int id;
  final int conversationId;
  final String role;
  final String content;
}

class LocalModelInfo {
  const LocalModelInfo({
    required this.id,
    required this.label,
    required this.format,
  });

  factory LocalModelInfo.fromJson(Map<String, Object?> json) {
    return LocalModelInfo(
      id: json['id']! as int,
      label: json['label']! as String,
      format: json['format']! as String,
    );
  }

  final int id;
  final String label;
  final String format;
}

class MemoryInfo {
  const MemoryInfo({
    required this.id,
    required this.level,
    required this.title,
    required this.content,
    required this.source,
  });

  factory MemoryInfo.fromJson(Map<String, Object?> json) {
    return MemoryInfo(
      id: json['id']! as int,
      level: json['level']! as String,
      title: json['title']! as String,
      content: json['content']! as String,
      source: json['source'] as String?,
    );
  }

  final int id;
  final String level;
  final String title;
  final String content;
  final String? source;
}

class CompanionInfo {
  const CompanionInfo({
    required this.id,
    required this.label,
    required this.specVersion,
    required this.authors,
    required this.generator,
    required this.commercialUsage,
    required this.allowRedistribution,
    required this.modification,
  });

  factory CompanionInfo.fromJson(Map<String, Object?> json) {
    return CompanionInfo(
      id: json['id']! as int,
      label: json['label']! as String,
      specVersion: json['spec_version']! as String,
      authors: (json['authors']! as List<Object?>).cast<String>(),
      generator: json['generator'] as String?,
      commercialUsage: json['commercial_usage'] as String?,
      allowRedistribution: json['allow_redistribution'] as bool?,
      modification: json['modification'] as String?,
    );
  }

  final int id;
  final String label;
  final String specVersion;
  final List<String> authors;
  final String? generator;
  final String? commercialUsage;
  final bool? allowRedistribution;
  final String? modification;
}

abstract interface class PulseApi {
  Future<RuntimeHealth> health();
  Future<List<ProviderInfo>> providers();
  Future<List<ConversationInfo>> conversations();
  Future<ConversationInfo> createConversation(String title);
  Future<List<ProviderConfigInfo>> providerConfigs();
  Future<ProviderConfigInfo> createLmStudioConfig();
  Future<ProviderConfigInfo> createOllamaConfig();
  Future<List<ModelInfo>> discoverModels(int providerConfigId);
  Future<List<MessageInfo>> messages(int conversationId);
  Future<List<LocalModelInfo>> localModels();
  Future<LocalModelInfo> importLocalModel(String path);
  Future<List<CompanionInfo>> companions();
  Future<CompanionInfo> importCompanion(String path);
  Future<List<MemoryInfo>> memories({String? level, String? query});
  Future<MemoryInfo> createMemory({
    required String level,
    required String title,
    required String content,
  });
  Future<void> createMessage(int conversationId, String role, String content);
  Stream<String> streamChat({
    required int providerConfigId,
    required String model,
    required List<Map<String, String>> messages,
  });
}

class HttpPulseApi implements PulseApi {
  HttpPulseApi({this.baseUrl = 'http://127.0.0.1:4891', http.Client? client})
    : _client = client ?? http.Client();

  final String baseUrl;
  final http.Client _client;

  @override
  Future<RuntimeHealth> health() async {
    return RuntimeHealth.fromJson(await _getObject('/health'));
  }

  @override
  Future<List<ProviderInfo>> providers() async {
    final items = await _getList('/api/v1/providers');
    return items.map(ProviderInfo.fromJson).toList(growable: false);
  }

  @override
  Future<List<ConversationInfo>> conversations() async {
    final items = await _getList('/api/v1/conversations');
    return items.map(ConversationInfo.fromJson).toList(growable: false);
  }

  @override
  Future<ConversationInfo> createConversation(String title) async {
    final response = await _client.post(
      Uri.parse('$baseUrl/api/v1/conversations'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({'title': title, 'provider_config_id': null}),
    );
    _requireSuccess(response);
    return ConversationInfo.fromJson(
      jsonDecode(response.body) as Map<String, Object?>,
    );
  }

  @override
  Future<List<ProviderConfigInfo>> providerConfigs() async {
    final items = await _getList('/api/v1/provider-configs');
    return items.map(ProviderConfigInfo.fromJson).toList(growable: false);
  }

  @override
  Future<ProviderConfigInfo> createLmStudioConfig() async {
    return _createProviderConfig(
      providerId: 'lmstudio',
      label: 'LM Studio',
      baseUrl: 'http://127.0.0.1:1234/v1',
    );
  }

  @override
  Future<ProviderConfigInfo> createOllamaConfig() async {
    return _createProviderConfig(
      providerId: 'ollama',
      label: 'Ollama',
      baseUrl: 'http://127.0.0.1:11434',
    );
  }

  Future<ProviderConfigInfo> _createProviderConfig({
    required String providerId,
    required String label,
    required String baseUrl,
  }) async {
    final response = await _client.post(
      Uri.parse('${this.baseUrl}/api/v1/provider-configs'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({
        'provider_id': providerId,
        'label': label,
        'base_url': baseUrl,
        'model_id': null,
        'api_key_ref': null,
      }),
    );
    _requireSuccess(response);
    return ProviderConfigInfo.fromJson(
      jsonDecode(response.body) as Map<String, Object?>,
    );
  }

  @override
  Future<List<ModelInfo>> discoverModels(int providerConfigId) async {
    final items = await _getList(
      '/api/v1/provider-configs/$providerConfigId/models',
    );
    return items.map(ModelInfo.fromJson).toList(growable: false);
  }

  @override
  Future<List<MessageInfo>> messages(int conversationId) async {
    final items = await _getList(
      '/api/v1/conversations/$conversationId/messages',
    );
    return items.map(MessageInfo.fromJson).toList(growable: false);
  }

  @override
  Future<List<LocalModelInfo>> localModels() async {
    final items = await _getList('/api/v1/local-models');
    return items.map(LocalModelInfo.fromJson).toList(growable: false);
  }

  @override
  Future<LocalModelInfo> importLocalModel(String path) async {
    final response = await _client.post(
      Uri.parse('$baseUrl/api/v1/local-models'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({'path': path}),
    );
    _requireSuccess(response);
    return LocalModelInfo.fromJson(
      jsonDecode(response.body) as Map<String, Object?>,
    );
  }

  @override
  Future<List<CompanionInfo>> companions() async {
    final items = await _getList('/api/v1/companions');
    return items.map(CompanionInfo.fromJson).toList(growable: false);
  }

  @override
  Future<CompanionInfo> importCompanion(String path) async {
    final response = await _client.post(
      Uri.parse('$baseUrl/api/v1/companions'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({'path': path}),
    );
    _requireSuccess(response);
    return CompanionInfo.fromJson(
      jsonDecode(response.body) as Map<String, Object?>,
    );
  }

  @override
  Future<List<MemoryInfo>> memories({String? level, String? query}) async {
    final parameters = <String, String>{};
    if (level != null) parameters['level'] = level;
    if (query != null && query.trim().isNotEmpty) {
      parameters['query'] = query.trim();
    }
    final suffix = parameters.isEmpty
        ? ''
        : '?${Uri(queryParameters: parameters).query}';
    final items = await _getList('/api/v1/memories$suffix');
    return items.map(MemoryInfo.fromJson).toList(growable: false);
  }

  @override
  Future<MemoryInfo> createMemory({
    required String level,
    required String title,
    required String content,
  }) async {
    final response = await _client.post(
      Uri.parse('$baseUrl/api/v1/memories'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({
        'level': level,
        'title': title,
        'content': content,
        'source': 'manual',
      }),
    );
    _requireSuccess(response);
    return MemoryInfo.fromJson(
      jsonDecode(response.body) as Map<String, Object?>,
    );
  }

  @override
  Future<void> createMessage(
    int conversationId,
    String role,
    String content,
  ) async {
    final response = await _client.post(
      Uri.parse('$baseUrl/api/v1/conversations/$conversationId/messages'),
      headers: const {'content-type': 'application/json'},
      body: jsonEncode({'role': role, 'content': content}),
    );
    _requireSuccess(response);
  }

  @override
  Stream<String> streamChat({
    required int providerConfigId,
    required String model,
    required List<Map<String, String>> messages,
  }) async* {
    final request =
        http.Request('POST', Uri.parse('$baseUrl/api/v1/chat/stream'))
          ..headers['content-type'] = 'application/json'
          ..body = jsonEncode({
            'provider_config_id': providerConfigId,
            'model': model,
            'messages': messages,
          });
    final response = await _client.send(request);
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw PulseApiException(
        'Chat request returned HTTP ${response.statusCode}.',
      );
    }

    final lines = response.stream
        .transform(utf8.decoder)
        .transform(const LineSplitter());
    await for (final line in lines) {
      if (!line.startsWith('data:')) continue;
      final payload = line.substring(5).trim();
      if (payload.isEmpty || payload == '[DONE]') continue;
      final chunk = jsonDecode(payload) as Map<String, Object?>;
      final choices = chunk['choices']! as List<Object?>;
      if (choices.isEmpty) continue;
      final choice = choices.first! as Map<String, Object?>;
      final delta = choice['delta']! as Map<String, Object?>;
      final content = delta['content'] as String?;
      if (content != null && content.isNotEmpty) yield content;
    }
  }

  Future<Map<String, Object?>> _getObject(String path) async {
    final response = await _client.get(Uri.parse('$baseUrl$path'));
    _requireSuccess(response);
    return jsonDecode(response.body) as Map<String, Object?>;
  }

  Future<List<Map<String, Object?>>> _getList(String path) async {
    final response = await _client.get(Uri.parse('$baseUrl$path'));
    _requireSuccess(response);
    final decoded = jsonDecode(response.body) as List<Object?>;
    return decoded.cast<Map<String, Object?>>();
  }

  void _requireSuccess(http.Response response) {
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw PulseApiException('Daemon returned HTTP ${response.statusCode}.');
    }
  }
}

class PulseApiException implements Exception {
  const PulseApiException(this.message);

  final String message;

  @override
  String toString() => message;
}
