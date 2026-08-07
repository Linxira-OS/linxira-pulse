import 'dart:async';

import 'package:flutter/material.dart';
import 'package:file_selector/file_selector.dart';

import '../../core/api/pulse_api.dart';

class PulseShell extends StatefulWidget {
  const PulseShell({super.key, required this.api});

  final PulseApi api;

  @override
  State<PulseShell> createState() => _PulseShellState();
}

class _PulseShellState extends State<PulseShell> {
  final TextEditingController _composer = TextEditingController();
  RuntimeHealth? _health;
  List<ProviderInfo> _providers = const [];
  List<ProviderConfigInfo> _providerConfigs = const [];
  List<ModelInfo> _models = const [];
  List<LocalModelInfo> _localModels = const [];
  List<MemoryInfo> _memories = const [];
  List<CompanionInfo> _companions = const [];
  List<ConversationInfo> _conversations = const [];
  final List<_UiMessage> _messages = [];
  ConversationInfo? _activeConversation;
  ProviderConfigInfo? _activeProviderConfig;
  ModelInfo? _activeModel;
  String? _error;
  bool _loading = true;
  bool _sending = false;
  String? _lastUserMessage;
  StreamSubscription<String>? _chatSubscription;
  Completer<void>? _chatCompleter;
  int _section = 0;

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  @override
  void dispose() {
    _chatSubscription?.cancel();
    _composer.dispose();
    super.dispose();
  }

  Future<void> _refresh() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final results = await Future.wait<Object>([
        widget.api.health(),
        widget.api.providers(),
        widget.api.conversations(),
        widget.api.providerConfigs(),
        widget.api.localModels(),
        widget.api.memories(),
        widget.api.companions(),
      ]);
      if (!mounted) return;
      setState(() {
        _health = results[0] as RuntimeHealth;
        _providers = results[1] as List<ProviderInfo>;
        _conversations = results[2] as List<ConversationInfo>;
        _providerConfigs = results[3] as List<ProviderConfigInfo>;
        _localModels = results[4] as List<LocalModelInfo>;
        _memories = results[5] as List<MemoryInfo>;
        _companions = results[6] as List<CompanionInfo>;
        _activeConversation ??= _conversations.firstOrNull;
        _activeProviderConfig ??= _providerConfigs.firstOrNull;
      });
      if (_activeProviderConfig != null) {
        await _discoverModels(_activeProviderConfig!);
      }
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _newConversation() async {
    try {
      final conversation = await widget.api.createConversation(
        'New conversation',
      );
      if (!mounted) return;
      setState(() => _conversations = [conversation, ..._conversations]);
      setState(() {
        _activeConversation = conversation;
        _messages.clear();
      });
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _selectConversation(ConversationInfo conversation) async {
    if (_sending) return;
    setState(() {
      _activeConversation = conversation;
      _messages.clear();
      _error = null;
    });
    try {
      final messages = await widget.api.messages(conversation.id);
      if (!mounted || _activeConversation?.id != conversation.id) return;
      setState(() {
        _messages.addAll(
          messages.map(
            (message) =>
                _UiMessage(role: message.role, content: message.content),
          ),
        );
        _lastUserMessage = messages
            .where((message) => message.role == 'user')
            .lastOrNull
            ?.content;
      });
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _addLmStudio() async {
    await _addLocalProvider(widget.api.createLmStudioConfig);
  }

  Future<void> _addOllama() async {
    await _addLocalProvider(widget.api.createOllamaConfig);
  }

  Future<void> _addLocalProvider(
    Future<ProviderConfigInfo> Function() create,
  ) async {
    try {
      final config = await create();
      if (!mounted) return;
      setState(() {
        _providerConfigs = [config, ..._providerConfigs];
        _activeProviderConfig = config;
      });
      await _discoverModels(config);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _discoverModels(ProviderConfigInfo config) async {
    try {
      final models = await widget.api.discoverModels(config.id);
      if (!mounted) return;
      setState(() {
        _models = models;
        _activeModel = models
            .where((model) => model.id == config.modelId)
            .firstOrNull;
        _activeModel ??= models.firstOrNull;
      });
    } catch (error) {
      if (mounted) {
        setState(() {
          _models = const [];
          _activeModel = null;
          _error = error.toString();
        });
      }
    }
  }

  Future<void> _importLocalModel() async {
    const typeGroup = XTypeGroup(
      label: 'Local AI models',
      extensions: ['gguf', 'onnx', 'safetensors'],
    );
    final file = await openFile(acceptedTypeGroups: const [typeGroup]);
    if (file == null) return;
    try {
      final model = await widget.api.importLocalModel(file.path);
      if (mounted) setState(() => _localModels = [model, ..._localModels]);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _createMemory() async {
    final draft = await showDialog<_MemoryDraft>(
      context: context,
      builder: (context) => const _CreateMemoryDialog(),
    );
    if (draft == null) return;
    try {
      final memory = await widget.api.createMemory(
        level: draft.level,
        title: draft.title,
        content: draft.content,
      );
      if (mounted) setState(() => _memories = [memory, ..._memories]);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _importCompanion() async {
    const typeGroup = XTypeGroup(label: 'VRM companions', extensions: ['vrm']);
    final file = await openFile(acceptedTypeGroups: const [typeGroup]);
    if (file == null) return;
    try {
      final companion = await widget.api.importCompanion(file.path);
      if (mounted) setState(() => _companions = [companion, ..._companions]);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _searchMemories(String query) async {
    try {
      final memories = await widget.api.memories(query: query);
      if (mounted) setState(() => _memories = memories);
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    }
  }

  Future<void> _sendMessage() async {
    final content = _composer.text.trim();
    final config = _activeProviderConfig;
    final model = _activeModel;
    if (content.isEmpty || config == null || model == null || _sending) return;

    var conversation = _activeConversation;
    conversation ??= await widget.api.createConversation(content);
    if (!mounted) return;
    final activeConversation = conversation;
    final userMessage = _UiMessage(role: 'user', content: content);
    final assistantMessage = _UiMessage(role: 'assistant', content: '');
    setState(() {
      _activeConversation = activeConversation;
      if (!_conversations.any((item) => item.id == activeConversation.id)) {
        _conversations = [activeConversation, ..._conversations];
      }
      _messages.addAll([userMessage, assistantMessage]);
      _composer.clear();
      _sending = true;
      _lastUserMessage = content;
      _error = null;
    });

    try {
      await widget.api.createMessage(activeConversation.id, 'user', content);
      final requestMessages = _messages
          .where((message) => message.content.isNotEmpty)
          .map((message) => {'role': message.role, 'content': message.content})
          .toList(growable: false);
      final completer = Completer<void>();
      _chatCompleter = completer;
      _chatSubscription = widget.api
          .streamChat(
            providerConfigId: config.id,
            model: model.id,
            messages: requestMessages,
          )
          .listen(
            (delta) {
              if (mounted) setState(() => assistantMessage.content += delta);
            },
            onError: (Object error, StackTrace stackTrace) {
              if (!completer.isCompleted) {
                completer.completeError(error, stackTrace);
              }
            },
            onDone: () {
              if (!completer.isCompleted) completer.complete();
            },
          );
      await completer.future;
      if (assistantMessage.content.isNotEmpty) {
        await widget.api.createMessage(
          activeConversation.id,
          'assistant',
          assistantMessage.content,
        );
      }
    } catch (error) {
      if (mounted) setState(() => _error = error.toString());
    } finally {
      await _chatSubscription?.cancel();
      _chatSubscription = null;
      _chatCompleter = null;
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _cancelGeneration() async {
    if (!_sending) return;
    await _chatSubscription?.cancel();
    final completer = _chatCompleter;
    if (completer != null && !completer.isCompleted) completer.complete();
  }

  Future<void> _retryLastMessage() async {
    final content = _lastUserMessage;
    if (content == null || _sending) return;
    _composer.text = content;
    await _sendMessage();
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final compact = constraints.maxWidth < 900;
        return Scaffold(
          appBar: compact
              ? AppBar(
                  title: const Text('Linxira Pulse'),
                  actions: [
                    IconButton(
                      onPressed: _refresh,
                      tooltip: 'Refresh runtime',
                      icon: const Icon(Icons.refresh),
                    ),
                  ],
                )
              : null,
          bottomNavigationBar: compact
              ? NavigationBar(
                  selectedIndex: _section,
                  onDestinationSelected: (value) =>
                      setState(() => _section = value),
                  destinations: const [
                    NavigationDestination(
                      icon: Icon(Icons.chat_bubble_outline),
                      label: 'Chat',
                    ),
                    NavigationDestination(
                      icon: Icon(Icons.hub_outlined),
                      label: 'Runtime',
                    ),
                    NavigationDestination(
                      icon: Icon(Icons.psychology_outlined),
                      label: 'Memory',
                    ),
                    NavigationDestination(
                      icon: Icon(Icons.view_in_ar_outlined),
                      label: 'Companion',
                    ),
                  ],
                )
              : null,
          body: Row(
            children: [
              if (!compact)
                _NavigationRail(
                  section: _section,
                  onChanged: (value) => setState(() => _section = value),
                ),
              Expanded(child: _buildSection(compact)),
            ],
          ),
        );
      },
    );
  }

  Widget _buildSection(bool compact) {
    if (_loading) return const Center(child: CircularProgressIndicator());
    return switch (_section) {
      0 => _ChatWorkspace(
        compact: compact,
        conversations: _conversations,
        messages: _messages,
        composer: _composer,
        activeProviderConfig: _activeProviderConfig,
        activeModel: _activeModel,
        models: _models,
        sending: _sending,
        error: _error,
        onNewConversation: _newConversation,
        onSelectConversation: _selectConversation,
        onRefresh: _refresh,
        onSend: _sendMessage,
        onCancel: _cancelGeneration,
        onRetry: _retryLastMessage,
        onModelChanged: (model) => setState(() => _activeModel = model),
      ),
      1 => _RuntimeView(
        health: _health,
        providers: _providers,
        providerConfigs: _providerConfigs,
        localModels: _localModels,
        error: _error,
        onRefresh: _refresh,
        onAddLmStudio: _addLmStudio,
        onAddOllama: _addOllama,
        onImportLocalModel: _importLocalModel,
      ),
      2 => _MemoryView(
        memories: _memories,
        onCreate: _createMemory,
        onSearch: _searchMemories,
      ),
      _ => _CompanionView(companions: _companions, onImport: _importCompanion),
    };
  }
}

class _UiMessage {
  _UiMessage({required this.role, required this.content});

  final String role;
  String content;
}

class _NavigationRail extends StatelessWidget {
  const _NavigationRail({required this.section, required this.onChanged});

  final int section;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 84,
      decoration: const BoxDecoration(
        color: Color(0xFF161A20),
        border: Border(right: BorderSide(color: Color(0xFF2B313A))),
      ),
      child: Column(
        children: [
          const SizedBox(height: 20),
          const Icon(Icons.graphic_eq, color: Color(0xFF8DB4FF), size: 30),
          const SizedBox(height: 24),
          Expanded(
            child: NavigationRail(
              backgroundColor: Colors.transparent,
              selectedIndex: section,
              onDestinationSelected: onChanged,
              labelType: NavigationRailLabelType.all,
              indicatorColor: const Color(0xFF2F6FED),
              selectedIconTheme: const IconThemeData(color: Colors.white),
              selectedLabelTextStyle: const TextStyle(color: Colors.white),
              unselectedIconTheme: const IconThemeData(
                color: Color(0xFF9AA4B2),
              ),
              unselectedLabelTextStyle: const TextStyle(
                color: Color(0xFF9AA4B2),
              ),
              destinations: const [
                NavigationRailDestination(
                  icon: Icon(Icons.chat_bubble_outline),
                  label: Text('Chat'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.hub_outlined),
                  label: Text('Runtime'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.psychology_outlined),
                  label: Text('Memory'),
                ),
                NavigationRailDestination(
                  icon: Icon(Icons.view_in_ar_outlined),
                  label: Text('Companion'),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _ChatWorkspace extends StatelessWidget {
  const _ChatWorkspace({
    required this.compact,
    required this.conversations,
    required this.messages,
    required this.composer,
    required this.activeProviderConfig,
    required this.activeModel,
    required this.models,
    required this.sending,
    required this.error,
    required this.onNewConversation,
    required this.onSelectConversation,
    required this.onRefresh,
    required this.onSend,
    required this.onCancel,
    required this.onRetry,
    required this.onModelChanged,
  });

  final bool compact;
  final List<ConversationInfo> conversations;
  final List<_UiMessage> messages;
  final TextEditingController composer;
  final ProviderConfigInfo? activeProviderConfig;
  final ModelInfo? activeModel;
  final List<ModelInfo> models;
  final bool sending;
  final String? error;
  final VoidCallback onNewConversation;
  final ValueChanged<ConversationInfo> onSelectConversation;
  final VoidCallback onRefresh;
  final VoidCallback onSend;
  final VoidCallback onCancel;
  final VoidCallback onRetry;
  final ValueChanged<ModelInfo?> onModelChanged;

  @override
  Widget build(BuildContext context) {
    final sessionList = _SessionList(
      conversations: conversations,
      onNewConversation: onNewConversation,
      onSelectConversation: onSelectConversation,
    );
    final chat = _ChatSurface(
      messages: messages,
      composer: composer,
      activeProviderConfig: activeProviderConfig,
      activeModel: activeModel,
      models: models,
      sending: sending,
      error: error,
      onRefresh: onRefresh,
      onSend: onSend,
      onCancel: onCancel,
      onRetry: onRetry,
      onModelChanged: onModelChanged,
    );
    return compact
        ? chat
        : Row(
            children: [
              SizedBox(width: 288, child: sessionList),
              const VerticalDivider(width: 1),
              Expanded(child: chat),
            ],
          );
  }
}

class _SessionList extends StatelessWidget {
  const _SessionList({
    required this.conversations,
    required this.onNewConversation,
    required this.onSelectConversation,
  });

  final List<ConversationInfo> conversations;
  final VoidCallback onNewConversation;
  final ValueChanged<ConversationInfo> onSelectConversation;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: Colors.white,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 20, 16, 12),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    'Conversations',
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
                IconButton(
                  onPressed: onNewConversation,
                  tooltip: 'New conversation',
                  icon: const Icon(Icons.add),
                ),
              ],
            ),
          ),
          Expanded(
            child: conversations.isEmpty
                ? const Center(child: Text('No conversations yet'))
                : ListView.builder(
                    itemCount: conversations.length,
                    itemBuilder: (context, index) {
                      final item = conversations[index];
                      return ListTile(
                        onTap: () => onSelectConversation(item),
                        leading: const Icon(
                          Icons.chat_bubble_outline,
                          size: 20,
                        ),
                        title: Text(
                          item.title,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text('Session ${item.id}'),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}

class _ChatSurface extends StatelessWidget {
  const _ChatSurface({
    required this.messages,
    required this.composer,
    required this.activeProviderConfig,
    required this.activeModel,
    required this.models,
    required this.sending,
    required this.error,
    required this.onRefresh,
    required this.onSend,
    required this.onCancel,
    required this.onRetry,
    required this.onModelChanged,
  });

  final List<_UiMessage> messages;
  final TextEditingController composer;
  final ProviderConfigInfo? activeProviderConfig;
  final ModelInfo? activeModel;
  final List<ModelInfo> models;
  final bool sending;
  final String? error;
  final VoidCallback onRefresh;
  final VoidCallback onSend;
  final VoidCallback onCancel;
  final VoidCallback onRetry;
  final ValueChanged<ModelInfo?> onModelChanged;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Container(
          height: 64,
          padding: const EdgeInsets.symmetric(horizontal: 20),
          decoration: const BoxDecoration(
            color: Colors.white,
            border: Border(bottom: BorderSide(color: Color(0xFFDCE1E7))),
          ),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  activeProviderConfig?.label ?? 'No provider configured',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
              if (models.isNotEmpty)
                SizedBox(
                  width: 220,
                  child: DropdownButtonFormField<ModelInfo>(
                    initialValue: activeModel,
                    isExpanded: true,
                    decoration: const InputDecoration(
                      labelText: 'Model',
                      isDense: true,
                    ),
                    items: models
                        .map(
                          (model) => DropdownMenuItem(
                            value: model,
                            child: Text(
                              model.id,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                        )
                        .toList(growable: false),
                    onChanged: onModelChanged,
                  ),
                ),
              const SizedBox(width: 8),
              IconButton(
                onPressed: sending ? onCancel : onRetry,
                tooltip: sending ? 'Stop generation' : 'Retry last message',
                icon: Icon(sending ? Icons.stop : Icons.replay),
              ),
              IconButton(
                onPressed: onRefresh,
                tooltip: 'Refresh runtime',
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
        ),
        Expanded(
          child: _MessageList(
            messages: messages,
            error: error,
            onRefresh: onRefresh,
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 12, 20, 20),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 840),
            child: TextField(
              controller: composer,
              enabled:
                  activeProviderConfig != null &&
                  activeModel != null &&
                  !sending,
              onSubmitted: (_) => onSend(),
              minLines: 1,
              maxLines: 6,
              decoration: InputDecoration(
                hintText: activeProviderConfig == null
                    ? 'Add LM Studio in Runtime to begin'
                    : activeModel == null
                    ? 'Start the provider and refresh its models'
                    : 'Message Linxira Pulse',
                suffixIcon: IconButton(
                  onPressed: activeModel == null || sending ? null : onSend,
                  tooltip: 'Send message',
                  icon: const Icon(Icons.send),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _MessageList extends StatelessWidget {
  const _MessageList({
    required this.messages,
    required this.error,
    required this.onRefresh,
  });

  final List<_UiMessage> messages;
  final String? error;
  final VoidCallback onRefresh;

  @override
  Widget build(BuildContext context) {
    if (messages.isEmpty) {
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: error == null
                ? const Text(
                    'Choose a local model and start a conversation.',
                    textAlign: TextAlign.center,
                  )
                : _ErrorNotice(message: error!, onRetry: onRefresh),
          ),
        ),
      );
    }
    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 20),
      itemCount: messages.length + (error == null ? 0 : 1),
      itemBuilder: (context, index) {
        if (index == messages.length) {
          return Padding(
            padding: const EdgeInsets.only(top: 12),
            child: _ErrorNotice(message: error!, onRetry: onRefresh),
          );
        }
        final message = messages[index];
        final user = message.role == 'user';
        return Align(
          alignment: user ? Alignment.centerRight : Alignment.centerLeft,
          child: Container(
            constraints: const BoxConstraints(maxWidth: 680),
            margin: const EdgeInsets.only(bottom: 12),
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            decoration: BoxDecoration(
              color: user ? const Color(0xFF2F6FED) : Colors.white,
              borderRadius: BorderRadius.circular(6),
              border: user ? null : Border.all(color: const Color(0xFFDCE1E7)),
            ),
            child: Text(
              message.content.isEmpty ? '…' : message.content,
              style: TextStyle(
                color: user ? Colors.white : const Color(0xFF20242A),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _RuntimeView extends StatelessWidget {
  const _RuntimeView({
    required this.health,
    required this.providers,
    required this.providerConfigs,
    required this.localModels,
    required this.error,
    required this.onRefresh,
    required this.onAddLmStudio,
    required this.onAddOllama,
    required this.onImportLocalModel,
  });

  final RuntimeHealth? health;
  final List<ProviderInfo> providers;
  final List<ProviderConfigInfo> providerConfigs;
  final List<LocalModelInfo> localModels;
  final String? error;
  final VoidCallback onRefresh;
  final VoidCallback onAddLmStudio;
  final VoidCallback onAddOllama;
  final VoidCallback onImportLocalModel;

  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.all(24),
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                'Runtime',
                style: Theme.of(context).textTheme.headlineSmall,
              ),
            ),
            IconButton(
              onPressed: onRefresh,
              tooltip: 'Refresh runtime',
              icon: const Icon(Icons.refresh),
            ),
          ],
        ),
        const SizedBox(height: 16),
        if (error != null) _ErrorNotice(message: error!, onRetry: onRefresh),
        if (health != null)
          ListTile(
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.check_circle, color: Color(0xFF16855B)),
            title: Text(health!.service),
            subtitle: Text('API ${health!.apiVersion} · ${health!.status}'),
          ),
        const Divider(),
        Row(
          children: [
            Expanded(
              child: Text(
                'Configured endpoints',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
            MenuAnchor(
              builder: (context, controller, child) => FilledButton.icon(
                onPressed: controller.open,
                icon: const Icon(Icons.add),
                label: const Text('Local endpoint'),
              ),
              menuChildren: [
                MenuItemButton(
                  onPressed: onAddLmStudio,
                  leadingIcon: const Icon(Icons.computer),
                  child: const Text('LM Studio'),
                ),
                MenuItemButton(
                  onPressed: onAddOllama,
                  leadingIcon: const Icon(Icons.terminal),
                  child: const Text('Ollama'),
                ),
              ],
            ),
          ],
        ),
        const SizedBox(height: 8),
        if (providerConfigs.isEmpty)
          const ListTile(
            contentPadding: EdgeInsets.zero,
            leading: Icon(Icons.info_outline),
            title: Text('No configured endpoints'),
            subtitle: Text(
              'Add LM Studio to use a local OpenAI-compatible model.',
            ),
          ),
        ...providerConfigs.map(
          (config) => ListTile(
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.dns_outlined),
            title: Text(config.label),
            subtitle: Text(config.baseUrl),
          ),
        ),
        const Divider(),
        Row(
          children: [
            Expanded(
              child: Text(
                'Imported local models',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ),
            OutlinedButton.icon(
              onPressed: onImportLocalModel,
              icon: const Icon(Icons.file_open_outlined),
              label: const Text('Import'),
            ),
          ],
        ),
        const SizedBox(height: 8),
        if (localModels.isEmpty)
          const ListTile(
            contentPadding: EdgeInsets.zero,
            leading: Icon(Icons.memory_outlined),
            title: Text('No imported models'),
            subtitle: Text(
              'Paths are remembered only by the OS credential store.',
            ),
          ),
        ...localModels.map(
          (model) => ListTile(
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.memory),
            title: Text(model.label),
            subtitle: Text(model.format.toUpperCase()),
          ),
        ),
        const Divider(),
        Text(
          'Provider protocols',
          style: Theme.of(context).textTheme.titleMedium,
        ),
        const SizedBox(height: 8),
        ...providers.map(
          (provider) => ListTile(
            contentPadding: EdgeInsets.zero,
            leading: Icon(
              provider.local ? Icons.computer : Icons.cloud_outlined,
            ),
            title: Text(provider.displayName),
            subtitle: Text('${provider.protocol} · ${provider.baseUrl}'),
          ),
        ),
      ],
    );
  }
}

class _MemoryView extends StatefulWidget {
  const _MemoryView({
    required this.memories,
    required this.onCreate,
    required this.onSearch,
  });

  final List<MemoryInfo> memories;
  final VoidCallback onCreate;
  final ValueChanged<String> onSearch;

  @override
  State<_MemoryView> createState() => _MemoryViewState();
}

class _MemoryViewState extends State<_MemoryView> {
  late final TextEditingController _search;

  @override
  void initState() {
    super.initState();
    _search = TextEditingController();
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.all(24),
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                'Memory',
                style: Theme.of(context).textTheme.headlineSmall,
              ),
            ),
            FilledButton.icon(
              onPressed: widget.onCreate,
              icon: const Icon(Icons.add),
              label: const Text('Add memory'),
            ),
          ],
        ),
        const SizedBox(height: 8),
        const Text(
          'L1 session summaries · L2 core · L3 journal · L4 knowledge',
        ),
        const SizedBox(height: 20),
        TextField(
          controller: _search,
          onSubmitted: widget.onSearch,
          textInputAction: TextInputAction.search,
          decoration: InputDecoration(
            labelText: 'Search memory',
            hintText: 'Search title and content',
            prefixIcon: const Icon(Icons.search),
            suffixIcon: IconButton(
              tooltip: 'Clear search',
              onPressed: () {
                _search.clear();
                widget.onSearch('');
              },
              icon: const Icon(Icons.clear),
            ),
          ),
        ),
        const SizedBox(height: 16),
        if (widget.memories.isEmpty)
          const Card(
            child: Padding(
              padding: EdgeInsets.all(24),
              child: Text(
                'No memories yet. Memory remains visible and user-editable.',
              ),
            ),
          ),
        ...widget.memories.map(
          (memory) => Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Card(
              child: Padding(
                padding: const EdgeInsets.all(18),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        _LevelBadge(level: memory.level),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            memory.title,
                            style: Theme.of(context).textTheme.titleMedium,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Text(memory.content),
                    if (memory.source != null) ...[
                      const SizedBox(height: 10),
                      Text(
                        'Source: ${memory.source}',
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _LevelBadge extends StatelessWidget {
  const _LevelBadge({required this.level});

  final String level;

  @override
  Widget build(BuildContext context) {
    final label = switch (level) {
      'session_summary' => 'L1',
      'core' => 'L2',
      'journal' => 'L3',
      _ => 'L4',
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: const Color(0xFFE8EFFD),
        borderRadius: BorderRadius.circular(4),
      ),
      child: Text(label, style: const TextStyle(color: Color(0xFF1E5BC6))),
    );
  }
}

class _MemoryDraft {
  const _MemoryDraft({
    required this.level,
    required this.title,
    required this.content,
  });

  final String level;
  final String title;
  final String content;
}

class _CreateMemoryDialog extends StatefulWidget {
  const _CreateMemoryDialog();

  @override
  State<_CreateMemoryDialog> createState() => _CreateMemoryDialogState();
}

class _CreateMemoryDialogState extends State<_CreateMemoryDialog> {
  final _title = TextEditingController();
  final _content = TextEditingController();
  String _level = 'core';

  @override
  void dispose() {
    _title.dispose();
    _content.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Add memory'),
      content: SizedBox(
        width: 460,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            DropdownButtonFormField<String>(
              initialValue: _level,
              decoration: const InputDecoration(labelText: 'Level'),
              items: const [
                DropdownMenuItem(
                  value: 'session_summary',
                  child: Text('L1 · Session summary'),
                ),
                DropdownMenuItem(
                  value: 'core',
                  child: Text('L2 · Core memory'),
                ),
                DropdownMenuItem(value: 'journal', child: Text('L3 · Journal')),
                DropdownMenuItem(
                  value: 'knowledge',
                  child: Text('L4 · Knowledge'),
                ),
              ],
              onChanged: (value) => setState(() => _level = value ?? _level),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _title,
              decoration: const InputDecoration(labelText: 'Title'),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _content,
              minLines: 3,
              maxLines: 8,
              decoration: const InputDecoration(labelText: 'Content'),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          onPressed: () {
            if (_title.text.trim().isEmpty || _content.text.trim().isEmpty) {
              return;
            }
            Navigator.pop(
              context,
              _MemoryDraft(
                level: _level,
                title: _title.text.trim(),
                content: _content.text.trim(),
              ),
            );
          },
          child: const Text('Save'),
        ),
      ],
    );
  }
}

class _CompanionView extends StatelessWidget {
  const _CompanionView({required this.companions, required this.onImport});

  final List<CompanionInfo> companions;
  final VoidCallback onImport;

  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.all(24),
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                'Companion',
                style: Theme.of(context).textTheme.headlineSmall,
              ),
            ),
            FilledButton.icon(
              onPressed: onImport,
              icon: const Icon(Icons.file_open_outlined),
              label: const Text('Import VRM'),
            ),
          ],
        ),
        const SizedBox(height: 8),
        const Text(
          'VRM 1.0 models consume renderer-neutral motion, gaze, speech and emotion events.',
        ),
        const SizedBox(height: 20),
        if (companions.isEmpty)
          const Card(
            child: Padding(
              padding: EdgeInsets.all(24),
              child: Text(
                'No companion imported. Model paths remain in the OS credential store.',
              ),
            ),
          ),
        ...companions.map(
          (companion) => Card(
            child: ListTile(
              leading: const Icon(Icons.view_in_ar_outlined),
              title: Text(companion.label),
              subtitle: Text(
                [
                  'VRM ${companion.specVersion}',
                  if (companion.authors.isNotEmpty)
                    'By ${companion.authors.join(', ')}',
                  if (companion.generator != null) companion.generator!,
                  if (companion.allowRedistribution == false)
                    'Redistribution not allowed',
                ].join(' · '),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _ErrorNotice extends StatelessWidget {
  const _ErrorNotice({required this.message, required this.onRetry});

  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: const Color(0xFFFFEDEA),
      borderRadius: BorderRadius.circular(6),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Row(
          children: [
            const Icon(Icons.error_outline, color: Color(0xFFB42318)),
            const SizedBox(width: 12),
            Expanded(child: Text(message)),
            IconButton(
              onPressed: onRetry,
              tooltip: 'Retry',
              icon: const Icon(Icons.refresh),
            ),
          ],
        ),
      ),
    );
  }
}
