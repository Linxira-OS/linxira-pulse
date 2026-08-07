import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:pulse_ui/app.dart';
import 'package:pulse_ui/core/api/pulse_api.dart';

void main() {
  testWidgets('Pulse shell renders runtime data', (tester) async {
    await tester.binding.setSurfaceSize(const Size(1280, 800));
    await tester.pumpWidget(PulseApp(api: _FakePulseApi()));
    await tester.pumpAndSettle();

    expect(find.text('Conversations'), findsOneWidget);
    expect(find.text('Runtime'), findsOneWidget);
    expect(find.text('Companion'), findsOneWidget);
    expect(find.text('First chat'), findsOneWidget);
  });
}

class _FakePulseApi implements PulseApi {
  @override
  Future<List<CompanionInfo>> companions() async => const [];

  @override
  Future<CompanionInfo> importCompanion(String path) async {
    return const CompanionInfo(
      id: 1,
      label: 'Lumi.vrm',
      specVersion: '1.0',
      authors: ['Linxira'],
      generator: 'VRoid Studio-2.4.1',
      commercialUsage: 'personalNonProfit',
      allowRedistribution: false,
      modification: 'prohibited',
    );
  }

  @override
  Future<ConversationInfo> createConversation(String title) async {
    return ConversationInfo(id: 2, title: title);
  }

  @override
  Future<ProviderConfigInfo> createLmStudioConfig() async {
    return const ProviderConfigInfo(
      id: 1,
      providerId: 'lmstudio',
      label: 'LM Studio',
      baseUrl: 'http://127.0.0.1:1234/v1',
      modelId: null,
    );
  }

  @override
  Future<ProviderConfigInfo> createOllamaConfig() async {
    return const ProviderConfigInfo(
      id: 2,
      providerId: 'ollama',
      label: 'Ollama',
      baseUrl: 'http://127.0.0.1:11434',
      modelId: null,
    );
  }

  @override
  Future<void> createMessage(
    int conversationId,
    String role,
    String content,
  ) async {}

  @override
  Future<List<ModelInfo>> discoverModels(int providerConfigId) async {
    return const [ModelInfo(id: 'local-model')];
  }

  @override
  Future<List<ConversationInfo>> conversations() async {
    return const [ConversationInfo(id: 1, title: 'First chat')];
  }

  @override
  Future<RuntimeHealth> health() async {
    return const RuntimeHealth(
      status: 'ok',
      service: 'pulse-daemon',
      apiVersion: 'v1',
    );
  }

  @override
  Future<List<MessageInfo>> messages(int conversationId) async {
    return const [
      MessageInfo(
        id: 1,
        conversationId: 1,
        role: 'user',
        content: 'Stored message',
      ),
    ];
  }

  @override
  Future<List<LocalModelInfo>> localModels() async {
    return const [];
  }

  @override
  Future<LocalModelInfo> importLocalModel(String path) async {
    return const LocalModelInfo(id: 1, label: 'model.gguf', format: 'gguf');
  }

  @override
  Future<List<MemoryInfo>> memories({String? level, String? query}) async {
    return const [];
  }

  @override
  Future<MemoryInfo> createMemory({
    required String level,
    required String title,
    required String content,
  }) async {
    return MemoryInfo(
      id: 1,
      level: level,
      title: title,
      content: content,
      source: 'manual',
    );
  }

  @override
  Future<List<ProviderInfo>> providers() async {
    return const [
      ProviderInfo(
        id: 'openai',
        displayName: 'OpenAI-compatible',
        protocol: 'openai_compatible',
        baseUrl: 'https://api.openai.com/v1',
        local: false,
      ),
    ];
  }

  @override
  Future<List<ProviderConfigInfo>> providerConfigs() async {
    return const [];
  }

  @override
  Stream<String> streamChat({
    required int providerConfigId,
    required String model,
    required List<Map<String, String>> messages,
  }) async* {
    yield 'Hello';
  }
}
