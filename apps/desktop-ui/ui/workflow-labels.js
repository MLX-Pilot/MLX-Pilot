(() => {
  'use strict';

  // Display metadata for the built-in kinds returned by GET /flows/node-types.
  const english = {
    'trigger.manual': {
      label: 'Manual trigger',
      group: 'Triggers',
      description: 'Starts the workflow on demand from the Run button or the API.',
      fields: {
        sample: {
          label: 'Test payload',
          help: 'JSON to use when a run receives no data. Use it to test the workflow in the editor.',
        },
      },
    },
    'trigger.webhook': {
      label: 'Webhook',
      group: 'Triggers',
      description: 'Receives an HTTP request in the MLX Pilot daemon.',
      fields: {
        path: {
          label: 'Path',
          placeholder: 'my-workflow',
          help: 'The URL is /flows/webhook/<path>. The workflow must be active.',
        },
        method: { label: 'Method' },
        response_mode: {
          label: 'Response',
          help: 'Responding immediately returns HTTP 202 while the workflow runs in the background.',
          options: {
            last_node: 'Return the workflow output',
            immediate: 'Respond immediately and run in the background',
          },
        },
      },
    },
    'trigger.schedule': {
      label: 'Schedule',
      group: 'Triggers',
      description: 'Runs the workflow on a cron schedule.',
      fields: {
        cron: {
          label: 'Cron expression',
          help: 'Six fields in order: second, minute, hour, day of month, month, and day of week. The workflow must be active.',
        },
      },
    },
    'flow.if': {
      label: 'Condition',
      group: 'Flow control',
      description: 'Sends each item to the true or false output.',
      fields: {
        condition: {
          label: 'Condition',
          help: 'Evaluated for each item. An empty value, zero, an empty list, and null count as false.',
        },
      },
    },
    'flow.merge': {
      label: 'Merge',
      group: 'Flow control',
      description: 'Combines items from multiple branches into a single output.',
      fields: {
        mode: {
          label: 'Mode',
          options: {
            append: 'All items in arrival order',
            first: 'First item only',
            last: 'Last item only',
          },
        },
      },
    },
    'data.set': {
      label: 'Edit fields',
      group: 'Data',
      description: 'Sets fields on each item using {{ }} expressions.',
      fields: {
        assignments: {
          label: 'Fields',
          help: 'A list of entries like { "name": "field", "value": "{{ $json.x }}" }. Use dots in field names to create nested fields.',
        },
        keep_only_set: {
          label: 'Discard other fields',
          help: 'When enabled, each output item contains only the fields defined here.',
        },
      },
    },
    'debug.log': {
      label: 'Log',
      group: 'Data',
      description: 'Writes a message to the run history and passes items through.',
      fields: {
        message: { label: 'Message', help: 'Evaluated once per item.' },
      },
    },
    'http.request': {
      label: 'HTTP request',
      group: 'Actions',
      description: 'Calls a URL and returns the status, headers, and response body.',
      fields: {
        method: { label: 'Method' },
        url: { placeholder: 'https://api.example.com/items/{{ $json.id }}' },
        headers: { label: 'Headers', help: 'JSON object. Values can contain expressions.' },
        query: { label: 'Query parameters', help: 'JSON object to append to the URL as query parameters.' },
        body_type: {
          label: 'Body type',
          options: { none: 'No body', text: 'Text' },
        },
        body: { label: 'Body', help: 'For JSON, enter an object or a string containing valid JSON.' },
        response_format: {
          label: 'Response format',
          options: {
            auto: 'Auto-detect from Content-Type',
            json: 'Always JSON',
            text: 'Always text',
          },
        },
        fail_on_error_status: {
          label: 'Fail on 4xx or 5xx',
          help: 'Turn this off to handle the status in a Condition node.',
        },
      },
    },
    'agent.run': {
      label: 'MLX Pilot Agent',
      group: 'MLX Pilot',
      description: 'Sends a prompt to the local agent and returns its response.',
      fields: {
        provider: { label: 'Provider', help: 'Starts with the active MLX Pilot provider.' },
        model_id: { label: 'Model', help: 'Installed local models or models from the selected cloud provider.' },
        message: { label: 'Message', placeholder: 'Summarize in one sentence: {{ $json.texto }}' },
        system_prompt: { label: 'System prompt' },
        tools: { label: 'Allowed tools', help: 'List tool names. An empty list runs without tools.' },
        max_iterations: { label: 'Maximum iterations', help: 'Set to 1 to skip the tool loop and return the first response.' },
        parse_json: { label: 'Parse the response as JSON', help: 'Fails if the model does not return valid JSON.' },
        output_key: { label: 'Output field' },
        keep_input: { label: 'Keep input fields' },
        base_url: { placeholder: 'Inherited from the selected provider' },
        temperature: { label: 'Temperature', placeholder: 'Inherited from the agent' },
      },
    },
    'mcp.call': {
      label: 'MCP server',
      group: 'MLX Pilot',
      description: 'Runs a tool from a Model Context Protocol server.',
      fields: {
        server: { label: 'Server' },
        tool: { label: 'Tool' },
        arguments: { label: 'Arguments', help: 'JSON object with tool arguments. Values can contain expressions.' },
        parse_json: { label: 'Parse the output as JSON' },
        output_key: { label: 'Output field' },
        keep_input: { label: 'Keep input fields' },
      },
    },
    'tool.call': {
      label: 'MLX Pilot tool',
      group: 'MLX Pilot',
      description: 'Runs an agent tool for files, search, or shell commands in the sandbox.',
      fields: {
        tool: { label: 'Tool' },
        params: { label: 'Parameters', help: 'JSON object with tool arguments. Values can contain expressions.' },
        read_only: { label: 'Read-only', help: 'Blocks writes and command execution.' },
        parse_json: { label: 'Parse the output as JSON' },
        output_key: { label: 'Output field' },
        keep_input: { label: 'Keep input fields' },
        workspace_root: { label: 'Workspace root', placeholder: 'Inherited from the agent workspace' },
      },
    },
  };

  function localizeField(field, translations) {
    if (!Object.hasOwn(translations, field.key)) return field;
    const { options, ...display } = translations[field.key];
    const localized = { ...field, ...display };
    if (options && Array.isArray(field.options)) {
      localized.options = field.options.map((option) =>
        Object.hasOwn(options, option.value) ? { ...option, label: options[option.value] } : option
      );
    }
    return localized;
  }

  function localizeWorkflowCatalog(payload, language = 'en-US') {
    if (language === 'pt-BR' || !Array.isArray(payload?.nodes)) return payload;
    const nodes = payload.nodes.map((node) => {
      if (!Object.hasOwn(english, node.kind)) return node;
      const { fields, ...display } = english[node.kind];
      const localized = { ...node, ...display };
      if (Array.isArray(node.fields)) {
        localized.fields = node.fields.map((field) => localizeField(field, fields));
      }
      return localized;
    });
    return { ...payload, nodes };
  }

  window.localizeWorkflowCatalog = localizeWorkflowCatalog;
})();
